//! Original bounded, turn-based dungeon engine. No external processes or files.
use std::collections::VecDeque;
pub const W: usize = 37;
pub const H: usize = 19;
pub const LAST_DEPTH: u8 = 5;
pub const HP_MAX: u8 = 32;
pub const FOOD_MAX: u8 = 160;
pub const INVENTORY_CAP: usize = 9;
pub fn levels_at_depth(depth:u8)->u8 { if depth<=2 {2}else{3} }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos { pub x:usize, pub y:usize }
impl Pos {
    fn offset(self,dx:i32,dy:i32)->Option<Self>{
        let x=self.x as i32+dx; let y=self.y as i32+dy;
        (x>=0&&y>=0&&x<W as i32&&y<H as i32).then_some(Self{x:x as usize,y:y as usize})
    }
    fn distance(self,other:Self)->usize{self.x.abs_diff(other.x)+self.y.abs_diff(other.y)}
}
const CARDINAL:[(i32,i32);4]=[(-1,0),(1,0),(0,-1),(0,1)];
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Tile{Wall,Floor}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Weapon{Knife,Sabre,Maul}
impl Weapon{
    pub fn name(self)->&'static str{match self{Self::Knife=>"Field knife",Self::Sabre=>"Glass sabre",Self::Maul=>"Iron maul"}}
    pub fn attack(self)->u8{match self{Self::Knife=>3,Self::Sabre=>5,Self::Maul=>7}}
    fn exertion(self)->u8{if self==Self::Maul{2}else{0}}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Armor{Cloth,Vest,Plate}
impl Armor{
    pub fn name(self)->&'static str{match self{Self::Cloth=>"Travel clothes",Self::Vest=>"Padded vest",Self::Plate=>"Iron plate"}}
    pub fn defense(self)->u8{match self{Self::Cloth=>0,Self::Vest=>1,Self::Plate=>2}}
    fn exertion(self)->u8{if self==Self::Plate{1}else{0}}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ItemKind{Coin,Potion,Ration,Weapon(Weapon),Armor(Armor),Corpse}
impl ItemKind{
    pub fn symbol(self)->char{match self{Self::Coin=>'$',Self::Potion=>'!',Self::Ration=>'%',Self::Weapon(_)=>')',Self::Armor(_)=>'[',Self::Corpse=>'&'}}
    pub fn name(self)->&'static str{match self{Self::Coin=>"Data token",Self::Potion=>"Restorative tonic (+12 HP)",Self::Ration=>"Trail ration (+65 food)",Self::Weapon(w)=>w.name(),Self::Armor(a)=>a.name(),Self::Corpse=>"Sentinel remains (altar offering)"}}
}
#[derive(Clone,Copy)]
pub struct Item{pub pos:Pos,pub kind:ItemKind}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum EnemyKind{Scout,Guard,Spitter,Warden}
impl EnemyKind{
    pub fn symbol(self)->char{match self{Self::Scout=>'s',Self::Guard=>'G',Self::Spitter=>'r',Self::Warden=>'B'}}
    fn defense(self)->u8{if self==Self::Guard{1}else{0}}
}
#[derive(Clone,Copy)]
pub struct Enemy{pub pos:Pos,pub hp:u8,pub kind:EnemyKind,damage:u8,pub marked:Option<Pos>}
#[derive(Clone,Copy)]
struct Rng(u64);
impl Rng{
    fn next(&mut self,n:usize)->usize{
        self.0^=self.0<<13;self.0^=self.0>>7;self.0^=self.0<<17;
        (self.0%n as u64) as usize
    }
}
pub struct Floor{
    pub tiles:[[Tile;W];H],pub entry:Pos,pub exit:Pos,pub altar:Pos,
    pub altar_uses:u8,pub items:Vec<Item>,pub enemies:Vec<Enemy>,
}
impl Floor{
    fn generate(rng:&mut Rng,depth:u8,sector:u8)->Self{
        let mut tiles=[[Tile::Wall;W];H];
        let mut centers=[Pos{x:0,y:0};6];
        // Variable rooms; choose a random spanning tree of neighboring rooms,
        // then possibly add extra passages for flanking and retreat.
        for row in 0..2{for col in 0..3{
            let x=1+col*12+rng.next(2);let y=1+row*8+rng.next(2);
            let w=5+rng.next(5);let h=4+rng.next(3);
            for iy in y..y+h {for ix in x..x+w{tiles[iy][ix]=Tile::Floor;}}
            centers[row*3+col]=Pos{x:x+w/2,y:y+h/2};
        }}
        let mut edges=[(0usize,1usize),(1,2),(0,3),(1,4),(2,5),(3,4),(4,5)];
        for i in (1..edges.len()).rev(){let j=rng.next(i+1);edges.swap(i,j);}
        let mut group=[0,1,2,3,4,5];
        for (ia,ib) in edges{
            let ga=group[ia];let gb=group[ib];
            if ga==gb&&rng.next(3)!=0{continue;}
            for value in &mut group{if *value==gb{*value=ga;}}
            let a=centers[ia];let b=centers[ib];
            if rng.next(2)==0{
                for x in a.x.min(b.x)..=a.x.max(b.x){tiles[a.y][x]=Tile::Floor;}
                for y in a.y.min(b.y)..=a.y.max(b.y){tiles[y][b.x]=Tile::Floor;}
            }else{
                for y in a.y.min(b.y)..=a.y.max(b.y){tiles[y][a.x]=Tile::Floor;}
                for x in a.x.min(b.x)..=a.x.max(b.x){tiles[b.y][x]=Tile::Floor;}
            }
        }
        // Entry and stairs can occupy any room; choose a separated exit, not
        // a fixed corner. At least one candidate always exists on this grid.
        let entry=centers[rng.next(centers.len())];
        let candidates:Vec<Pos>=centers.iter().copied().filter(|p|p.distance(entry)>=13).collect();
        let exit=candidates[rng.next(candidates.len())];
        let mut available=Vec::new();
        for y in 1..H-1{for x in 1..W-1{
            let p=Pos{x,y};
            if tiles[y][x]==Tile::Floor&&p!=entry&&p!=exit&&p.distance(entry)>4{available.push(p);}
        }}
        let altar=available.swap_remove(rng.next(available.len()));
        let weapon=if rng.next(3)==0||depth>=3&&rng.next(2)==0{Weapon::Maul}else{Weapon::Sabre};
        let armor=if depth>=2&&rng.next(2)==0{Armor::Plate}else{Armor::Vest};
        let mut items=Vec::new();
        for kind in [ItemKind::Coin,ItemKind::Coin,ItemKind::Coin,ItemKind::Potion,ItemKind::Potion,
                     ItemKind::Ration,ItemKind::Ration,ItemKind::Weapon(weapon),ItemKind::Armor(armor)]{
            let pos=available.swap_remove(rng.next(available.len()));items.push(Item{pos,kind});
        }
        let mut enemies=Vec::new();
        for i in 0..usize::from(depth)+2{
            let pos=available.swap_remove(rng.next(available.len()));
            let kind=match (i+rng.next(3))%3{0=>EnemyKind::Scout,1=>EnemyKind::Guard,_=>EnemyKind::Spitter};
            let (hp,damage)=match kind{EnemyKind::Scout=>(4+depth/2,1+depth/3),
                EnemyKind::Guard=>(7+depth,2+depth/3),EnemyKind::Spitter=>(5+depth/2,2),EnemyKind::Warden=>unreachable!()};
            enemies.push(Enemy{pos,hp,kind,damage,marked:None});
        }
        if sector==levels_at_depth(depth){
            // A Warden protects each depth's final sector. No regular actor
            // starts on its tile, stairs, altar or the entry.
            let idx=available.iter().enumerate().min_by_key(|(_,p)|p.distance(exit)).unwrap().0;
            let pos=available.swap_remove(idx);
            enemies.push(Enemy{pos,hp:12+depth*4,kind:EnemyKind::Warden,damage:4+depth/2,marked:None});
        }
        Self{tiles,entry,exit,altar,altar_uses:2,items,enemies}
    }
    fn walkable(&self,p:Pos)->bool{self.tiles[p.y][p.x]==Tile::Floor}
    pub fn boss_alive(&self)->bool{self.enemies.iter().any(|e|e.kind==EnemyKind::Warden)}
    // Bresenham line of sight: walls themselves can be seen, not cells beyond them.
    fn line_of_sight(&self,from:Pos,to:Pos)->bool{
        let (mut x,mut y)=(from.x as i32,from.y as i32);
        let (tx,ty)=(to.x as i32,to.y as i32);
        let dx=(tx-x).abs();let dy=-(ty-y).abs();
        let sx=if x<tx{1}else{-1};let sy=if y<ty{1}else{-1};
        let mut err=dx+dy;
        loop{
            if x==tx&&y==ty{return true;}
            if (x!=from.x as i32||y!=from.y as i32)&&!self.walkable(Pos{x:x as usize,y:y as usize}){return false;}
            let e2=2*err;
            if e2>=dy{err+=dy;x+=sx;}
            if e2<=dx{err+=dx;y+=sy;}
        }
    }
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status{Playing,Dead,Cleared}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Menu{Closed,Inventory,Drop,Altar}
pub struct Game{
    pub floor:Floor,pub player:Pos,pub depth:u8,pub sector:u8,pub hp:u8,pub food:u8,
    pub turns:u64,pub kills:u64,pub coins:u64,pub bosses:u64,pub cleared_sectors:u64,
    pub sacrifices:u64,pub status:Status,pub known:[[bool;W];H],pub message:&'static str,
    pub inventory:Vec<ItemKind>,pub weapon:Weapon,pub armor:Armor,pub temper:u8,pub ward:u8,
    pub menu:Menu,rng:Rng,
}
impl Game{
    pub fn new(seed:u64)->Self{
        let mut rng=Rng(seed.max(1));let floor=Floor::generate(&mut rng,1,1);let player=floor.entry;
        let mut g=Self{floor,player,depth:1,sector:1,hp:HP_MAX,food:FOOD_MAX,
            turns:0,kills:0,coins:0,bosses:0,cleared_sectors:0,sacrifices:0,status:Status::Playing,
            known:[[false;W];H],message:"Explore the sectors and defeat the Wardens.",
            inventory:vec![ItemKind::Potion,ItemKind::Ration],weapon:Weapon::Knife,
            armor:Armor::Cloth,temper:0,ward:0,menu:Menu::Closed,rng};
        g.reveal();g
    }
    pub fn attack(&self)->u8{self.weapon.attack()+self.temper}
    pub fn score(&self)->u64{
        self.kills.saturating_mul(20).saturating_add(self.coins.saturating_mul(10))
            .saturating_add(self.cleared_sectors.saturating_mul(35))
            .saturating_add(self.bosses.saturating_mul(100))
            .saturating_add(self.sacrifices.saturating_mul(15))
            .saturating_add(if self.status==Status::Cleared{500}else{0})
    }
    pub fn visible(&self,p:Pos)->bool{self.player.distance(p)<=8&&self.floor.line_of_sight(self.player,p)}
    fn reveal(&mut self){for y in 0..H{for x in 0..W{if self.visible(Pos{x,y}){self.known[y][x]=true;}}}}
    pub fn cell(&self,p:Pos)->char{
        if self.player==p{return '@';}
        if !self.known[p.y][p.x]{return ' ';}
        if self.visible(p){
            if self.floor.enemies.iter().any(|e|e.marked==Some(p)){return '*';}
            if let Some(e)=self.floor.enemies.iter().find(|e|e.pos==p){return e.kind.symbol();}
            if let Some(i)=self.floor.items.iter().find(|i|i.pos==p){return i.kind.symbol();}
        }
        if p==self.floor.exit{return if self.floor.boss_alive(){'X'}else{'>'};}
        if p==self.floor.altar{return if self.floor.altar_uses>0{'A'}else{'a'};}
        match self.floor.tiles[p.y][p.x]{Tile::Wall=>'#',Tile::Floor=>'.'}
    }
    fn hurt(&mut self,damage:u8){
        let mut hit=damage.saturating_sub(self.armor.defense()).max(1);
        if self.ward>0{self.ward-=1;hit=hit.saturating_sub(3);}
        self.hp=self.hp.saturating_sub(hit);
    }
    fn tick(&mut self,extra_food:u8){
        self.turns=self.turns.saturating_add(1);
        self.food=self.food.saturating_sub(1+extra_food+self.armor.exertion());
        if self.food==0&&self.turns%5==0{self.hp=self.hp.saturating_sub(1);}
        if self.hp>0{self.enemies_act();}
        if self.hp==0{self.status=Status::Dead;self.menu=Menu::Closed;self.message="Your journey ends.";}
        self.reveal();
    }
    fn collect_coin(&mut self){
        if let Some(i)=self.floor.items.iter().position(|i|i.pos==self.player&&i.kind==ItemKind::Coin){
            self.floor.items.swap_remove(i);self.coins+=1;self.message="Data token collected.";
        }
    }
    fn pickup(&mut self)->bool{
        if self.inventory.len()>=INVENTORY_CAP{self.message="Pack full. Drop or use something.";return false;}
        if let Some(i)=self.floor.items.iter().position(|i|i.pos==self.player&&i.kind!=ItemKind::Coin){
            self.inventory.push(self.floor.items.swap_remove(i).kind);self.message="Item collected.";return true;
        }
        self.message="Nothing to pick up.";false
    }
    fn inventory_action(&mut self,key:u8)->bool{
        match key{
            b'i'|27=>{self.menu=Menu::Closed;return true;},
            b'x'=>{self.menu=if self.menu==Menu::Drop{Menu::Inventory}else{Menu::Drop};return true;},
            b'1'..=b'9'=>{},
            _=>return false,
        }
        let index=usize::from(key-b'1');
        if index>=self.inventory.len(){self.message="That slot is empty.";return true;}
        let item=self.inventory[index];
        if self.menu==Menu::Drop{
            // Existing tokens remain unique; pick-up/drop cannot grow the world.
            self.floor.items.push(Item{pos:self.player,kind:self.inventory.remove(index)});
            self.message="Item placed on the floor.";
        }else{
            match item{
                ItemKind::Potion=>{if self.hp==HP_MAX{self.message="Already at full health.";return true;}
                    self.inventory.remove(index);self.hp=self.hp.saturating_add(12).min(HP_MAX);self.message="You drink the tonic.";},
                ItemKind::Ration=>{if self.food==FOOD_MAX{self.message="Already full.";return true;}
                    self.inventory.remove(index);self.food=self.food.saturating_add(65).min(FOOD_MAX);self.message="You eat a ration.";},
                ItemKind::Weapon(w)=>{self.inventory[index]=ItemKind::Weapon(self.weapon);self.weapon=w;self.message="Weapon equipped.";},
                ItemKind::Armor(a)=>{self.inventory[index]=ItemKind::Armor(self.armor);self.armor=a;self.message="Armor equipped.";},
                ItemKind::Corpse=>{self.message="Offer remains at an active altar with V.";return true;},
                ItemKind::Coin=>{return false;},
            }
        }
        self.menu=Menu::Closed;self.tick(0);true
    }
    fn altar_action(&mut self,key:u8)->bool{
        if key==27||key==b'v'||key==b'i'{self.menu=Menu::Closed;return true;}
        if !matches!(key,b'1'|b'2'|b'3'){return false;}
        if self.player!=self.floor.altar||self.floor.altar_uses==0{self.menu=Menu::Closed;self.message="Altar unavailable.";return true;}
        let Some(i)=self.inventory.iter().position(|x|*x==ItemKind::Corpse)else{self.menu=Menu::Closed;self.message="You carry no remains.";return true;};
        if key==b'2'&&self.temper>=3{self.message="Weapon blessing already at its limit.";return true;}
        if key==b'3'&&self.ward>=4{self.message="Ward already full.";return true;}
        self.inventory.remove(i);self.floor.altar_uses-=1;self.sacrifices+=1;
        match key{
            b'1'=>{self.hp=self.hp.saturating_add(14).min(HP_MAX);self.food=self.food.saturating_add(35).min(FOOD_MAX);self.message="Offering grants renewal.";},
            b'2'=>{self.temper+=1;self.message="Offering strengthens your attacks.";},
            _=>{self.ward=4;self.message="Offering grants four guarded strikes.";},
        }
        self.menu=Menu::Closed;self.tick(0);true
    }
    fn descend(&mut self)->bool{
        if self.player!=self.floor.exit{self.message="Stand on the stairs.";return true;}
        if self.floor.boss_alive(){self.message="Defeat this depth's Warden to unlock the stairs.";return true;}
        self.cleared_sectors+=1;self.turns=self.turns.saturating_add(1);
        if self.depth==LAST_DEPTH&&self.sector==levels_at_depth(self.depth){
            self.status=Status::Cleared;self.message="Archive recovered.";return true;
        }
        if self.sector==levels_at_depth(self.depth){self.depth+=1;self.sector=1;}else{self.sector+=1;}
        self.floor=Floor::generate(&mut self.rng,self.depth,self.sector);self.player=self.floor.entry;
        self.known=[[false;W];H];self.hp=self.hp.saturating_add(3).min(HP_MAX);
        self.food=self.food.saturating_add(12).min(FOOD_MAX);
        self.message="New sector. Supplies restored slightly.";self.reveal();true
    }
    pub fn command(&mut self,key:u8)->bool{
        if self.status!=Status::Playing{return false;}
        let key=key.to_ascii_lowercase();
        match self.menu{Menu::Inventory|Menu::Drop=>return self.inventory_action(key),Menu::Altar=>return self.altar_action(key),Menu::Closed=>{}}
        let dir=match key{
            // Numpad aliases are accepted in the dungeon, not listed in the UI.
            b'h'|b'a'|b'4'=>Some((-1,0)),b'l'|b'd'|b'6'=>Some((1,0)),
            b'k'|b'w'|b'8'=>Some((0,-1)),b'j'|b's'|b'2'=>Some((0,1)),
            b'y'|b'7'=>Some((-1,-1)),b'u'|b'9'=>Some((1,-1)),
            b'b'|b'1'=>Some((-1,1)),b'n'|b'3'=>Some((1,1)),
            b'.'|b'5'=>None,
            b'>'=>return self.descend(),
            b'i'=>{self.menu=Menu::Inventory;return true;},
            b'g'=>{if self.pickup(){self.tick(0);}return true;},
            b'v'=>{if self.player==self.floor.altar&&self.floor.altar_uses>0{self.menu=Menu::Altar;}
                else{self.message="Stand at an active altar (A).";}return true;},
            _=>return false,
        };
        self.message="You wait.";let mut extra=0;
        if let Some((dx,dy))=dir{
            if let Some(next)=self.player.offset(dx,dy){
                let corner_ok=dx==0||dy==0||
                    (self.floor.walkable(self.player.offset(dx,0).unwrap())&&self.floor.walkable(self.player.offset(0,dy).unwrap()));
                if corner_ok&&self.floor.walkable(next){
                    if let Some(i)=self.floor.enemies.iter().position(|e|e.pos==next){
                        extra=self.weapon.exertion();
                        let damage=(self.attack()+self.rng.next(3) as u8).saturating_sub(self.floor.enemies[i].kind.defense()).max(1);
                        self.floor.enemies[i].hp=self.floor.enemies[i].hp.saturating_sub(damage);
                        if self.floor.enemies[i].hp==0{
                            let e=self.floor.enemies.swap_remove(i);self.kills+=1;
                            if e.kind==EnemyKind::Warden{self.bosses+=1;self.message="Warden defeated. Stairs unlocked.";}
                            else{self.message="Sentinel defeated. Press G to collect remains.";}
                            self.floor.items.push(Item{pos:next,kind:ItemKind::Corpse});self.player=next;
                        }else{self.message="You strike the enemy.";}
                    }else{self.player=next;self.message="You move.";}
                }else{self.message="A wall blocks you.";}
            }
        }
        self.collect_coin();self.tick(extra);true
    }
    fn enemies_act(&mut self){
        let mut distance=[[u16::MAX;W];H];let mut q=VecDeque::new();
        distance[self.player.y][self.player.x]=0;q.push_back(self.player);
        while let Some(p)=q.pop_front(){
            let d=distance[p.y][p.x];if d>=10{continue;}
            for (dx,dy) in CARDINAL{
                if let Some(n)=p.offset(dx,dy){if self.floor.walkable(n)&&distance[n.y][n.x]==u16::MAX{
                    distance[n.y][n.x]=d+1;q.push_back(n);
                }}
            }
        }
        for i in 0..self.floor.enemies.len(){
            let e=self.floor.enemies[i];let d=distance[e.pos.y][e.pos.x];
            if e.kind==EnemyKind::Warden{
                // A telegraphed strike always grants a full player turn to dodge.
                if let Some(mark)=e.marked{
                    self.floor.enemies[i].marked=None;
                    if self.player==mark{self.hurt(e.damage+3);self.message="Warden's marked strike hits.";}
                    else{self.message="The marked strike misses.";}
                    if self.hp==0{break;}continue;
                }
                if self.turns%2==0&&d<=4&&self.floor.line_of_sight(e.pos,self.player){
                    self.floor.enemies[i].marked=Some(self.player);self.message="Warden marks your tile! Move away.";continue;
                }
            }
            let cadence=if e.kind==EnemyKind::Guard{3}else{2};
            if self.turns%cadence!=0{continue;}
            if d==1{
                self.hurt(e.damage);self.message="An enemy wounds you.";
                if self.hp==0{break;}
            }else if e.kind==EnemyKind::Spitter&&d<=4&&self.floor.line_of_sight(e.pos,self.player){
                self.hurt(e.damage);self.message="A ranged sentinel strikes. Break line of sight.";
                if self.hp==0{break;}
            }else if d<=10{
                for (dx,dy) in CARDINAL{
                    if let Some(n)=e.pos.offset(dx,dy){
                        if distance[n.y][n.x]<d&&n!=self.player&&!self.floor.enemies.iter().any(|other|other.pos==n){
                            self.floor.enemies[i].pos=n;break;
                        }
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn seeded_floors_connected_varied_and_nonoverlapping(){
        let mut quadrants=HashSet::new();
        for seed in 1..=64{
            let mut rng=Rng(seed);
            for depth in 1..=LAST_DEPTH{for sector in 1..=levels_at_depth(depth){
                let floor=Floor::generate(&mut rng,depth,sector);
                quadrants.insert((floor.exit.x>=W/2,floor.exit.y>=H/2));
                let mut reached=HashSet::new();let mut queue=VecDeque::from([floor.entry]);
                while let Some(p)=queue.pop_front(){
                    if !reached.insert((p.x,p.y)){continue;}
                    for (dx,dy) in CARDINAL{if let Some(n)=p.offset(dx,dy){if floor.walkable(n)&&!reached.contains(&(n.x,n.y)){queue.push_back(n);}}}
                }
                assert!(reached.contains(&(floor.exit.x,floor.exit.y)));
                assert!(floor.entry.distance(floor.exit)>=13);
                for y in 0..H{for x in 0..W{
                    if floor.tiles[y][x]==Tile::Floor{assert!(reached.contains(&(x,y)));}
                    if x==0||y==0||x==W-1||y==H-1{assert_eq!(floor.tiles[y][x],Tile::Wall);}
                }}
                let mut occupied=HashSet::from([(floor.entry.x,floor.entry.y),(floor.exit.x,floor.exit.y),(floor.altar.x,floor.altar.y)]);
                for item in &floor.items{assert!(occupied.insert((item.pos.x,item.pos.y)));}
                for e in &floor.enemies{assert!(occupied.insert((e.pos.x,e.pos.y)));}
                assert_eq!(floor.boss_alive(),sector==levels_at_depth(depth));
            }}
        }
        assert_eq!(quadrants.len(),4);
    }
    #[test]
    fn multiple_sectors_and_boss_gate(){
        let mut g=Game::new(1);assert_eq!(g.score(),0);
        assert!(g.command(b'>'));assert_eq!(g.depth,1);
        for depth in 1..=LAST_DEPTH{
            for sector in 1..=levels_at_depth(depth){
                assert_eq!((g.depth,g.sector),(depth,sector));g.player=g.floor.exit;
                if g.floor.boss_alive(){
                    assert!(g.command(b'>'));assert_eq!((g.depth,g.sector),(depth,sector));
                    g.floor.enemies.retain(|e|e.kind!=EnemyKind::Warden);
                }
                assert!(g.command(b'>'));
            }
        }
        assert_eq!(g.status,Status::Cleared);assert_eq!(g.cleared_sectors,13);assert_eq!(g.score(),955);
    }
    #[test]
    fn equipment_inventory_sacrifice_and_limits(){
        let mut g=Game::new(9);g.floor.enemies.clear();
        g.inventory=vec![ItemKind::Weapon(Weapon::Maul),ItemKind::Armor(Armor::Plate),ItemKind::Corpse];
        assert!(g.command(b'i'));assert_eq!(g.turns,0);
        assert!(g.command(b'1'));assert_eq!(g.weapon,Weapon::Maul);
        assert_eq!(g.inventory[0],ItemKind::Weapon(Weapon::Knife));
        g.command(b'i');g.command(b'2');assert_eq!(g.armor,Armor::Plate);
        g.player=g.floor.altar;g.command(b'v');g.command(b'2');
        assert_eq!(g.temper,1);assert_eq!(g.sacrifices,1);assert_eq!(g.floor.altar_uses,1);
        assert!(!g.inventory.contains(&ItemKind::Corpse));
        g.inventory=vec![ItemKind::Ration;INVENTORY_CAP];g.floor.items.push(Item{pos:g.player,kind:ItemKind::Potion});
        let n=g.floor.items.len();g.command(b'g');assert_eq!(g.floor.items.len(),n);
    }
    #[test]
    fn hidden_numpad_diagonal_controls_match_vi(){
        for (digit,vi) in [(b'7',b'y'),(b'9',b'u'),(b'1',b'b'),(b'3',b'n')]{
            let mut a=Game::new(31);let mut b=Game::new(31);
            a.floor.enemies.clear();b.floor.enemies.clear();let initial=a.player;
            assert!(a.command(digit));assert!(b.command(vi));assert_eq!(a.player,b.player);
            assert_ne!(a.player,initial);assert_eq!(a.turns,b.turns);
        }
    }
    #[test]
    fn turn_based_hunger_and_coin(){
        let mut g=Game::new(4);g.floor.enemies.clear();g.floor.items.clear();
        g.floor.items.push(Item{pos:g.player,kind:ItemKind::Coin});
        assert!(g.command(b'.'));assert_eq!(g.score(),10);
        g.hp=1;g.food=0;g.turns=4;g.command(b'.');assert_eq!(g.status,Status::Dead);
    }
    #[test]
    fn boss_marks_then_whiffs_if_player_evades(){
        let mut g=Game::new(20);g.floor.enemies.clear();
        let p=g.player;let boss=p.offset(1,0).unwrap();
        g.floor.enemies.push(Enemy{pos:boss,hp:20,kind:EnemyKind::Warden,damage:4,marked:Some(p)});
        g.player=p.offset(0,1).unwrap();let hp=g.hp;
        g.enemies_act();assert_eq!(g.hp,hp);assert!(g.floor.enemies[0].marked.is_none());
        g.floor.enemies[0].marked=Some(g.player);
        g.enemies_act();assert!(g.hp<hp);
    }
}
