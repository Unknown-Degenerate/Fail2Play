//! Bounded, original arcade physics. Coordinates are in terminal cells;
//! substeps resolve each axis independently to avoid tunnelling through bricks.
pub const WIDTH: i16 = 60;
pub const HEIGHT: i16 = 18;
pub const PADDLE_Y: i16 = HEIGHT-2;
pub const FRAME_MS: u64 = 33;
pub const MAX_LIVES: u8 = 5;
const COLS: usize = 12;
const ROWS: usize = 6;
const MAX_BALLS: usize = 6;
const MAX_DROPS: usize = 12;
const LEVELS: [[&[u8;12];6];24] = [
    [b"....####....",b"..########..",b".##......##.",b"##..####..##",b".##......##.",b"...######..."],
    [b"222......222",b".##222222##.",b"##..####..##",b".##..##..##.",b"..##....##..",b"....####...."],
    [b"22##....##22",b"##22####22##",b"##..2222..##",b".##X....X##.",b"..########..",b"...##..##..."],
    [b"222222222222",b"##..3333..##",b"2##X....X##2",b".###2222###.",b"..##....##..",b"....####...."],
    [b"333222222333",b"22##2222##22",b"##X##..##X##",b".22######22.",b"..33333333..",b"....####...."],
    [b"333333333333",b"22#222222#22",b"3X##....##X3",b"2233####3322",b".2222222222.",b"..##.##.##.."],
    [b"...##..##...",b"..222..222..",b".2##....##2.",b"22........22",b".2##....##2.",b"..22222222.."],
    [b"##..##..##..",b"..##..##..##",b"22..22..22..",b"..22..22..22",b"##..##..##..",b"..##..##..##"],
    [b"#..........#",b"##........##",b"222......222",b"2#22....22#2",b"2..333333..2",b"....####...."],
    [b".2222222222.",b"..##.##.##..",b"..##.XX.##..",b"..22....22..",b".333.##.333.",b"...######..."],
    [b"####....####",b"#22#....#22#",b"#22#....#22#",b"####.##.####",b"..##.##.##..",b"....2222...."],
    [b"..22222222..",b".33......33.",b"33..####..33",b"33..#XX#..33",b".33......33.",b"..22222222.."],
    [b"#..#..#..#..",b"22.22.22.22.",b"..#..#..#..#",b".22.22.22.22",b"##..##..##..",b"..33..33..33"],
    [b".##########.",b"##........##",b"#.22222222.#",b"#.2......2.#",b"#.22222222.#",b"##........##"],
    [b"##....##....",b".22..22..22.",b"..3333..3333",b"...##....##.",b"22....22....",b".2222222222."],
    [b"..##....##..",b".2222..2222.",b"33..3333..33",b"##...XX...##",b".222....222.",b"..########.."],
    [b"222..222..22",b"..222..222..",b"XX..####..XX",b"..##....##..",b"3333..333333",b"..##.##.##.."],
    [b".###.##.###.",b"222222222222",b"..33....33..",b"..XX....XX..",b"..33333333..",b".##......##."],
    [b"2222....2222",b"2..2.##.2..2",b"2..2.##.2..2",b"2222....2222",b"..33333333..",b"...##..##..."],
    [b"#.#.#.#.#.#.",b".2.2.2.2.2.2",b"#.#.X..X#.#.",b".3.3.3.3.3.3",b"##..##..##..",b".22..22..22."],
    [b"..33333333..",b".33..##..33.",b"33..X..X..33",b"..22....22..",b".2222222222.",b"#..........#"],
    [b"333333......",b"....333333..",b"..222222....",b"......222222",b"##..##..##..",b"..##..##..##"],
    [b".33......33.",b"3333....3333",b"..2.2222.2..",b".22.XXXX.22.",b"..222..222..",b"...######..."],
    [b"333..33..333",b"3.333..333.3",b"##..####..##",b"..XX....XX..",b"333333333333",b"..##....##.."],
];
const TITLES:[&str;24]=["Handshake","Checksum","Relay","Circuit","Fortress","Final Lock","Twin Gate","Alternator","Funnel","Switchyard","Vaults","Ring Circuit","Weave","Frame","Crosslink","Bridge","Broken Grid","Signal Cage","Twin Keys","Strobe","Halo","Cascade","Array","Firewall"];
const CYCLE:u16=25;
#[derive(Clone,Copy,Debug,PartialEq)]
struct Boss{hp:u16,x:f32,dx:f32,ticks:u16,invulnerable:u8,packets:[Option<(f32,f32)>;6]}
impl Boss{
    fn new(cycle:u16)->Self{Self{hp:18+cycle.min(12)*2,x:30.,dx:0.28,ticks:0,invulnerable:0,packets:[None;6]}}
    fn open(&self)->bool{self.ticks%180>=70}
    fn occupies(&self,x:i16,y:i16)->bool{(2..=3).contains(&y)&&(f32::from(x)-self.x).abs()<=6.}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Power { Wide, Slow, Life, Multi, Charge, Laser }
impl Power {pub fn glyph(self)->char {match self {Self::Wide=>'W',Self::Slow=>'S',Self::Life=>'+',Self::Multi=>'M',Self::Charge=>'C',Self::Laser=>'L'}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Brick { Empty, Solid(u8), Steel }
impl Brick {fn glyph(self)->char {match self {Self::Empty=>' ',Self::Solid(1)=>'#',Self::Solid(n)=>char::from(b'0'+n),Self::Steel=>'X'}}}
#[derive(Clone,Copy,Debug,PartialEq)]
struct Ball {x:f32,y:f32,vx:f32,vy:f32}
#[derive(Clone,Copy,Debug,PartialEq)]
struct Drop {x:i16,y:f32,power:Power}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Phase { Serve, Playing, Lost }
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Game {
    bricks:[Brick;COLS*ROWS],
    balls:[Option<Ball>;MAX_BALLS],
    drops:[Option<Drop>;MAX_DROPS],
    pub level:u16,pub lives:u8,pub score:u64,pub remaining:u8,
    pub paddle:f32,pub phase:Phase,pub paused:bool,pub glide:bool,
    pub wide:u16,pub slow:u16,pub combo:u8,
    direction:i8, hold:u8, rng:u32,
    boss:Option<Boss>,pub charges:u8,pub lasers:u8,pub charging:u8,
    laser_cooldown:u8,flash:[Option<i16>;2],flash_ticks:u8,
}
impl Default for Game {fn default()->Self {Self::new(17)}}
impl Game {
    pub fn new(seed:u32)->Self {
        let mut g=Self{bricks:[Brick::Empty;COLS*ROWS],balls:[None;MAX_BALLS],
            drops:[None;MAX_DROPS],level:1,lives:3,score:0,remaining:0,paddle:30.,
            phase:Phase::Serve,paused:false,glide:false,wide:0,slow:0,combo:0,
            direction:0,hold:0,rng:seed.max(1),boss:None,charges:0,lasers:0,charging:0,laser_cooldown:0,flash:[None;2],flash_ticks:0};
        g.load_level();g
    }
    fn random(&mut self)->u32 {self.rng^=self.rng<<13;self.rng^=self.rng>>17;self.rng^=self.rng<<5;self.rng}
    fn load_level(&mut self) {
        let idx=usize::from((self.level-1)%CYCLE);
        let cycle=(self.level-1)/CYCLE;
        self.remaining=0;self.bricks=[Brick::Empty;COLS*ROWS];
        self.boss=if idx==LEVELS.len(){Some(Boss::new(cycle))}else{None};
        if self.boss.is_some(){self.reset_serve();return;}
        for row in 0..ROWS {for col in 0..COLS {
            let src=if cycle%2==1 {COLS-1-col}else{col};
            let c=LEVELS[idx][row][src];
            let b=match c {b'X'=>Brick::Steel,b'.'=>Brick::Empty,
                _=>Brick::Solid((if c==b'#' {1}else{c-b'0'}+cycle.min(2) as u8).min(3))};
            self.bricks[row*COLS+col]=b;
            if matches!(b,Brick::Solid(_)){self.remaining+=1;}
        }}
        self.reset_serve();
    }
    fn reset_serve(&mut self) {
        self.wide=0;self.slow=0;self.combo=0;self.drops=[None;MAX_DROPS];
        self.charges=0;self.lasers=0;self.charging=0;self.laser_cooldown=0;self.flash_ticks=0;
        if let Some(b)=&mut self.boss{b.packets=[None;6];self.charges=2;self.lasers=6;}
        self.balls=[None;MAX_BALLS];self.paddle=30.;self.paused=false;
        self.direction=0;self.hold=0;self.phase=Phase::Serve;
        self.balls[0]=Some(Ball{x:self.paddle,y:(PADDLE_Y-1) as f32,
            vx:if (self.level%2+u16::from(self.lives))%2==0 {0.70}else{-0.70},vy:-0.48});
    }
    pub fn title(&self)->&'static str {TITLES.get(usize::from((self.level-1)%CYCLE)).copied().unwrap_or("Checksum Sentinel")}
    pub fn boss_status(&self)->Option<(u16,bool)>{self.boss.map(|b|(b.hp,b.open()))}
    pub fn boss_glyph(&self,x:i16,y:i16)->Option<char>{
        if self.flash_ticks>0 && y<PADDLE_Y&&self.flash.contains(&Some(x)){return Some('|');}
        let b=self.boss?;
        if b.occupies(x,y){return Some(if b.open(){'b'}else{'B'});}
        if b.packets.iter().flatten().any(|(px,py)|px.round() as i16==x&&py.round() as i16==y){return Some('!');}
        None
    }
    fn done(&self)->bool{self.boss.map_or(self.remaining==0,|b|b.hp==0)}
    fn hurt_boss(&mut self,amount:u16){
        if let Some(b)=&mut self.boss{
            if b.open()&&b.invulnerable==0&&b.hp>0{
                let damage=amount.min(b.hp); b.hp-=damage;b.invulnerable=3;
                self.score=self.score.saturating_add(100*u64::from(damage));
            }
        }
    }
    pub fn start_charge(&mut self){
        if self.phase==Phase::Playing&&!self.paused&&self.charges>0&&self.charging==0{
            self.charges-=1;self.charging=30;
        }
    }
    pub fn fire_laser(&mut self){
        if self.phase!=Phase::Playing||self.paused||self.lasers==0||self.laser_cooldown>0{return;}
        self.lasers-=1;self.laser_cooldown=7;
        let x=self.paddle_col();
        self.beam((x-3).clamp(0,WIDTH-1),1);
        self.beam((x+3).clamp(0,WIDTH-1),1);
        self.flash=[Some((x-3).clamp(0,WIDTH-1)),Some((x+3).clamp(0,WIDTH-1))];self.flash_ticks=3;
    }
    fn beam(&mut self,x:i16,damage:u8){
        for y in (0..PADDLE_Y).rev(){
            if self.boss.is_some_and(|b|b.occupies(x,y)){self.hurt_boss(damage.into());return;}
            if let Some(i)=Self::brick_at(x,y){
                if self.bricks[i]!=Brick::Empty{self.damage_brick(i,damage);return;}
            }
        }
    }
    /// Aim at the most urgent falling ball; reflect its projected path.
    pub fn bot_target(&self,offset:f32)->f32{
        if let Some(b)=self.balls.iter().flatten().filter(|b|b.vy>0.).max_by(|a,b|a.y.total_cmp(&b.y)){
            let projected=b.x+b.vx*((PADDLE_Y as f32-b.y)/b.vy).max(0.);
            let x=projected.rem_euclid(118.);return ((if x>59.{118.-x}else{x})+offset).clamp(5.,55.);
        }
        if let Some(b)=self.boss{return b.x.clamp(5.,55.);}
        self.balls.iter().flatten().next().map_or(30.,|b|b.x.clamp(5.,55.))
    }
    pub fn half(&self)->i16 {if self.wide>0 {8}else{5}}
    pub fn paddle_col(&self)->i16 {self.paddle.round() as i16}
    pub fn ball_count(&self)->usize {self.balls.iter().flatten().count()}
    pub fn ball_at(&self,x:i16,y:i16)->bool {self.balls.iter().flatten().any(|b|b.x.round() as i16==x&&b.y.round() as i16==y)}
    pub fn covered(&self,x:i16)->bool {x>=self.paddle_col()-self.half() && x<self.paddle_col()+self.half()}
    fn clamp_paddle(&mut self) {let h=self.half() as f32;self.paddle=self.paddle.clamp(h,WIDTH as f32-h);}
    pub fn move_paddle(&mut self,d:i8) {if !self.paused && self.phase!=Phase::Lost {self.direction=d.signum();self.hold=4;}}
    pub fn stop(&mut self){self.direction=0;self.hold=0;}
    pub fn toggle_glide(&mut self){self.glide=!self.glide;self.stop();}
    pub fn launch(&mut self){if self.phase==Phase::Serve {self.phase=Phase::Playing;}}
    pub fn toggle_pause(&mut self){if self.phase==Phase::Playing {self.paused=!self.paused;self.stop();}}
    fn brick_at(x:i16,y:i16)->Option<usize>{
        if !(0..WIDTH).contains(&x)|| !(2..2+ROWS as i16).contains(&y){return None;}
        Some((y as usize-2)*COLS+x as usize/5)
    }
    pub fn brick_glyph(&self,x:i16,y:i16)->char {Self::brick_at(x,y).map_or(' ',|i|self.bricks[i].glyph())}
    pub fn drop_glyph(&self,x:i16,y:i16)->Option<char>{self.drops.iter().flatten().find(|d|d.x==x&&d.y.round() as i16==y).map(|d|d.power.glyph())}
    fn hit(&mut self,x:f32,y:f32)->bool {
        if self.boss.is_some_and(|b|b.occupies(x.round() as i16,y.round() as i16)){self.hurt_boss(1);return true;}
        let Some(i)=Self::brick_at(x.round() as i16,y.round() as i16) else{return false};
        self.damage_brick(i,1)
    }
    fn damage_brick(&mut self,i:usize,damage:u8)->bool{
        let Brick::Solid(hp)=self.bricks[i] else{return self.bricks[i]==Brick::Steel;};
        self.combo=(self.combo+1).min(10);
        self.score=self.score.saturating_add(10+u64::from(self.combo)*2);
        if hp>damage {self.bricks[i]=Brick::Solid(hp-damage);return true;}
        self.bricks[i]=Brick::Empty;self.remaining-=1;
        self.score=self.score.saturating_add(40);
        if self.random()%100<14 {
            let power=match self.random()%6 {0=>Power::Wide,1=>Power::Slow,2=>Power::Life,3=>Power::Multi,4=>Power::Charge,_=>Power::Laser};
            if let Some(slot)=self.drops.iter_mut().find(|s|s.is_none()){
                *slot=Some(Drop{x:(i%COLS) as i16*5+2,y:(2+i/COLS) as f32,power});
            }
        }
        true
    }
    fn catch(&mut self,p:Power){
        self.score=self.score.saturating_add(100);
        match p {
            Power::Wide=>self.wide=450,Power::Slow=>self.slow=300,
            Power::Life=>self.lives=(self.lives+1).min(MAX_LIVES),
            Power::Charge=>self.charges=(self.charges+2).min(6),
            Power::Laser=>self.lasers=(self.lasers+6).min(24),
            Power::Multi=>{
                // Split one existing ball into three (bounded to six total).
                if let Some(b)=self.balls.iter().flatten().next().copied(){
                    for vx in [-0.85,0.85]{
                        if let Some(slot)=self.balls.iter_mut().find(|s|s.is_none()){
                            *slot=Some(Ball{vx,vy:if b.vy<0. {-b.vy.abs()}else{b.vy.abs()},..b});
                        }
                    }
                }
            }
        }
        self.clamp_paddle();
    }
    fn move_drops(&mut self) {
        for i in 0..MAX_DROPS {
            let Some(mut d)=self.drops[i] else{continue};d.y+=0.20;
            if d.y>=PADDLE_Y as f32 {
                self.drops[i]=None;if self.covered(d.x){self.catch(d.power);}
            }else{self.drops[i]=Some(d);}
        }
    }
    fn complete_level(&mut self) {
        self.score=self.score.saturating_add(250*u64::from(self.level));
        self.level=self.level.saturating_add(1);self.load_level();
    }
    fn advance_ball(&mut self,mut b:Ball)->Option<Ball>{
        let speed=(1.+f32::from(self.level.saturating_sub(1).min(12))*0.065)
            *(if self.slow>0 {0.65}else{1.});
        // Four substeps; the largest axis displacement is below half a cell.
        for _ in 0..4 {
            let nx=b.x+b.vx*speed/4.;
            if !(0.0..=f32::from(WIDTH-1)).contains(&nx) {b.vx=-b.vx;}
            else if self.hit(nx,b.y){b.vx=-b.vx;}else{b.x=nx;}
            let ny=b.y+b.vy*speed/4.;
            if ny<0. {b.vy=b.vy.abs();}
            else if b.vy>0. && b.y<PADDLE_Y as f32 && ny>=PADDLE_Y as f32 &&
                self.covered(b.x.round() as i16){
                let offset=((b.x-self.paddle)/f32::from(self.half())).clamp(-1.,1.);
                b.vx=if offset.abs()<0.15 {0.28*b.vx.signum()}else{offset*0.9};
                b.vy=-(0.56-0.18*offset.abs());self.combo=0;
            }else if ny>=HEIGHT as f32-0.5 {return None;}
            else if self.hit(b.x,ny){b.vy=-b.vy;}else{b.y=ny;}
            if self.done() {break;}
        }
        Some(b)
    }
    fn lose_life(&mut self){
        self.lives=self.lives.saturating_sub(1);
        if self.lives==0{self.phase=Phase::Lost;self.drops=[None;MAX_DROPS];self.balls=[None;MAX_BALLS];}
        else{self.reset_serve();}
    }
    pub fn tick(&mut self){
        if self.paused||self.phase==Phase::Lost{return;}
        if self.hold>0||self.glide {self.paddle+=1.5*f32::from(self.direction);self.hold=self.hold.saturating_sub(1);self.clamp_paddle();}
        if self.phase==Phase::Serve {if let Some(b)=&mut self.balls[0]{b.x=self.paddle;}return;}
        self.wide=self.wide.saturating_sub(1);self.slow=self.slow.saturating_sub(1);self.clamp_paddle();
        self.laser_cooldown=self.laser_cooldown.saturating_sub(1);self.flash_ticks=self.flash_ticks.saturating_sub(1);
        if self.charging>0{self.charging-=1;if self.charging==0{
            let x=self.paddle_col();self.beam(x,3);self.flash=[Some(x),None];self.flash_ticks=5;
        }}
        if self.done(){self.complete_level();return;}
        if let Some(mut b)=self.boss{
            b.ticks=b.ticks.wrapping_add(1);b.invulnerable=b.invulnerable.saturating_sub(1);
            b.x+=b.dx;if b.x<8.||b.x>51.{b.x=b.x.clamp(8.,51.);b.dx=-b.dx;}
            if b.ticks%90==0{if let Some(slot)=b.packets.iter_mut().find(|p|p.is_none()){*slot=Some((b.x,4.));}}
            // The sentinel emits slow, visible packets. They hit only at
            // the paddle crossing and disappear outside the board.
            let mut struck=false;
            for slot in &mut b.packets{if let Some((x,old_y))=*slot{
                let y=old_y+0.18;
                if old_y<PADDLE_Y as f32&&y>=PADDLE_Y as f32&&self.covered(x.round() as i16){struck=true;*slot=None;}
                else if y>=HEIGHT as f32{*slot=None;}else{*slot=Some((x,y));}
            }}
            self.boss=Some(b);
            if struck{self.lose_life();return;}
        }
        for i in 0..MAX_BALLS {
            if let Some(b)=self.balls[i]{self.balls[i]=self.advance_ball(b);}
            if self.done() {self.complete_level();return;}
        }
        if self.ball_count()==0 {
            self.lose_life();
        }else{self.move_drops();}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn stages_are_distinct_and_repeat_at_higher_difficulty(){
        let mut g=Game::default();let mut seen=std::collections::HashSet::new();
        for n in 1..=50 {g.level=n;g.load_level();assert!(g.remaining>0||g.boss.is_some());assert!(g.remaining<=72);
            if n<=24 {assert!(seen.insert(g.bricks.map(Brick::glyph)));}
            assert!(g.bricks.iter().filter(|b|matches!(b,Brick::Solid(_))).count()==g.remaining as usize);}
    }
    #[test] fn armor_steel_combo_and_progression(){
        let mut g=Game::default();g.bricks=[Brick::Empty;72];g.bricks[0]=Brick::Solid(2);g.bricks[1]=Brick::Steel;g.remaining=1;
        assert!(g.hit(0.,2.));assert_eq!(g.bricks[0],Brick::Solid(1));assert_eq!(g.score,12);
        assert!(g.hit(5.,2.));assert_eq!(g.score,12);assert!(g.hit(0.,2.));assert_eq!(g.combo,2);
        g.launch();g.tick();assert_eq!(g.level,2);assert_eq!(g.phase,Phase::Serve);
        g.level=6;g.complete_level();assert_eq!(g.level,7);
    }
    #[test] fn power_caps_and_last_ball_loss(){
        let mut g=Game::default();g.launch();
        for _ in 0..8 {g.catch(Power::Multi);g.catch(Power::Life);}
        assert_eq!(g.ball_count(),6);assert_eq!(g.lives,5);
        g.catch(Power::Wide);g.catch(Power::Slow);assert_eq!((g.wide,g.slow),(450,300));
        g.balls=[None;6];g.balls[0]=Some(Ball{x:0.,y:17.49,vx:0.,vy:0.5});g.balls[1]=Some(Ball{x:30.,y:10.,vx:0.3,vy:-0.5});
        g.tick();assert_eq!(g.lives,5);assert_eq!(g.ball_count(),1);
        g.balls=[None;6];g.tick();assert_eq!(g.lives,4);assert_eq!(g.phase,Phase::Serve);
    }
    #[test] fn glide_stop_and_pause(){
        let mut g=Game::default();g.move_paddle(-1);for _ in 0..10{g.tick();}assert_eq!(g.paddle,24.);
        g.toggle_glide();g.move_paddle(1);for _ in 0..20{g.tick();}assert_eq!(g.paddle,54.);
        g.stop();g.tick();assert_eq!(g.paddle,54.);g.launch();g.toggle_pause();let before=g;g.tick();assert_eq!(g,before);
    }
    #[test]fn boss_charge_laser_shield_and_progression(){
        let mut g=Game::default();g.level=25;g.load_level();
        assert_eq!(g.boss_status(),Some((18,false)));assert_eq!(g.charges,2);assert_eq!(g.lasers,6);
        g.launch();g.boss.as_mut().unwrap().x=30.;
        g.fire_laser();assert_eq!(g.boss_status(),Some((18,false)));
        g.boss.as_mut().unwrap().ticks=90;g.laser_cooldown=0;
        g.fire_laser();assert_eq!(g.boss_status(),Some((17,true)));
        g.boss.as_mut().unwrap().invulnerable=0;g.boss.as_mut().unwrap().dx=0.;
        g.balls=[Some(Ball{x:0.,y:10.,vx:0.1,vy:-0.1}),None,None,None,None,None];
        g.start_charge();assert_eq!(g.charges,1);
        for _ in 0..30{g.tick();}
        assert_eq!(g.boss_status(),Some((14,true)));
        g.boss.as_mut().unwrap().hp=1;g.boss.as_mut().unwrap().invulnerable=0;
        g.laser_cooldown=0;g.fire_laser();g.tick();
        assert_eq!(g.level,26);assert!(g.boss.is_none());
    }
    #[test]fn boss_packet_and_power_caps(){
        let mut g=Game::default();g.level=25;g.load_level();g.launch();
        for _ in 0..20 {g.catch(Power::Charge);g.catch(Power::Laser);}
        assert_eq!((g.charges,g.lasers),(6,24));
        g.boss.as_mut().unwrap().packets[0]=Some((g.paddle,PADDLE_Y as f32-0.1));
        g.tick();assert_eq!(g.lives,2);assert_eq!(g.phase,Phase::Serve);
        assert_eq!(g.boss_status(),Some((18,false)));
    }
    #[test]fn legal_input_policy_can_defeat_boss(){
        let mut defeated=false;
        for seed in 1..=12u32{
            let mut g=Game::new(seed);g.level=25;g.load_level();
            let mut rng=seed;
            for t in 0..30_000{
                if g.phase==Phase::Lost{break;}
                if g.level==26{defeated=true;break;}
                g.launch();
                rng=rng.wrapping_mul(1664525).wrapping_add(1013904223);
                let aim=if t%120<60{(rng%7) as f32-3.}else{0.};
                let mut target=g.bot_target(aim);
                // Avoid imminent projectiles when not about to intercept a ball.
                if let Some(b)=g.boss{
                    for (x,y) in b.packets.iter().flatten().copied(){
                        if y>13. && (x-target).abs()<6.{target=(x+if target<x{-7.}else{7.}).clamp(5.,55.);}
                    }
                    if b.open()&&(b.x-g.paddle).abs()<5.{
                        g.fire_laser();g.start_charge();
                    }
                }
                let delta=target-g.paddle;
                if delta.abs()>1.5{g.move_paddle(delta.signum() as i8);}else{g.stop();}
                g.tick();
            }
            if defeated{break;}
        }
        assert!(defeated,"no legal input policy defeated the sentinel");
    }
    #[test] fn bounded_legal_trajectories_and_stage_one_clear(){
        // Legal paddle-only policy, including angle changes. No brick edits.
        let mut cleared=false;
        for seed in 1..=8 {
            let mut g=Game::new(seed); let mut rng=seed;let mut aim=0.;
            for tick in 0..30_000 {
                if g.phase==Phase::Lost{break;}
                if g.level>1 {cleared=true;break;}
                g.launch();
                if let Some(b)=g.balls.iter().flatten().min_by(|a,b|b.y.total_cmp(&a.y)).copied(){
                    if b.vy<0. || tick%90==0 {rng=rng.wrapping_mul(1664525).wrapping_add(1013904223);aim=(rng%9) as f32-4.;}
                    let mut x=b.x;
                    if b.vy>0. {x+=b.vx*((PADDLE_Y as f32-b.y)/b.vy).max(0.);}
                    while x<0.||x>59. {x=if x<0. {-x}else{118.-x};}
                    let target=(x+aim).clamp(5.,55.);
                    if (target-g.paddle).abs()>1.5 {g.move_paddle((target-g.paddle).signum() as i8);}else{g.stop();}
                }
                g.tick();
                assert!(g.ball_count()<=6);
                assert_eq!(g.remaining as usize,g.bricks.iter().filter(|b|matches!(b,Brick::Solid(_))).count());
                assert!(g.balls.iter().flatten().all(|b|(0.0..=59.0).contains(&b.x)&&(0.0..18.0).contains(&b.y)));
            }
        }
        assert!(cleared,"no legal policy cleared first stage");
    }
}
