//! Server-authoritative original turn-based rules, with bounded shared state.
use super::map::*;
use std::collections::HashSet;

pub const MAX_PLAYERS:usize=8;
pub const MAX_CORPSES:usize=32;
pub const MAX_ITEMS:usize=96;
pub const LEASE:i64=30;
pub const HP:i64=12;
pub const HUNGER:i64=40;
pub const HUNGER_INTERVAL:i64=3;
pub const RATION_HUNGER:i64=24;
pub const RATION_HEAL:i64=4;
pub const MAX_FOOD:i64=8;
pub const MAX_SCORE:i64=1_000_000_000;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Player {
    pub id:i64,pub pos:Pos,pub hp:i64,pub hunger:i64,pub food:i64,
    pub key:bool,pub blade:bool,pub score:i64,pub turns:i64,pub seen:i64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Enemy {pub id:usize,pub pos:Pos,pub hp:i64}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
#[repr(i64)]
pub enum Kind {Food=0,Key=1,Blade=2}
impl Kind {
    pub fn from_i64(v:i64)->Option<Self>{match v{0=>Some(Self::Food),1=>Some(Self::Key),2=>Some(Self::Blade),_=>None}}
    pub fn glyph(self)->char{match self{Self::Food=>'!',Self::Key=>'?',Self::Blade=>')'}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Item {pub pos:Pos,pub kind:Kind,pub qty:i64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Corpse {pub id:i64,pub pos:Pos,pub tick:i64}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct World {
    pub seed:i64,pub revision:i64,pub tick:i64,pub next_id:i64,pub unlocked:bool,
    pub pet:Pos,pub owner:Option<i64>,pub players:Vec<Player>,pub enemies:Vec<Enemy>,
    pub items:Vec<Item>,pub corpses:Vec<Corpse>,pub map:Map,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action {Poll,Move(Dir),Wait,Pick,Eat,Feed,Exit}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum End {Dead,Escaped}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Turn {pub player:Player,pub message:&'static str,pub warning:Option<&'static str>,pub end:Option<End>}

impl World {
    pub fn new(seed:i64)->Self{
        let map=Map::generate(seed);
        let mut w=Self{seed,revision:0,tick:0,next_id:1,unlocked:false,pet:map.pet,owner:None,
            players:vec![],enemies:map.enemies.iter().enumerate().map(|(id,&pos)|Enemy{id,pos,hp:3}).collect(),
            items:vec![],corpses:vec![],map};
        w.add_item(w.map.key,Kind::Key,1);
        w.add_item(w.map.blade,Kind::Blade,1);
        for p in [pos(2,3),pos(4,3),pos(3,2)] {w.add_item(p,Kind::Food,3);}
        w
    }
    pub fn player(&self,id:i64)->Option<Player>{self.players.iter().copied().find(|p|p.id==id)}
    pub fn occupied(&self,p:Pos)->bool{
        p==self.pet||self.players.iter().any(|a|a.pos==p)||self.enemies.iter().any(|a|a.pos==p)
    }
    pub fn valid(&self)->bool{
        if self.seed<0||self.revision<0||self.tick<0||self.next_id<=0||
            self.players.len()>MAX_PLAYERS||self.enemies.len()>6||
            self.items.len()>MAX_ITEMS||self.corpses.len()>MAX_CORPSES||
            self.owner.is_some_and(|id|self.player(id).is_none()){return false}
        let mut occupied=HashSet::new();
        let mut ids=HashSet::new();
        if !self.map.walkable(self.pet,self.unlocked)||!occupied.insert(self.pet){return false}
        if !self.players.iter().all(|p|p.id>0&&p.id<self.next_id&&ids.insert(p.id)&&
            self.map.walkable(p.pos,self.unlocked)&&occupied.insert(p.pos)&&
            (1..=HP).contains(&p.hp)&&(0..=HUNGER).contains(&p.hunger)&&
            (0..=MAX_FOOD).contains(&p.food)&&(0..=MAX_SCORE).contains(&p.score)&&p.turns>=0&&p.seen>=0){return false}
        let mut ei=HashSet::new();
        if !self.enemies.iter().all(|e|e.id<6&&ei.insert(e.id)&&!safe(e.pos)&&
            self.map.walkable(e.pos,self.unlocked)&&occupied.insert(e.pos)&&(1..=3).contains(&e.hp)){return false}
        let mut items=HashSet::new();
        let mut corpses=HashSet::new();
        self.items.iter().all(|i|self.map.walkable(i.pos,self.unlocked)&&
            items.insert((i.pos,i.kind))&&(1..=if i.kind==Kind::Food{MAX_FOOD}else{1}).contains(&i.qty))&&
        self.corpses.iter().all(|c|c.id>0&&c.id<self.next_id&&!ids.contains(&c.id)&&
            corpses.insert(c.id)&&self.map.walkable(c.pos,self.unlocked)&&(0..=self.tick).contains(&c.tick))
    }
    pub fn bump(&mut self){self.revision=self.revision.saturating_add(1)}
    pub fn add_item(&mut self,pos:Pos,kind:Kind,qty:i64){
        if qty<=0||!self.map.walkable(pos,self.unlocked){return}
        let cap=if kind==Kind::Food{MAX_FOOD}else{1};
        if let Some(i)=self.items.iter_mut().find(|i|i.pos==pos&&i.kind==kind){
            i.qty=i.qty.saturating_add(qty).min(cap);
        } else {
            // Preserve progression-critical gear when a saturated pile list
            // contains food; ordinary excess rations may be discarded.
            if self.items.len()>=MAX_ITEMS&&kind!=Kind::Food{
                if let Some(i)=self.items.iter().position(|x|x.kind==Kind::Food){self.items.remove(i);}
            }
            if self.items.len()<MAX_ITEMS{self.items.push(Item{pos,kind,qty:qty.min(cap)});}
        }
    }
    pub fn join(&mut self,now:i64)->Option<Player>{
        if self.players.len()>=MAX_PLAYERS{return None}
        let p=(0..CELLS).find(|&p|safe(p)&&self.map.walkable(p,self.unlocked)&&!self.occupied(p))?;
        let id=self.next_id;
        self.next_id=self.next_id.checked_add(1)?;
        let player=Player{id,pos:p,hp:HP,hunger:HUNGER,food:3,key:false,blade:false,score:0,turns:0,seen:now};
        self.players.push(player);self.bump();Some(player)
    }
    // Normal logout/lease expiry does not create a corpse. Inventory is
    // abandoned on the floor, and a new login receives a new identity.
    pub fn remove(&mut self,id:i64,dead:bool)->Option<Player>{
        let at=self.players.iter().position(|p|p.id==id)?;
        let p=self.players.remove(at);
        if self.owner==Some(id){self.owner=None;}
        if dead{
            if self.corpses.len()>=MAX_CORPSES{
                let oldest=self.corpses.iter().enumerate().min_by_key(|(_,c)|(c.tick,c.id)).unwrap().0;
                self.corpses.remove(oldest);
            }
            self.corpses.push(Corpse{id,pos:p.pos,tick:self.tick});
        }
        self.add_item(p.pos,Kind::Food,p.food);
        self.add_item(p.pos,Kind::Key,i64::from(p.key));
        self.add_item(p.pos,Kind::Blade,i64::from(p.blade));
        self.bump();Some(p)
    }
    pub fn purge(&mut self,now:i64)->bool{
        let stale:Vec<_>=self.players.iter().filter(|p|p.seen<=now.saturating_sub(LEASE)).map(|p|p.id).collect();
        for &id in &stale{self.remove(id,false);}
        !stale.is_empty()
    }
    fn earn(p:&mut Player,n:i64){p.score=p.score.saturating_add(n).min(MAX_SCORE);}
    fn move_player(&mut self,i:usize,dir:Dir)->(&'static str,bool){
        let p=self.players[i];
        let Some(q)=neighbor(p.pos,dir) else{return ("Blocked.",false);};
        if q==self.map.door&&!self.unlocked{
            if !p.key{return ("Locked gate — find a key in the western galleries.",false)}
            self.players[i].key=false;self.unlocked=true;Self::earn(&mut self.players[i],5);
            self.players[i].pos=q;return ("Gate unlocked for everyone.",true);
        }
        if !self.map.walkable(q,self.unlocked){return ("Blocked.",false)}
        if let Some(j)=self.enemies.iter().position(|e|e.pos==q){
            self.enemies[j].hp-=if p.blade{2}else{1};
            if self.enemies[j].hp<=0{
                self.enemies.remove(j);Self::earn(&mut self.players[i],10);
                self.add_item(q,Kind::Food,1);
                return ("Foe defeated. Loot dropped.",true);
            }
            return ("You strike the foe.",true);
        }
        // A pet can never permanently obstruct the one-tile gate.
        if q==self.pet{self.pet=p.pos;self.players[i].pos=q;return ("The pet steps aside.",true);}
        if self.occupied(q){return ("Blocked by an ally.",false)}
        self.players[i].pos=q;("Moved.",true)
    }
    fn pick(&mut self,i:usize)->(&'static str,bool){
        let p=self.players[i];
        let mut got=false;
        for item in self.items.iter_mut().filter(|x|x.pos==p.pos){
            let n=match item.kind{
                Kind::Food=>(MAX_FOOD-self.players[i].food).min(item.qty),
                Kind::Key=>i64::from(!self.players[i].key),
                Kind::Blade=>i64::from(!self.players[i].blade),
            };
            if n>0{
                match item.kind{
                    Kind::Food=>self.players[i].food+=n,
                    Kind::Key=>self.players[i].key=true,
                    Kind::Blade=>self.players[i].blade=true,
                }
                item.qty-=n;got=true;
            }
        }
        self.items.retain(|x|x.qty>0);
        if got{("Loot collected.",true)}else{("Nothing you can carry here.",false)}
    }
    fn enemy_turn(&mut self,i:usize)->Option<&'static str>{
        let target=self.players[i].pos;
        if safe(target){return None}
        // Only the acting player can be attacked by an enemy turn. Idle
        // companions cannot be starved or killed by another player's key flood.
        let chosen=self.enemies.iter().enumerate().filter(|(_,e)|distance(e.pos,target)<=6)
            .min_by_key(|(_,e)|(distance(e.pos,target),e.id)).map(|(j,_)|j);
        let Some(j)=chosen else{return None};
        let from=self.enemies[j].pos;
        if distance(from,target)==1{
            if self.players[i].turns%2==0{
                self.players[i].hp-=1;return Some("A foe hits you!")
            }
            return Some("A foe prepares to strike.")
        }
        if let Some(q)=self.map.toward(from,target,self.unlocked,|q|self.occupied(q)||safe(q)){
            if q!=target&&!self.occupied(q)&&!safe(q){self.enemies[j].pos=q;}
        }
        None
    }
    fn follow(&mut self){
        let Some(owner)=self.owner.and_then(|id|self.player(id))else{return};
        if distance(self.pet,owner.pos)<=1{return}
        if let Some(q)=self.map.toward(self.pet,owner.pos,self.unlocked,|q|self.occupied(q)){
            if q!=owner.pos&&!self.occupied(q){self.pet=q;}
        }
    }
    // Renewable but bounded supplies: keep key reachable if no one owns it.
    // A trapped key on the far side cannot exist while the gate is locked.
    fn replenish(&mut self){
        if !self.unlocked&&!self.players.iter().any(|p|p.key)&&!self.items.iter().any(|i|i.kind==Kind::Key){
            // Make room for the progression-critical key even when the item cap is hit.
            if self.items.len()>=MAX_ITEMS{if let Some(i)=self.items.iter().position(|x|x.kind!=Kind::Key){self.items.remove(i);}}
            self.add_item(self.map.key,Kind::Key,1);
        }
        if self.tick%12!=0{return}
        // Stock the two safe caches independently of abandoned food elsewhere.
        for supply in [pos(2,3),pos(4,3)]{
            let count=self.items.iter().find(|i|i.pos==supply&&i.kind==Kind::Food).map_or(0,|i|i.qty);
            if count==0&&self.items.len()>=MAX_ITEMS{
                if let Some(j)=self.items.iter().position(|i|i.kind==Kind::Food&&
                    i.pos!=pos(2,3)&&i.pos!=pos(4,3)){self.items.remove(j);}
            }
            self.add_item(supply,Kind::Food,(3-count).max(0));
        }
        if !self.items.iter().any(|i|i.kind==Kind::Blade)&&!self.players.iter().any(|p|p.blade){
            self.add_item(self.map.blade,Kind::Blade,1);
        }
        // One defeated enemy can return at its original lair every 24 turns,
        // never on top of a person, pet, or within the entry safe area.
        if self.tick%24==0{
            for (id,&p) in self.map.enemies.iter().enumerate(){
                if !self.enemies.iter().any(|e|e.id==id)&&!self.occupied(p)&&
                    self.players.iter().all(|a|distance(a.pos,p)>3){
                    self.enemies.push(Enemy{id,pos:p,hp:3});break;
                }
            }
        }
    }
    pub fn act(&mut self,id:i64,action:Action,now:i64)->Option<Turn>{
        let i=self.players.iter().position(|p|p.id==id)?;
        self.players[i].seen=self.players[i].seen.max(now);
        if action==Action::Poll {return Some(Turn{player:self.players[i],message:"",warning:None,end:None})}
        let (message,spent)=match action{
            Action::Move(d)=>self.move_player(i,d),
            Action::Wait=>("Waited.",true),
            Action::Pick=>self.pick(i),
            Action::Eat=>if self.players[i].food>0{
                let p=&mut self.players[i];p.food-=1;p.hunger=(p.hunger+RATION_HUNGER).min(HUNGER);p.hp=(p.hp+RATION_HEAL).min(HP);
                ("Ate a ration.",true)
            }else{("No food. Pick up rations with G.",false)},
            Action::Feed=>if self.players[i].food==0{
                ("No food. Pick up rations with G.",false)
            }else if distance(self.players[i].pos,self.pet)==1{
                self.players[i].food-=1;self.owner=Some(id);("The pet follows you.",true)
            }else{("Stand next to the pet to feed it.",false)},
            Action::Exit=>if self.players[i].pos==self.map.exit&&self.unlocked{
                self.tick=self.tick.saturating_add(1);
                self.players[i].turns=self.players[i].turns.saturating_add(1);
                Self::earn(&mut self.players[i],25);
                let p=self.remove(id,false)?;
                self.replenish();
                return Some(Turn{player:p,message:"Expedition completed.",warning:None,end:Some(End::Escaped)})
            }else{("Find the exit beyond the gate.",false)},
            Action::Poll=>unreachable!(),
        };
        // Invalid actions and menu navigation are free. Trying to eat without
        // food, feeding from too far away, or walking into walls cannot kill.
        if !spent{return Some(Turn{player:self.players[i],message,warning:None,end:None})}
        self.tick=self.tick.saturating_add(1);
        self.players[i].turns=self.players[i].turns.saturating_add(1);
        if self.players[i].turns%HUNGER_INTERVAL==0{
            self.players[i].hunger=(self.players[i].hunger-1).max(0);
        }
        let warning=if self.players[i].hunger==0{
            self.players[i].hp-=1;Some("Starving!")
        }else if self.players[i].hunger<=8{Some("Hungry — press I or E to eat.")}
        else{None};
        let combat=if self.players[i].hp>0{self.enemy_turn(i)}else{None};
        if self.players[i].hp<=0{
            self.players[i].hp=0;
            let p=self.remove(id,true)?;
            self.replenish();
            return Some(Turn{player:p,message:"You died. Your corpse and belongings remain.",warning:combat.or(warning),end:Some(End::Dead)})
        }
        self.follow();self.replenish();self.bump();
        Some(Turn{player:self.players[i],message,warning:combat.or(warning),end:None})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn dir_between(a:Pos,b:Pos)->Dir{
        [Dir::Up,Dir::Down,Dir::Left,Dir::Right].into_iter().find(|&d|neighbor(a,d)==Some(b)).unwrap()
    }
    #[test]
    fn complete_seeded_expeditions_with_real_combat_hunger_and_gate(){
        // A simple scripted explorer follows shortest walkable routes, fights
        // by bumping enemies, collects real items, and eats when needed.
        for seed in 0..128{
            let mut w=World::new(seed);
            let id=w.join(100).unwrap().id;
            // A detour to the supply cache, a pet, a few wrong moves and
            // pauses simulate imperfect exploration before finding the gate.
            for _ in 0..12{
                let t=w.act(id,Action::Wait,100).unwrap();assert_eq!(t.end,None);
            }
            for _ in 0..6{
                let t=w.act(id,Action::Move(Dir::Up),100).unwrap();assert_eq!(t.end,None);
            }
            let targets=[pos(2,3),pos(4,2),w.map.blade,w.map.key,w.map.door-1,w.map.exit];
            let mut stage=0;
            let mut cleared=false;
            for _ in 0..350{
                let p=w.player(id).unwrap();
                let action=if (p.hunger<=12||p.hp<=8)&&p.food>0{Action::Eat}
                else if stage==1&&p.pos==targets[stage]{Action::Feed}
                else if stage==4&&p.pos==targets[stage]{Action::Move(Dir::Right)}
                else if stage==5&&p.pos==targets[stage]{Action::Exit}
                else if p.pos==targets[stage]{Action::Pick}
                else{
                    let q=w.map.toward(p.pos,targets[stage],w.unlocked,|_|false).expect("reachable target");
                    Action::Move(dir_between(p.pos,q))
                };
                let t=w.act(id,action,100).unwrap();
                assert!(w.valid(),"seed {seed} invalid world");
                if t.end==Some(End::Escaped){cleared=true;break}
                assert_ne!(t.end,Some(End::Dead),"seed {seed} stage {stage}: {:?}",t);
                if stage==0&&action==Action::Pick {stage=1;}
                else if stage==1&&w.owner==Some(id){stage=2;}
                else if stage==2&&t.player.blade{stage=3;}
                else if stage==3&&t.player.key{stage=4;}
                else if stage==4&&w.unlocked{stage=5;}
            }
            assert!(cleared,"seed {seed} did not escape");
        }
    }
    #[test]
    fn hunger_eating_and_failed_actions_are_forgiving_but_starvation_still_kills(){
        let mut w=World::new(7);
        let id=w.join(100).unwrap().id;
        for _ in 0..20{
            let t=w.act(id,Action::Move(Dir::Up),100).unwrap();
            assert_eq!((t.player.turns,t.player.hunger,t.player.hp),(0,HUNGER,HP));
            assert_eq!(w.act(id,Action::Feed,100).unwrap().player.turns,0);
        }
        for _ in 0..12{w.act(id,Action::Wait,100).unwrap();}
        assert_eq!(w.player(id).unwrap().hunger,HUNGER-4);
        w.players[0].hunger=5;w.players[0].hp=4;
        let t=w.act(id,Action::Eat,100).unwrap();
        assert_eq!((t.player.hunger,t.player.hp,t.player.food),(29,8,2));
        w.players[0].food=0;
        assert_eq!(w.act(id,Action::Eat,100).unwrap().player.turns,t.player.turns);
        w.players[0].hunger=0;w.players[0].hp=1;
        assert_eq!(w.act(id,Action::Wait,100).unwrap().end,Some(End::Dead));
    }
    #[test]
    fn adjacent_enemy_warns_before_alternating_attacks(){
        let mut w=World::new(9);
        let id=w.join(100).unwrap().id;
        let (a,b)=(0..CELLS).filter(|&p|w.map.walkable(p,false)&&!safe(p)&&p!=w.pet)
            .find_map(|a|neighbors(a).find(|&b|w.map.walkable(b,false)&&!safe(b)&&b!=w.pet).map(|b|(a,b))).unwrap();
        w.players[0].pos=a;w.enemies=vec![Enemy{id:0,pos:b,hp:3}];
        let first=w.act(id,Action::Wait,100).unwrap();
        assert_eq!(first.player.hp,HP);
        assert_eq!(first.warning,Some("A foe prepares to strike."));
        let second=w.act(id,Action::Wait,100).unwrap();
        assert_eq!(second.player.hp,HP-1);
        assert_eq!(second.warning,Some("A foe hits you!"));
    }
    #[test]
    fn safe_ration_caches_replenish_even_with_remote_abandoned_food(){
        let mut w=World::new(5);
        w.items.retain(|i|i.kind!=Kind::Food);
        for p in 0..CELLS{
            if p!=pos(2,3)&&p!=pos(4,3){w.add_item(p,Kind::Food,8);}
        }
        assert_eq!(w.items.len(),MAX_ITEMS);
        w.tick=12;w.replenish();
        for p in [pos(2,3),pos(4,3)]{
            assert!(w.items.iter().any(|i|i.pos==p&&i.kind==Kind::Food&&i.qty>=3));
        }
        assert!(w.valid());
    }
    #[test]
    fn pet_follows_last_feeder_and_steps_aside_in_corridor(){
        let mut w=World::new(0);
        let a=w.join(100).unwrap();let b=w.join(100).unwrap();
        w.pet=pos(2,2);w.players[0].pos=pos(1,2);w.players[1].pos=pos(3,2);
        w.act(a.id,Action::Feed,100).unwrap();
        assert_eq!(w.owner,Some(a.id));
        w.act(a.id,Action::Move(Dir::Up),100).unwrap();
        assert_eq!(distance(w.pet,w.player(a.id).unwrap().pos),1);
        w.players[1].pos=pos(2,2);
        w.act(b.id,Action::Feed,100).unwrap();
        assert_eq!(w.owner,Some(b.id));
        // Direction towards the pet; swapping cannot overlap characters.
        let original=w.player(b.id).unwrap().pos;
        let pet=w.pet;
        w.act(b.id,Action::Move(dir_between(original,pet)),100).unwrap();
        assert_eq!(w.player(b.id).unwrap().pos,pet);
        assert_eq!(w.pet,original);
        assert!(w.valid());
    }
    #[test]
    fn world_remains_bounded_after_many_deaths_and_item_drops(){
        let mut w=World::new(1);
        for i in 0..100{
            let p=w.join(100).unwrap();
            w.tick=i;w.remove(p.id,true);
        }
        assert_eq!(w.corpses.len(),MAX_CORPSES);
        assert_eq!(w.corpses.iter().min_by_key(|c|c.tick).unwrap().tick,68);
        for p in 0..CELLS{w.add_item(p,Kind::Food,8);}
        assert_eq!(w.items.len(),MAX_ITEMS);
        assert!(w.valid());
    }
}
