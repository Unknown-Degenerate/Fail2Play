//! Session-local defensive opponents, never registered as real SSH players.
//! Detection observes game outcomes rather than input cadence or identity.
use super::{Game,Piece,Rival,WIDTH,HEIGHT};
use std::collections::VecDeque;
use std::time::Duration;

const WINDOW:Duration=Duration::from_secs(15);
const RECENT:Duration=Duration::from_secs(5);
const COOLDOWN:Duration=Duration::from_secs(30);
const INTRO:Duration=Duration::from_millis(2400);
const WAVE:Duration=Duration::from_secs(90);
const MAX_SAMPLES:usize=64;

#[derive(Clone,Copy)]
struct Sample {at:Duration,placed:u64,rows:u64}
pub(super) struct Defense {
    samples:VecDeque<Sample>,
    survived:u8,
    solo:Duration,
    master_sent:bool,
    next_sample:Duration,
}
impl Defense {
    pub fn new()->Self {Self{samples:VecDeque::new(),survived:0,solo:COOLDOWN,master_sent:false,next_sample:Duration::ZERO}}
    pub fn observe(&mut self,now:Duration,placed:u64,rows:u64){
        if now<self.next_sample{return;}
        self.next_sample=now+Duration::from_millis(250);
        self.samples.push_back(Sample{at:now,placed,rows});
        while self.samples.len()>MAX_SAMPLES || self.samples.front().is_some_and(|s|now.saturating_sub(s.at)>WINDOW){
            self.samples.pop_front();
        }
    }
    pub fn exceptional(&self,now:Duration)->bool {
        let (Some(first),Some(last))=(self.samples.front(),self.samples.back())else{return false;};
        if now.saturating_sub(last.at)>Duration::from_millis(500) ||
            last.at.saturating_sub(first.at)<Duration::from_secs(12){return false;}
        let recent=self.samples.iter().find(|s|last.at.saturating_sub(s.at)<=RECENT).unwrap_or(last);
        let n=last.placed.saturating_sub(first.placed);
        let r=last.rows.saturating_sub(first.rows);
        // Conservative sustained pace: >=180 placed pieces/minute and
        // >=48 cleared lines/minute, with continued recent progress.
        let ms=last.at.saturating_sub(first.at).as_millis() as u64;
        n.saturating_mul(1000)>=3*ms &&
            r.saturating_mul(5000)>=4*ms &&
            last.placed.saturating_sub(recent.placed)>=12 &&
            last.rows.saturating_sub(recent.rows)>=3
    }
    pub fn advance_solo(&mut self,dt:Duration){self.solo=self.solo.saturating_add(dt).min(COOLDOWN);}
    pub fn ready(&self,now:Duration,in_duel:bool)->Option<u8>{
        if in_duel||self.solo<COOLDOWN||self.master_sent||!self.exceptional(now){None}
        else{Some(self.survived.saturating_add(1).min(6))}
    }
    pub fn survived(&mut self,tier:u8){
        self.solo=Duration::ZERO;
        if tier==6 {self.master_sent=true;}else{self.survived=(self.survived+1).min(5);}
    }
}

#[derive(Clone,Copy)]
pub(super) struct Notice {pub tier:u8,pub phase:u8}
impl Notice {
    pub fn line(self,n:usize)->&'static str{
        // top, bottom, both, neither, at 300 ms intervals.
        if (n==0 && !matches!(self.phase,0|2))||(n==1 && !matches!(self.phase,1|2)){return "";}
        match (self.tier==6,n){
            (false,0)=>"bot play detected",(false,_)=>"enacting defensive measures",
            (true,0)=>"Defensive measures insufficient",(true,_)=>"Enacting Divine Smite",
        }
    }
}

// Selected by the 960-duel calibration/validation sweep.
pub(super) const SMITE_INTERVAL_MS:u64=60;
// Preserve the historical comparison instead of silently speeding it up.
pub(super) const LEGACY_SMITE_INTERVAL_MS:u64=180;
pub(super) const INTERVALS:[u64;6]=[1900,1300,900,600,380,SMITE_INTERVAL_MS];
pub(super) struct Bot {
    pub game:Game,
    pub tier:u8,
    start:Duration,
    next:Duration,
    rng:u64,
}
impl Bot {
    pub fn new(tier:u8,seed:u64,now:Duration)->Self{
        let mut game=Game::new(seed);game.versus=true;
        Self{game,tier,start:now,next:now+INTRO+Duration::from_millis(INTERVALS[tier as usize-1]),rng:if tier==6{(seed^0xD1B54A32D192ED03).max(1)}else{seed.max(1)}}
    }
    pub fn paused(&self,now:Duration)->bool {now.saturating_sub(self.start)<INTRO}
    pub fn notice(&self,now:Duration)->Option<Notice>{
        self.paused(now).then(||Notice{tier:self.tier,phase:((now.saturating_sub(self.start).as_millis()/300)%4) as u8})
    }
    pub fn rival(&self,now:Duration)->Rival{
        Rival{id:-i64::from(self.tier),snapshot:self.game.snapshot(),
            pause_ms:INTRO.saturating_sub(now.saturating_sub(self.start)).as_millis() as u64}
    }
    pub fn expired(&self,now:Duration)->bool{now.saturating_sub(self.start)>=INTRO+WAVE}
    pub fn next_wake(&self,now:Duration)->Duration{
        if self.paused(now){(now+Duration::from_millis(100)).min(self.start+INTRO)}
        else{self.next.min(self.start+INTRO+WAVE)}
    }
    pub fn step(&mut self,now:Duration)->Option<u32>{
        if self.game.dead||now<self.next||self.expired(now){return None;}
        self.next=now+Duration::from_millis(INTERVALS[self.tier as usize-1]);
        Some(self.place())
    }
    fn place(&mut self)->u32 {place_for_tier(&mut self.game,self.tier,&mut self.rng)}
}

pub(super) fn place_for_tier(game:&mut Game,tier:u8,rng:&mut u64)->u32 {
    place_for_tier_with_noise(game,tier,rng,super::bot::SMITE_NOISE_PCT)
}
pub(super) fn place_for_tier_with_noise(game:&mut Game,tier:u8,rng:&mut u64,noise:u8)->u32{
    if tier!=6{return place_for_tier_legacy(game,tier,rng);}
    place_smite(game,rng,noise,super::bot::Goal::Victory)
}
pub(super) fn place_smite(game:&mut Game,rng:&mut u64,noise:u8,goal:super::bot::Goal)->u32{
    if game.dead{return 0;}
    let keys=if super::bot::noise_roll(rng,noise){
        super::bot::random_landing(game,rng).unwrap_or_else(||super::bot::three_ply_keys(game,goal))
    }else{super::bot::three_ply_keys(game,goal)};
    let mut cleared=0;
    for k in keys{cleared+=super::bot::apply_key(game,k);}
    cleared
}
pub(super) fn place_for_tier_legacy(game:&mut Game,tier:u8,rng:&mut u64)->u32 {
        let master=tier==6;
        let mut options=candidates(game,master);
        if options.is_empty(){return game.drop_piece();}
        options.sort_by_key(|c|std::cmp::Reverse(c.value));
        let index=if master {
            // Two-piece lookahead uses only the ordinary next-piece preview.
            master_index(&options)
        }else{
            *rng^=*rng<<13;*rng^=*rng>>7;*rng^=*rng<<17;
            // Lower tiers occasionally select a weaker safe placement.
            let alternatives=match tier {1=>4,2=>3,3=>2,_=>1};
            let safe=options.iter().take(alternatives).take_while(|c|!c.game.dead && c.value>=options[0].value-25).count().max(1);
            if *rng%4==0 {(*rng as usize)%safe}else{0}
        };
        let picked=options.swap_remove(index);
        *game=picked.game; picked.cleared
    }

struct Candidate {game:Game,cleared:u32,value:i32,keys:VecDeque<u8>}
fn shape_key(p:&Piece)->(i32,i32,Vec<(i32,i32)>){
    let mut cells=p.cells.clone();cells.sort_unstable();(p.x,p.y,cells)
}
fn candidates(game:&Game,master:bool)->Vec<Candidate>{
    if game.dead{return vec![];}
    let mut options=Vec::with_capacity(WIDTH*5);
    let mut seen=std::collections::HashSet::new();
    // Try both rotation directions, including wall-kick paths.
    for rotations in [&b""[..],&b"w"[..],&b"ww"[..],&b"z"[..],&b"zz"[..]] {
        let mut rotated=game.clone();
        for &key in rotations {if key==b'w'{rotated.rotate();}else{rotated.rotate_ccw();}}
        let mut trial=rotated.clone();
        while trial.shift(-1,0){}
        loop {
            if seen.insert(shape_key(&trial.active)){
                let mut placed=trial.clone();let cleared=placed.drop_piece();
                let value=evaluate(&placed,cleared,master);
                let mut keys:VecDeque<u8>=rotations.iter().copied().collect();
                let dx=trial.active.x-rotated.active.x;
                for _ in 0..dx.unsigned_abs(){keys.push_back(if dx<0{b'a'}else{b'd'});}
                keys.push_back(b'x');
                options.push(Candidate{game:placed,cleared,value,keys});
            }
            if !trial.shift(1,0){break;}
        }
    }
    options
}
fn master_index(options:&[Candidate])->usize{
    options.iter().take(4).enumerate().max_by_key(|(_,c)|{
        let future=candidates(&c.game,true).iter().map(|n|n.value).max().unwrap_or(-100_000);
        (c.value*2+future,std::cmp::Reverse(c.keys.len()))
    }).map_or(0,|(i,_)|i)
}
/// Actual legal input plans, shared by the ordinary benchmark and the
/// operator's master-bot detector exercise.
pub(super) fn plan_keys(game:&Game,master:bool)->VecDeque<u8>{
    let mut options=candidates(game,master);
    options.sort_by_key(|c|(std::cmp::Reverse(c.value),c.keys.len()));
    if options.is_empty(){return VecDeque::from([b'x']);}
    let i=if master{master_index(&options)}else{0};
    options.swap_remove(i).keys
}
/// Three-ply Seer-derived endurance pilot: only current and preview are known.
pub(super) fn survivor_keys(game:&Game)->VecDeque<u8>{
    super::bot::three_ply_keys(game,super::bot::Goal::Survive)
}
fn evaluate(g:&Game,cleared:u32,master:bool)->i32{
    if g.dead{return -100_000;}
    let mut heights=[0i32;WIDTH];let mut holes=0i32;let mut covered=0i32;
    for x in 0..WIDTH{
        if let Some(y)=(0..HEIGHT).find(|&y|g.board[y][x]!=0){
            heights[x]=(HEIGHT-y) as i32;
            for r in y+1..HEIGHT{if g.board[r][x]==0{holes+=1;covered+=(r-y) as i32;}}
        }
    }
    let high=*heights.iter().max().unwrap();
    let sum:i32=heights.iter().sum();
    let rough:i32=heights.windows(2).map(|p|(p[0]-p[1]).abs()).sum();
    if master {
        // Immediate pressure and avoiding top-outs. No quad setup/bonus.
        let pressure=if cleared>4 {cleared as i32}else{[0,0,1,2,3][cleared as usize]};
        40*cleared as i32+75*pressure-100*holes-3*covered-6*sum-4*rough-12*high
    }else{
        // Prefer an open edge well and quad clears rather than singles.
        // Strong survival penalties ensure the bot can abandon setup.
        let well=if heights[0]<heights[WIDTH-1]{0}else{WIDTH-1};
        let adjacent=if well==0{1}else{WIDTH-2};
        let depth=(heights[adjacent]-heights[well]).clamp(0,4);
        let surface:i32=heights.windows(2).enumerate().filter(|(i,_)| !(*i==0&&well==0||*i==WIDTH-2&&well==WIDTH-1)).map(|(_,p)|(p[0]-p[1]).abs()).sum();
        let reward=[0,45,100,155,330][cleared.min(4) as usize]+100*cleared.saturating_sub(4) as i32;
        reward+8*depth-120*holes-3*covered-4*sum-5*surface-10*high-8*(high-9).max(0).pow(2)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn sample(d:&mut Defense,start:u64,end:u64,fast:bool){
        for t in start..=end{d.observe(Duration::from_secs(t),if fast {4*t}else{t},if fast{t}else{t/4});}
    }
    #[test]fn new_smite_places_one_piece_under_both_noise_extremes(){
        for noise in [0,100]{
            let mut g=Game::new(17);let mut rng=29;
            place_for_tier_with_noise(&mut g,6,&mut rng,noise);
            assert_eq!(g.placed,1);assert!(!g.dead);assert!(g.fits(&g.active));
        }
    }
    #[test]fn detection_requires_sustained_recent_results(){
        let mut d=Defense::new();sample(&mut d,0,11,true);
        assert_eq!(d.ready(Duration::from_secs(11),false),None);
        sample(&mut d,12,15,true);assert_eq!(d.ready(Duration::from_secs(15),false),Some(1));
        assert_eq!(d.ready(Duration::from_secs(15),true),None);
        for t in 16..=21 {d.observe(Duration::from_secs(t),60+(t-15),15);}
        assert_eq!(d.ready(Duration::from_secs(21),false),None);
        let mut human=Defense::new();sample(&mut human,0,90,false);
        assert_eq!(human.ready(Duration::from_secs(90),false),None);
        assert!(human.samples.len()<=MAX_SAMPLES);
    }
    #[test]fn five_waves_require_thirty_seconds_solo_then_one_master(){
        let mut d=Defense::new();sample(&mut d,0,15,true);let mut t=15;
        for tier in 1..=6{
            assert_eq!(d.ready(Duration::from_secs(t),false),Some(tier));
            d.survived(tier);d.advance_solo(Duration::from_secs(29));
            t+=60;sample(&mut d,t-15,t,true);
            assert_eq!(d.ready(Duration::from_secs(t),false),None);
            d.advance_solo(Duration::from_secs(1));
            assert_eq!(d.ready(Duration::from_secs(t),true),None);
        }
        assert_eq!(d.ready(Duration::from_secs(t),false),None);
    }
    #[test]fn flashing_sequence_and_intro_duration(){
        let b=Bot::new(1,17,Duration::ZERO);
        for (phase,(a,c)) in [(true,false),(false,true),(true,true),(false,false)].into_iter().enumerate(){
            let n=b.notice(Duration::from_millis(phase as u64*300)).unwrap();
            assert_eq!((!n.line(0).is_empty(),!n.line(1).is_empty()),(a,c));
        }
        assert!(b.notice(INTRO).is_none());
        assert_eq!(Notice{tier:6,phase:2}.line(0),"Defensive measures insufficient");
        assert_eq!(Notice{tier:6,phase:2}.line(1),"Enacting Divine Smite");
    }
    #[test]fn actual_bot_play_uses_legal_wells_and_bounded_search(){
        for tier in 1..=6{
            let mut b=Bot::new(tier,17,Duration::ZERO);let mut quads=0;
            for _ in 0..100{if b.game.dead{break;}
                assert!(b.game.fits(&b.game.active));assert!(candidates(&b.game,tier==6).len()<=WIDTH*5);
                if b.place()==4 {quads+=1;}
            }
            println!("tier {tier}: {} pieces, {} rows, {quads} quads",b.game.placed,b.game.rows);
            assert!(b.game.placed>=12,"tier {tier} placed {}",b.game.placed);
            assert!(b.game.rows>0,"tier {tier} cleared no lines");
            if tier<6 {assert!(quads>0,"tier {tier} never cleared a quad");}
        }
    }
    #[test]
    #[ignore = "real-time keypress exercise; run separately (about 20 seconds)"]
    fn live_fast_input_triggers_warning_and_accepts_quit() {
        use std::io::{self,Write};
        use std::sync::{mpsc,Arc,atomic::{AtomicBool,Ordering}};
        use std::time::Instant;
        struct Capture {seen:Arc<AtomicBool>,data:Vec<u8>}
        impl Write for Capture {
            fn write(&mut self,bytes:&[u8])->io::Result<usize>{
                self.data.extend_from_slice(bytes);Ok(bytes.len())
            }
            fn flush(&mut self)->io::Result<()>{
                if self.data.windows(b"bot play detected".len()).any(|w|w==b"bot play detected"){
                    self.seen.store(true,Ordering::Relaxed);
                }
                self.data.clear();Ok(())
            }
        }
        assert!(std::env::var_os("TARPIT_MATCH_DB").is_none(),"run with TARPIT_MATCH_DB unset, never against a shared registry");
        let (tx,rx)=mpsc::sync_channel(16);let seen=Arc::new(AtomicBool::new(false));let flag=seen.clone();
        let worker=std::thread::spawn(move||{
            let mut capture=Capture{seen:flag,data:Vec::new()};
            super::super::run(&mut capture,rx,17,None,false).unwrap();
        });
        // Generate only legal W/A/D/X keypresses from known initial seed.
        // The real session loop, real clock and real detector are exercised.
        let mut g=Game::new(17);let start=Instant::now();
        for piece in 0..72 {
            if seen.load(Ordering::Relaxed)||g.dead{break;}
            let mut best:Option<(i32,Game,Vec<u8>)>=None;
            let mut rotated=g.clone();
            for r in 0..4 {
                let mut trial=rotated.clone();
                while trial.shift(-1,0){}
                // From the rotated spawn, move directly toward each
                // candidate rather than emitting the exploratory walk.
                loop {
                    let mut placed=trial.clone();let cleared=placed.drop_piece();
                    let mut path=vec![b'w';r];
                    let diff=trial.active.x-rotated.active.x;
                    path.extend(std::iter::repeat(if diff<0{b'a'}else{b'd'}).take(diff.unsigned_abs() as usize));
                    path.push(b'x');
                    let val=evaluate(&placed,cleared,true);
                    if best.as_ref().is_none_or(|b|val>b.0){best=Some((val,placed,path));}
                    if !trial.shift(1,0){break;}
                }
                rotated.rotate();
            }
            let (_,next,keys)=best.unwrap();g=next;
            for key in keys{if tx.send(key).is_err(){break;}}
            let deadline=start+Duration::from_millis((piece+1)*240);
            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        }
        let quit=tx.send(b'q');drop(tx);worker.join().unwrap();
        assert!(quit.is_ok());assert!(seen.load(Ordering::Relaxed),"real input stream did not trigger warning");
    }
    #[test]fn real_garbage_crosses_bot_well_and_preserves_hidden_rows(){
        let mut player=Game::new(11);player.versus=true;
        let mut b=Bot::new(6,17,Duration::ZERO);
        // Prepare a legal two-line clear on the receiving bot's own well;
        // the ordinary attack cycle is the same as a human opponent.
        for y in HEIGHT-2..HEIGHT {b.game.board[y]=[1;WIDTH];b.game.board[y][0]=0;b.game.board[y][1]=0;}
        b.game.active=Piece{x:0,y:0,kind:3,cells:super::super::SHAPES[3].to_vec()};
        let cleared=b.game.drop_piece();assert_eq!(cleared,2);
        player.add_garbage(b.game.attacks(cleared));
        assert_eq!(player.occupied_rows(),1);
        assert!(player.attack_received);
        let ordinary=player.attacks(3);
        b.game.board[4][0]=1;
        b.game.add_garbage(ordinary);
        assert_eq!(b.game.board[2][0],1);
        assert!(!b.game.dead);
    }
    #[test]fn timed_wave_cannot_hog_session_and_master_is_faster(){
        let mut weak=Bot::new(1,7,Duration::ZERO);let mut master=Bot::new(6,7,Duration::ZERO);
        assert!(weak.step(INTRO).is_none());assert!(master.step(INTRO).is_none());
        assert_eq!(SMITE_INTERVAL_MS,60);
        assert_eq!(super::super::bot::SMITE_NOISE_PCT,0);
        assert!(master.step(INTRO+Duration::from_millis(59)).is_none());
        assert!(master.step(INTRO+Duration::from_millis(60)).is_some());
        assert!(master.step(INTRO+Duration::from_millis(119)).is_none());
        assert!(master.step(INTRO+Duration::from_millis(120)).is_some());
        assert!(weak.step(INTRO+Duration::from_millis(120)).is_none());
        assert!(master.expired(INTRO+WAVE));assert!(master.step(INTRO+WAVE).is_none());
        assert!(weak.expired(INTRO+WAVE));assert!(weak.step(INTRO+WAVE).is_none());
    }
}
