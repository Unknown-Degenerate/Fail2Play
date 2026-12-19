//! Original bounded formation shooter. All game state is local to the session.
pub const WIDTH: i32 = 39;
pub const HEIGHT: i32 = 15;
pub const PLAYER_Y: i32 = HEIGHT-1;
pub const WAVES: u16 = 30;
pub const FRAME_MS: u64 = 100;
const MAX_SHOTS: usize = 16;
const MAX_PLAYER_SHOTS:usize=2;
const FIRE_COOLDOWN:u8=6; // 600ms, independent of input rate or wave transitions.
type Shields=[[u8;WIDTH as usize];HEIGHT as usize];

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Phase { Playing, Won, Lost }
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Action { pub direction:i8, pub fire:bool, pub pulse:bool }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Kind { Scout, Guard, Relay, Bomber, Veil, Tracker, Mothership, Command }
#[derive(Clone,Copy,Debug)]
struct Enemy { x:i32,y:i32,hp:u8,kind:Kind }
impl Enemy{
    fn radius(self)->i32{match self.kind{Kind::Mothership=>2,Kind::Command=>3,_=>0}}
    fn occupies(self,x:i32,y:i32)->bool{self.y==y&&(x-self.x).abs()<=self.radius()}
    fn boss(self)->bool{matches!(self.kind,Kind::Mothership|Kind::Command)}
}
#[derive(Clone,Copy,Debug)]
struct Shot { x:i32,y:i32 }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Payload { Bolt, Blast, Homing }
#[derive(Clone,Copy,Debug)]
struct Hostile {x:i32,y:i32,payload:Payload}
#[derive(Clone,Copy,Debug)]
struct Courier{x:i32,y:i32,dir:i32,dive:bool,age:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Event { None, Hit, Breach, Wave, Pulse, Repair, Boss }

pub struct Game {
    pub x:i32,pub lives:u8,pub wave:u16,pub cleared:u16,pub score:u64,
    pub moves:u64,pub fired:u64,pub pulses:u8,pub phase:Phase,pub event:Event,
    tick:u64,wave_tick:u64,seed:u64,dir:i32,cooldown:u8,invulnerable:u8,
    enemies:Vec<Enemy>,friendly:Vec<Shot>,hostile:Vec<Hostile>,courier:Option<Courier>,
    shields:Shields,initial_enemies:usize,move_clock:u64,
}
impl Game {
    pub fn new(seed:u64)->Self {
        let mut g=Self{x:WIDTH/2,lives:3,wave:1,cleared:0,score:0,moves:0,fired:0,pulses:1,
            phase:Phase::Playing,event:Event::None,tick:0,wave_tick:0,seed:seed.max(1),dir:1,
            cooldown:0,invulnerable:0,shields:[[0;WIDTH as usize];HEIGHT as usize],initial_enemies:0,move_clock:0,enemies:Vec::with_capacity(32),friendly:Vec::with_capacity(MAX_SHOTS),hostile:Vec::with_capacity(MAX_SHOTS),courier:None};
        for center in [7,19,31]{g.restore_bunker(center);}
        g.setup_wave();g
    }
    fn random(&mut self)->u64 {
        self.seed^=self.seed<<13;self.seed^=self.seed>>7;self.seed^=self.seed<<17;self.seed
    }
    pub fn chapter(&self)->&'static str {
        match self.wave {1..=10=>"PERIMETER",11..=20=>"RELAY BELT",_=>"CORE NETWORK"}
    }
    pub fn enemies(&self)->usize {self.enemies.len()}
    pub fn boss_status(&self)->Option<(&'static str,u8)> {
        self.enemies.iter().find(|e|e.boss()).map(|e|(match e.kind{
            Kind::Mothership=>match self.wave{5=>"MOTHERSHIP I",15=>"MOTHERSHIP II",_=>"MOTHERSHIP III"},
            _=>match self.wave{10=>"COMMAND & CONTROL I",20=>"COMMAND & CONTROL II",_=>"COMMAND & CONTROL III"},
        },e.hp))
    }
    fn restore_bunker(&mut self,center:usize){
        for x in center-2..=center+2 {self.shields[(PLAYER_Y-4) as usize][x]=3;}
        for x in [center-2,center+2]{self.shields[(PLAYER_Y-3) as usize][x]=2;}
    }
    fn bunker_hp(&self,center:usize)->u32{
        (center-2..=center+2).map(|x|u32::from(self.shields[(PLAYER_Y-4) as usize][x])+
            u32::from(self.shields[(PLAYER_Y-3) as usize][x])).sum()
    }
    fn repair_weakest(&mut self,mut points:u8){
        let center=[7usize,19,31].into_iter().min_by_key(|&c|self.bunker_hp(c)).unwrap();
        // Restore damage one cell at a time, then top up surviving cells.
        for hp in 0..3{
            for (y,x,max) in (center-2..=center+2).map(|x|((PLAYER_Y-4) as usize,x,3u8))
                .chain([center-2,center+2].into_iter().map(|x|((PLAYER_Y-3) as usize,x,2u8))){
                let cell=&mut self.shields[y][x];
                if *cell==hp&&*cell<max&&points>0{*cell+=1;points-=1;}
            }
        }
        self.event=Event::Repair;
    }
    fn setup_wave(&mut self) {
        self.enemies.clear();self.friendly.clear();self.hostile.clear();self.courier=None;
        self.wave_tick=0;self.move_clock=0;self.dir=if self.wave%2==1 {1}else{-1};
        self.pulses=if self.wave%5==0 {2}else{1};
        self.invulnerable=8;
        // Bunker damage persists across waves; only repair rewards restore it.
        if self.wave%5==0 {
            let kind=if self.wave%10==0{Kind::Command}else{Kind::Mothership};
            self.enemies.push(Enemy{x:WIDTH/2,y:1,hp:8+(self.wave/5) as u8*2,kind});
            for (i,x) in [6,12,26,32].into_iter().enumerate(){
                let kind=if self.wave>=20&&i%2==1{Kind::Tracker}
                    else if self.wave>=10&&i%2==0{Kind::Bomber}else{Kind::Guard};
                self.enemies.push(Enemy{x,y:3+(i%2) as i32,hp:if kind==Kind::Guard{2}else{1},kind});
            }
        } else {
            let rows=if self.wave<4 {2}else if self.wave<10 {3}else{4};
            let columns=if self.wave<7 {5}else{6};
            for r in 0..rows {for c in 0..columns {
                // Six internally generated patterns, alternating spacing and
                // asymmetric notches; no imported formation layouts.
                let v=(self.wave as i32+r*3+c*5)%6;
                if self.wave>2 && v==0 && r>0 {continue;}
                let x=7+c*4+if r%2==1 {2}else{0};
                let y=1+r*2;
                let kind=if self.wave>=9&&v==5{Kind::Tracker}
                    else if self.wave>=7&&v==4{Kind::Veil}
                    else if self.wave>=3&&v==3{Kind::Bomber}
                    else if self.wave>=6&&v==1{Kind::Relay}
                    else if self.wave>=4&&v==2{Kind::Guard}
                    else {Kind::Scout};
                self.enemies.push(Enemy{x,y,hp:if kind==Kind::Guard{2}else{1},kind});
            }}
        }
        self.initial_enemies=self.enemies.len();
    }
    pub fn animation_phase(&self)->bool {self.tick/4%2==1}
    pub fn shield_health(&self)->u32 {
        self.shields.iter().flatten().map(|&hp|u32::from(hp)).sum()
    }
    pub fn laser_ready(&self)->bool{self.cooldown==0&&self.friendly.len()<MAX_PLAYER_SHOTS}
    fn strike_shield(shields:&mut Shields,shot:Shot)->bool{
        if !(0..WIDTH).contains(&shot.x)||!(0..HEIGHT).contains(&shot.y){return false;}
        let hp=&mut shields[shot.y as usize][shot.x as usize];
        if *hp==0{return false;}
        *hp-=1;true
    }
    fn absorb_hostile(&mut self){
        self.hostile.retain(|&shot|{
            if !Self::strike_shield(&mut self.shields,Shot{x:shot.x,y:shot.y}){return true;}
            if shot.payload==Payload::Blast{
                // Localized explosion damages the impact and neighboring cells.
                for (dx,dy) in [(0,0),(0,0),(-1,0),(1,0),(0,-1),(0,1)] {
                    Self::strike_shield(&mut self.shields,Shot{x:shot.x+dx,y:shot.y+dy});
                }
            }
            false
        });
    }
    fn movement_interval(&self)->u64 {
        let base=8u64.saturating_sub((self.wave as u64-1)/4).max(4);
        let initial=self.initial_enemies.max(1) as u64;
        let remaining=self.enemies.len().max(1) as u64;
        // Progressively shorten movement delays as the formation thins.
        // Keep a finite 200ms minimum, including a lone survivor.
        if initial<=1 {return base;}
        2+(base-2)*(remaining.min(initial)-1)/(initial-1)
    }
    fn fire_interval(&self)->u64 {(20u64.saturating_sub(self.wave as u64/2)).max(9)}
    fn hurt(&mut self) {
        if self.invulnerable==0 {
            self.lives-=1;self.event=Event::Hit;self.invulnerable=15;
            if self.lives==0 {self.phase=Phase::Lost;}
        }
    }
    fn resolve_hits(&mut self) {
        let mut i=0;
        while i<self.friendly.len() {
            let shot=self.friendly[i];
            if Self::strike_shield(&mut self.shields,shot){
                self.friendly.remove(i);continue;
            }
            if self.courier.is_some_and(|c|c.x==shot.x&&c.y==shot.y){
                self.friendly.remove(i);self.courier=None;self.score+=175;
                self.repair_weakest(12);continue;
            }
            if let Some(j)=self.enemies.iter().position(|e|e.occupies(shot.x,shot.y)) {
                self.friendly.remove(i);
                self.enemies[j].hp-=1;
                if self.enemies[j].hp==0 {
                    let enemy=self.enemies.remove(j);
                    self.score+=match enemy.kind{
                        Kind::Scout=>50,Kind::Guard=>100,Kind::Relay=>150,Kind::Bomber=>125,
                        Kind::Veil=>175,Kind::Tracker=>200,Kind::Mothership=>1000,Kind::Command=>1500,
                    };
                    if enemy.boss(){
                        self.repair_weakest(19);
                        if enemy.kind==Kind::Command{self.lives=self.lives.saturating_add(1).min(3);}
                        self.event=Event::Boss;
                    }
                }
            } else {i+=1;}
        }
    }
    fn fire_enemies(&mut self) {
        if self.enemies.is_empty()||self.hostile.len()>=MAX_SHOTS{return;}
        let entropy=self.random();
        let boss=self.enemies.iter().find(|e|e.boss()).copied();
        let shooter=if let Some(b)=boss.filter(|_|entropy%2==0){b}else{
            let chosen=if entropy%3==0{self.enemies[(entropy as usize)%self.enemies.len()]}
            else{*self.enemies.iter().min_by_key(|e|(e.x-self.x).abs()).unwrap()};
            *self.enemies.iter().filter(|e|e.occupies(chosen.x,e.y)).max_by_key(|e|e.y).unwrap()
        };
        let volley:&[(i32,Payload)]=match shooter.kind{
            Kind::Mothership if self.wave>=15=>&[(-2,Payload::Bolt),(0,Payload::Blast),(2,Payload::Bolt)],
            Kind::Mothership=>&[(-2,Payload::Bolt),(0,Payload::Bolt),(2,Payload::Bolt)],
            Kind::Command if self.wave>=20=>&[(-3,Payload::Homing),(0,Payload::Blast),(3,Payload::Homing)],
            Kind::Command=>&[(-3,Payload::Bolt),(0,Payload::Blast),(3,Payload::Bolt)],
            Kind::Relay=>&[(-1,Payload::Bolt),(1,Payload::Bolt)],
            Kind::Bomber=>&[(0,Payload::Blast)],Kind::Tracker=>&[(0,Payload::Homing)],
            _=>&[(0,Payload::Bolt)],
        };
        for &(offset,payload) in volley{
            let x=shooter.x+offset;
            if (0..WIDTH).contains(&x)&&self.hostile.len()<MAX_SHOTS{
                self.hostile.push(Hostile{x,y:shooter.y+1,payload});
            }
        }
    }
    fn advance_courier(&mut self){
        if self.courier.is_none()&&self.wave_tick%80==60{
            let dir=if self.random()%2==0{1}else{-1};
            let dive=self.wave>=11&&(self.wave_tick/80+self.wave as u64)%3==0;
            self.courier=Some(Courier{x:if dir>0{0}else{WIDTH-1},y:0,dir,dive,age:0});
        }
        let Some(mut c)=self.courier else{return;};
        if self.tick%2!=0{return;}
        c.age+=1;
        if c.dive&&c.age>=6{
            c.x+=(self.x-c.x).signum();c.y+=1;
            if c.y>=PLAYER_Y-1{
                if (c.x-self.x).abs()<=1{self.hurt();}
                self.courier=None;return;
            }
            if (0..HEIGHT).contains(&c.y){self.shields[c.y as usize][c.x as usize]=0;}
        }else{c.x+=c.dir;}
        self.courier=(0..WIDTH).contains(&c.x).then_some(c);
    }
    pub fn step(&mut self,action:Action) {
        if self.phase!=Phase::Playing {return;}
        self.event=Event::None;self.tick+=1;self.wave_tick+=1;
        self.cooldown=self.cooldown.saturating_sub(1);self.invulnerable=self.invulnerable.saturating_sub(1);
        let nx=(self.x+action.direction.clamp(-1,1) as i32).clamp(0,WIDTH-1);
        if nx!=self.x {self.moves+=1;self.x=nx;}
        if action.pulse&&self.pulses>0 {
            self.pulses-=1;
            self.hostile.retain(|s|(s.x-self.x).abs()>4);
            self.event=Event::Pulse;
        }
        if action.fire&&self.laser_ready() {
            self.friendly.push(Shot{x:self.x,y:PLAYER_Y-1});
            self.fired+=1;self.cooldown=FIRE_COOLDOWN;
        }
        self.resolve_hits();
        for shot in &mut self.friendly {shot.y-=1;}
        self.friendly.retain(|s|s.y>=0);
        self.resolve_hits();
        self.move_clock+=1;
        if !self.enemies.is_empty()&&self.move_clock>=self.movement_interval() {
            self.move_clock=0;
            if self.enemies.iter().any(|e|e.x+self.dir-e.radius()<0||e.x+self.dir+e.radius()>=WIDTH) {
                self.dir=-self.dir;
                for e in &mut self.enemies {e.y+=1;}
            } else {for e in &mut self.enemies {e.x+=self.dir;}}
            for e in &self.enemies {
                if (0..HEIGHT).contains(&e.y){for x in e.x-e.radius()..=e.x+e.radius(){
                    self.shields[e.y as usize][x as usize]=0;
                }}
            }
            self.resolve_hits();
        }
        self.advance_courier();
        self.resolve_hits();
        if self.phase==Phase::Lost{return;}
        self.absorb_hostile();
        if self.tick%2==0 {
            for shot in &mut self.hostile {
                if shot.payload==Payload::Homing&&self.tick%6==0&&shot.y<PLAYER_Y-3{
                    shot.x+=(self.x-shot.x).signum();
                }
                shot.y+=1;
            }
        }
        self.absorb_hostile();
        let hit=self.hostile.iter().any(|s|s.y>=PLAYER_Y&&(s.x-self.x).abs()<=if s.payload==Payload::Blast{1}else{0});
        self.hostile.retain(|s|s.y<PLAYER_Y);
        if hit {self.hurt();}
        if self.phase==Phase::Lost {return;}
        if self.enemies.iter().any(|e|e.y>=PLAYER_Y-1) {
            // A breach costs a life, but preserves enemy damage/kills so it
            // cannot be used to farm scores by repeatedly resetting a wave.
            self.lives-=1;self.event=Event::Breach;
            if self.lives==0 {self.phase=Phase::Lost;return;}
            let top=self.enemies.iter().map(|e|e.y).min().unwrap_or(1);
            for e in &mut self.enemies {e.y-=top-1;}
            self.hostile.clear();self.friendly.clear();self.invulnerable=15;
        }
        if self.wave_tick%self.fire_interval()==0 {self.fire_enemies();self.absorb_hostile();}
        if self.enemies.is_empty() {
            self.cleared+=1;self.score+=200*self.wave as u64;self.event=Event::Wave;
            if self.cleared==WAVES {self.phase=Phase::Won;}
            else {self.wave+=1;self.setup_wave();}
        }
    }
    pub fn glyph(&self,x:i32,y:i32)->char {
        if y==PLAYER_Y&&x==self.x {'^'}
        else if self.courier.is_some_and(|c|c.x==x&&c.y==y){'U'}
        else if let Some(e)=self.enemies.iter().find(|e|e.occupies(x,y)) {
            match e.kind {
                Kind::Scout=>'v',Kind::Guard=>if e.hp>1{'H'}else{'h'},Kind::Relay=>'r',
                Kind::Bomber=>'B',Kind::Veil=>if self.tick/6%3==0{'~'}else{'V'},Kind::Tracker=>'T',
                Kind::Mothership=>if x==e.x{'M'}else if x==e.x-e.radius(){'['}else if x==e.x+e.radius(){']'}else{'m'},
                Kind::Command=>if x==e.x{'C'}else if x==e.x-e.radius(){'['}else if x==e.x+e.radius(){']'}else{'c'},
            }
        } else if self.shields[y as usize][x as usize]>0 {match self.shields[y as usize][x as usize]{3=>'#',2=>'+',_=>'.'}}
        else if self.friendly.iter().any(|s|s.x==x&&s.y==y) {'|'}
        else if let Some(s)=self.hostile.iter().find(|s|s.x==x&&s.y==y) {match s.payload{Payload::Bolt=>'!',Payload::Blast=>'*',Payload::Homing=>'?'}}
        else {' '}
    }
    // Predict the fleet's horizontal movement over a single projectile
    // flight. Legal player inputs only; no direct damage or invulnerability.
    fn predicted_x(&self,e:Enemy)->i32 {
        let interval=self.movement_interval();
        let ahead=(PLAYER_Y-e.y-2).max(0) as u64;
        let steps=(self.move_clock+ahead)/interval;
        let min=self.enemies.iter().map(|e|e.x-e.radius()).min().unwrap_or(0);
        let max=self.enemies.iter().map(|e|e.x+e.radius()).max().unwrap_or(WIDTH-1);
        let mut dx=0;let mut dir=self.dir;
        for _ in 0..steps {
            if min+dx+dir<0||max+dx+dir>=WIDTH {dir=-dir;}else{dx+=dir;}
        }
        e.x+dx
    }
    pub fn bot_action(&self)->Action {
        let target=self.enemies.iter().map(|&e|{
            let x=self.predicted_x(e);
            (e,self.x.clamp(x-e.radius(),x+e.radius()))
        }).min_by_key(|(e,x)|((self.x-*x).abs()*3-e.y,if e.boss(){0}else{1}))
            .map_or(self.x,|(_,x)|x);
        let target=if let Some(c)=self.courier.filter(|c|!c.dive&&self.shield_health()<38){
            (c.x+c.dir*((PLAYER_Y-c.y)/2)).clamp(0,WIDTH-1)
        }else{target};
        let risk=|x:i32| self.hostile.iter().filter(|s|(s.x-x).abs()<=if s.payload==Payload::Blast{1}else{0}&&s.y>=PLAYER_Y-5)
            .map(|s|10+(s.y-PLAYER_Y+5)*15).sum::<i32>();
        let direction=[-1i8,0,1].into_iter().filter(|&d|(0..WIDTH).contains(&(self.x+d as i32)))
            .min_by_key(|&d| {
                let x=self.x+d as i32;
                risk(x)*10+(target-x).abs()*3+d.abs() as i32
            }).unwrap_or(0);
        Action{direction,fire:self.laser_ready(),pulse:self.pulses>0&&risk(self.x+direction as i32)>0&&self.invulnerable==0}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn campaign_has_three_motherships_and_three_command_centers(){
        let mut g=Game::new(1);let mut mothers=0;let mut commands=0;
        for wave in 1..=WAVES{
            g.wave=wave;g.setup_wave();
            for e in &g.enemies{
                if e.kind==Kind::Mothership{mothers+=1;assert_eq!(e.radius(),2);}
                if e.kind==Kind::Command{commands+=1;assert_eq!(e.radius(),3);}
            }
        }
        assert_eq!((mothers,commands),(3,3));
    }
    #[test]fn blast_damages_bunker_neighbors_and_homing_stays_bounded(){
        let mut g=Game::new(5);let y=PLAYER_Y-4;
        g.hostile.push(Hostile{x:7,y,payload:Payload::Blast});g.absorb_hostile();
        assert_eq!(g.shields[y as usize][7],0);
        assert_eq!(g.shields[y as usize][6],2);
        assert_eq!(g.shields[y as usize][8],2);
        g.tick=5;g.x=0;g.hostile.push(Hostile{x:1,y:2,payload:Payload::Homing});
        g.step(Action::default());assert_eq!(g.hostile[0].x,0);
    }
    #[test]fn courier_repairs_only_weakest_bunker_and_boss_can_be_hit_on_flank(){
        let mut g=Game::new(1);g.shields[(PLAYER_Y-4) as usize][7]=0;
        g.shields[(PLAYER_Y-4) as usize][19]=1;
        g.courier=Some(Courier{x:10,y:0,dir:1,dive:false,age:0});
        g.friendly.push(Shot{x:10,y:0});g.resolve_hits();
        assert!(g.courier.is_none());assert_eq!(g.bunker_hp(7),19);assert_eq!(g.bunker_hp(19),17);
        g.wave=5;g.setup_wave();let boss=g.enemies[0];
        g.friendly.push(Shot{x:boss.x-2,y:boss.y});g.resolve_hits();
        assert_eq!(g.enemies[0].hp,boss.hp-1);
    }
    #[test]fn diving_courier_descends_and_does_not_block_wave_completion(){
        let mut g=Game::new(1);g.wave=11;g.setup_wave();
        g.courier=Some(Courier{x:12,y:1,dir:1,dive:true,age:6});
        g.tick=2;g.x=15;g.advance_courier();
        let c=g.courier.unwrap();assert_eq!((c.x,c.y),(13,2));
        g.enemies.clear();g.step(Action::default());
        assert_eq!(g.wave,12);assert!(g.courier.is_none());
    }
    #[test]fn boss_frames_stay_in_ordinary_terminal_bounds(){
        let mut g=Game::new(3);
        for wave in [5,10,15,20,25,30]{
            g.wave=wave;g.setup_wave();
            let mut out=Vec::new();
            super::super::draw(&mut out,&g,false,"Boss encounter").unwrap();
            let frame=String::from_utf8(out).unwrap();
            assert!(frame.lines().count()<=24);
            assert!(frame.lines().all(|l|l.len()<=80));
            assert!(frame.contains("BOSS HP"));
            assert!(frame.contains(if wave%10==0{"COMMAND & CONTROL"}else{"MOTHERSHIP"}));
        }
    }
    #[test]fn firing_rate_cannot_be_bypassed_by_wave_change_or_spam(){
        let mut g=Game::new(1);
        g.step(Action{fire:true,..Action::default()});
        assert_eq!(g.fired,1);
        g.wave+=1;g.setup_wave();
        assert!(!g.laser_ready());
        for _ in 0..FIRE_COOLDOWN-1 {g.step(Action{fire:true,..Action::default()});assert_eq!(g.fired,1);}
        g.step(Action{fire:true,..Action::default()});
        assert_eq!(g.fired,2);
        for _ in 0..100 {g.step(Action{fire:true,..Action::default()});assert!(g.friendly.len()<=MAX_PLAYER_SHOTS);}
        assert!(g.fired<=1+106/6);
    }
    #[test]fn bunker_cells_absorb_both_lasers_and_hostile_shots(){
        let mut g=Game::new(1);let y=PLAYER_Y-4;let x=7;
        let initial=g.shield_health();
        g.friendly.push(Shot{x,y});g.resolve_hits();
        assert!(g.friendly.is_empty());assert_eq!(g.glyph(x,y),'+');
        g.hostile.push(Hostile{x,y,payload:Payload::Bolt});g.absorb_hostile();
        assert!(g.hostile.is_empty());assert_eq!(g.glyph(x,y),'.');
        g.hostile.push(Hostile{x,y,payload:Payload::Bolt});g.absorb_hostile();
        assert_eq!(g.glyph(x,y),' ');assert_eq!(g.shield_health(),initial-3);
        g.friendly.push(Shot{x,y});g.resolve_hits();assert_eq!(g.friendly.len(),1);
        g.setup_wave();assert_eq!(g.shield_health(),initial-3);
        g.repair_weakest(12);assert_eq!(g.shield_health(),initial);
    }
    #[test]fn formation_accelerates_monotonically_as_ships_are_destroyed(){
        let mut g=Game::new(1);
        let first=g.movement_interval();let mut prev=first;
        while g.enemies.len()>1 {
            g.enemies.pop();
            let next=g.movement_interval();assert!(next<=prev);assert!(next>=2);prev=next;
        }
        assert_eq!(prev,2);assert!(prev<first);
    }
    #[test]fn all_waves_unique_bounded_and_progressive() {
        let mut g=Game::new(1);
        for wave in 1..=WAVES {
            g.wave=wave;g.setup_wave();
            assert!(!g.enemies.is_empty()&&g.enemies.len()<=32);
            assert!(g.enemies.iter().all(|e|e.x-e.radius()>=0&&e.x+e.radius()<WIDTH&&e.y<PLAYER_Y));
            assert_eq!(g.boss_status().is_some(),wave%5==0);
            for (i,e) in g.enemies.iter().enumerate(){assert!(!g.enemies[..i].iter().any(|o|o.x==e.x&&o.y==e.y));}
        }
        assert!(g.movement_interval()<Game::new(1).movement_interval());
    }
    #[test]fn hits_guard_and_score_once() {
        let mut g=Game::new(1);g.enemies=vec![Enemy{x:10,y:5,hp:2,kind:Kind::Guard}];
        g.friendly.push(Shot{x:10,y:5});g.resolve_hits();assert_eq!(g.enemies[0].hp,1);assert_eq!(g.score,0);
        g.friendly.push(Shot{x:10,y:5});g.resolve_hits();assert!(g.enemies.is_empty());assert_eq!(g.score,100);
        g.resolve_hits();assert_eq!(g.score,100);
    }
    #[test]fn pulse_and_hit_rules() {
        let mut g=Game::new(1);g.invulnerable=0;g.tick=1;
        g.hostile.push(Hostile{x:g.x,y:PLAYER_Y-1,payload:Payload::Bolt});
        g.step(Action{pulse:true,..Action::default()});assert_eq!(g.lives,3);assert_eq!(g.pulses,0);
        g.tick=3;g.hostile.push(Hostile{x:g.x,y:PLAYER_Y-1,payload:Payload::Bolt});g.step(Action::default());assert_eq!(g.lives,2);
        g.tick=5;g.hostile.push(Hostile{x:g.x,y:PLAYER_Y-1,payload:Payload::Bolt});g.step(Action::default());assert_eq!(g.lives,2);
    }
    #[test]fn breach_preserves_damage_and_cannot_farm_kills() {
        let mut g=Game::new(1);g.enemies=vec![Enemy{x:10,y:PLAYER_Y-1,hp:1,kind:Kind::Guard}];g.score=100;
        g.step(Action::default());assert_eq!((g.lives,g.enemies[0].hp,g.enemies[0].y,g.score),(2,1,1,100));
    }
    #[test]fn input_and_projectiles_bounded() {
        let mut g=Game::new(1);
        for _ in 0..500 {g.step(Action{direction:127,fire:true,pulse:true});assert!(g.x<WIDTH&&g.friendly.len()<=MAX_SHOTS&&g.hostile.len()<=MAX_SHOTS);}
        assert!(g.fired<=84);
    }
    #[test]
    #[ignore = "expanded campaign balance: run explicitly on the operator host"]
    fn legal_bots_clear_campaign() {
        for seed in 1..=8 {
            let mut g=Game::new(seed);
            for _ in 0..18_000 {
                if g.phase!=Phase::Playing {break;}
                g.step(g.bot_action());
            }
            assert_eq!(g.phase,Phase::Won,"seed {seed}, wave {}, lives {}, score {}",g.wave,g.lives,g.score);
            assert_eq!(g.cleared,WAVES);
        }
    }
}
