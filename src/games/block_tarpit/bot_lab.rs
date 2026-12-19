//! Operator-only virtual-clock bot evaluation. No production DB, matchmaking,
//! renderer, score writes, sleeps, or detector overrides.
use super::{bot,defense,garbage::Attack,Game,TICK};
use std::{collections::VecDeque,fs::OpenOptions,io::{self,BufWriter,Write},path::Path,time::Instant};

#[derive(Clone,Copy)]
enum Kind { Spectator(&'static str), Tier(u8), LegacySmite, SweepSmite{interval:u64,noise:u8,pressure:u8}, Master, Survivor }
const KINDS:[Kind;13]=[
    Kind::Spectator("steady"),Kind::Spectator("hunter"),Kind::Spectator("seer"),Kind::Spectator("seer-pure"),
    Kind::Tier(1),Kind::Tier(2),Kind::Tier(3),Kind::Tier(4),Kind::Tier(5),Kind::Tier(6),
    Kind::LegacySmite,Kind::Master,Kind::Survivor,
];
impl Kind{
    fn name(self)->&'static str{match self{
        Self::Spectator(s)=>s,Self::Tier(1)=>"defense-1",Self::Tier(2)=>"defense-2",
        Self::Tier(3)=>"defense-3",Self::Tier(4)=>"defense-4",Self::Tier(5)=>"defense-5",
        Self::Tier(6)=>"divine-smite",Self::Tier(_)=>unreachable!(),
        Self::LegacySmite=>"divine-smite-legacy",Self::SweepSmite{..}=>"divine-smite-sweep",Self::Master=>"master-pilot",Self::Survivor=>"survivor",
    }}
}
struct Arena{
    game:Game,kind:Kind,spectator:Option<bot::Bot>,keys:VecDeque<u8>,
    planned:u64,planned_y:i32,rng:u64,next_action:u64,next_gravity:u64,key_ms:u64,noise:u8,
    quads:u64,garbage_rows:u64,patterns:u64,cascade_rows:u64,
}
impl Arena{
    fn new(kind:Kind,seed:u64,duel:bool,key_ms:u64,seer_noise:u8,smite_noise:u8)->Self{
        let mut game=Game::new(seed);game.versus=duel;
        let noise=match kind{Kind::Spectator("seer")=>seer_noise,Kind::Tier(6)=>smite_noise,Kind::SweepSmite{noise,..}=>noise,_=>0};
        Self{game,kind,noise,spectator:match kind{Kind::Spectator(s)=>Some(bot::Bot::seeded(bot::Style::by_name(s),seed,noise)),_=>None},
            keys:VecDeque::new(),planned:u64::MAX,planned_y:i32::MIN,rng:if matches!(kind,Kind::Tier(6)|Kind::SweepSmite{..}){(seed^0xD1B54A32D192ED03).max(1)}else{seed.max(1)},next_action:match kind{Kind::Tier(t)=>defense::INTERVALS[t as usize-1],Kind::LegacySmite=>defense::LEGACY_SMITE_INTERVAL_MS,Kind::SweepSmite{interval,..}=>interval,_=>0},
            next_gravity:if matches!(kind,Kind::Tier(6)|Kind::SweepSmite{..}){u64::MAX}else{TICK.as_millis() as u64},key_ms:if matches!(kind,Kind::Survivor){super::survivor_interval(duel).as_millis() as u64}else{key_ms},quads:0,garbage_rows:0,patterns:0,cascade_rows:0}
    }
    fn next(&self)->u64{self.next_action.min(self.next_gravity)}
    fn invalidate(&mut self){
        self.keys.clear();self.planned=u64::MAX;
        if let Some(b)=&mut self.spectator{b.invalidate();}
    }
    fn collect(&mut self,cleared:u32,attack:&mut Attack){
        if cleared==4{self.quads+=1;}
        let a=self.game.attacks(cleared);
        self.garbage_rows+=u64::from(a.lines);
        self.patterns+=u64::from(a.patterns);
        self.cascade_rows+=a.cascade_sizes().map(u64::from).sum::<u64>();
        attack.accumulate(a);
    }
    fn step(&mut self,now:u64)->Attack{
        let mut attack=Attack::default();
        if self.game.dead{return attack;}
        if self.next_gravity<=now{
            let rows=self.game.step();
            self.next_gravity=now+TICK.as_millis() as u64;
            self.collect(rows,&mut attack);
        }
        if self.game.dead||self.next_action>now{return attack;}
        let rows=match self.kind{
            Kind::Spectator(_)=>{
                self.next_action=now+self.key_ms;
                self.spectator.as_mut().unwrap().act(&mut self.game).1
            }
            Kind::Tier(t)=>{
                self.next_action=now+defense::INTERVALS[t as usize-1];
                defense::place_for_tier_with_noise(&mut self.game,t,&mut self.rng,self.noise)
            }
            Kind::SweepSmite{interval,noise,pressure}=>{
                self.next_action=now+interval;
                defense::place_smite(&mut self.game,&mut self.rng,noise,bot::Goal::VictoryScaled(f64::from(pressure)/100.0))
            }
            Kind::LegacySmite=>{
                self.next_action=now+defense::LEGACY_SMITE_INTERVAL_MS;
                defense::place_for_tier_legacy(&mut self.game,6,&mut self.rng)
            }
            Kind::Master|Kind::Survivor=>{
                self.next_action=now+self.key_ms;
                if self.planned!=self.game.placed||self.keys.is_empty()||matches!(self.kind,Kind::Survivor)&&self.planned_y!=self.game.active.y{
                    self.planned_y=self.game.active.y;self.planned=self.game.placed;
                    self.keys=if matches!(self.kind,Kind::Survivor){defense::survivor_keys(&self.game)}
                        else{defense::plan_keys(&self.game,true)};
                }
                match self.keys.pop_front().unwrap_or(b'x'){
                    b'a'=>{self.game.shift(-1,0);0},b'd'=>{self.game.shift(1,0);0},
                    b'w'=>{self.game.rotate();0},b'z'=>{self.game.rotate_ccw();0},
                    _=>self.game.drop_piece(),
                }
            }
        };
        self.collect(rows,&mut attack);attack
    }
    fn receive(&mut self,attack:Attack){
        if !self.game.dead&&!attack.is_empty(){self.game.add_garbage(attack);self.invalidate();}
    }
    fn action_ms(&self)->u64{match self.kind{Kind::Tier(t)=>defense::INTERVALS[t as usize-1],Kind::LegacySmite=>defense::LEGACY_SMITE_INTERVAL_MS,Kind::SweepSmite{interval,..}=>interval,_=>self.key_ms}}
    fn fields(&self)->String{
        format!("{},{},{},{},{},{},{},{}",self.game.placed,self.game.rows,self.game.score(),
            self.quads,self.garbage_rows,self.patterns,self.cascade_rows,self.game.dead)
    }
}
fn limit(name:&str,default:u64,min:u64,max:u64)->io::Result<u64>{
    match std::env::var(name){
        Ok(raw)=>raw.parse().ok().filter(|n|(min..=max).contains(n))
            .ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,format!("{name} must be {min}..={max}"))),
        Err(std::env::VarError::NotPresent)=>Ok(default),
        Err(e)=>Err(io::Error::new(io::ErrorKind::InvalidInput,e)),
    }
}
pub(super) fn run(path:&Path)->io::Result<()>{
    let trials=limit("BOT_LAB_TRIALS",3,1,100)?;
    let seconds=limit("BOT_LAB_SECONDS",300,1,3600)?;
    let key_ms=limit("BOT_LAB_KEY_MS",45,20,250)?;
    let first_seed=limit("BOT_LAB_SEED",17,1,u64::MAX)?;
    let seer_noise=limit("BOT_LAB_SEER_NOISE_PCT",u64::from(bot::SEER_NOISE_PCT),0,100)? as u8;
    let smite_noise=limit("BOT_LAB_SMITE_NOISE_PCT",u64::from(bot::SMITE_NOISE_PCT),0,100)? as u8;
    let cap=seconds*1000;
    let file=OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut report=BufWriter::new(file);
    writeln!(report,"mode,seed,a,b,outcome,virtual_ms,key_ms,limit_ms,wall_ms,a_pieces,a_rows,a_score,a_quads,a_ordinary_sent,a_specials_sent,a_cascade_rows_sent,a_topout,b_pieces,b_rows,b_score,b_quads,b_ordinary_sent,b_specials_sent,b_cascade_rows_sent,b_topout,a_action_ms,b_action_ms,a_noise_pct,b_noise_pct")?;
    report.flush()?;
    let total=trials*(KINDS.len()*(KINDS.len()+1)/2+KINDS.len()) as u64;
    let mut completed=0;
    for trial in 0..trials{
        let seed=first_seed.wrapping_add(trial.wrapping_mul(7919)).max(1);
        for (i,&kind) in KINDS.iter().enumerate(){
            let start=Instant::now();
            let mut a=Arena::new(kind,seed,false,key_ms,seer_noise,smite_noise);
            let mut now=0;
            while !a.game.dead && a.next()<cap {now=a.next();let _=a.step(now);}
            if !a.game.dead{now=cap;}
            let outcome=if a.game.dead{"topout"}else{"time-limit"};
            writeln!(report,"solo,{},{},,{},{},{},{},{},{},{},{},,{},",seed,kind.name(),outcome,now,key_ms,cap,start.elapsed().as_millis(),a.fields(),["";8].join(","),a.action_ms(),a.noise)?;
            report.flush()?;
            completed+=1;eprintln!("[{completed}/{total}] solo {} seed {seed}: {outcome} at {now}ms",kind.name());
            for &other in &KINDS[i..]{
                let start=Instant::now();
                // Identical seeds, synchronous exchange, no first-seat advantage.
                let mut a=Arena::new(kind,seed,true,key_ms,seer_noise,smite_noise);
                let mut b=Arena::new(other,seed,true,key_ms,seer_noise,smite_noise);
                let mut now=0;
                while !a.game.dead&&!b.game.dead&&a.next().min(b.next())<cap{
                    now=a.next().min(b.next());
                    let aa=if a.next()==now{a.step(now)}else{Attack::default()};
                    let bb=if b.next()==now{b.step(now)}else{Attack::default()};
                    // Apply both attacks computed at this time, even if the
                    // sender topped out while locking its last piece.
                    a.receive(bb);b.receive(aa);
                }
                let outcome=match(a.game.dead,b.game.dead){
                    (true,true)=>"double-topout",(true,false)=>"b-wins",(false,true)=>"a-wins",
                    (false,false)=>{now=cap;"time-limit"}
                };
                writeln!(report,"duel,{},{},{},{},{},{},{},{},{},{},{},{},{},{}",seed,kind.name(),other.name(),outcome,now,key_ms,cap,start.elapsed().as_millis(),a.fields(),b.fields(),a.action_ms(),b.action_ms(),a.noise,b.noise)?;
                report.flush()?;
                completed+=1;eprintln!("[{completed}/{total}] {} vs {} seed {seed}: {outcome} at {now}ms",kind.name(),other.name());
            }
        }
    }
    eprintln!("Report: {}",path.display());
    Ok(())
}

// Focused operator-only calibration. Simulates active play with the same
// local Smite placement policy but no rendering, SSH, or wall-clock sleeps.
#[cfg(unix)]
fn cpu_ns()->io::Result<u128>{
    let mut ts=libc::timespec{tv_sec:0,tv_nsec:0};
    if unsafe{libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID,&mut ts)}!=0{
        return Err(io::Error::last_os_error());
    }
    Ok(ts.tv_sec as u128*1_000_000_000+ts.tv_nsec as u128)
}
#[cfg(not(unix))]
fn cpu_ns()->io::Result<u128>{Err(io::Error::new(io::ErrorKind::Unsupported,"requires Unix CPU clock"))}

pub(super) fn smite_sweep(path:&Path)->io::Result<()>{
    let trials=limit("SMITE_SWEEP_TRIALS",3,1,100)?;
    let cap=limit("SMITE_SWEEP_SECONDS",90,1,600)?*1000;
    let first_seed=limit("BOT_LAB_SEED",17,1,u64::MAX)?;
    let file=OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut report=BufWriter::new(file);
    writeln!(report,"interval_ms,noise_pct,pressure_pct,seed,opponent,outcome,virtual_ms,cap_ms,smite_pieces,opponent_pieces,smite_rows,opponent_rows,smite_cpu_us,total_cpu_us,max_step_cpu_us,smite_actions,wall_ms")?;
    let opponents=[Kind::Survivor,Kind::Spectator("seer-pure"),Kind::Spectator("seer"),Kind::Spectator("hunter"),Kind::Master];
    for interval in [60,90,120,180]{
        for noise in [0,1,5]{
            for pressure in [100,150]{
                for trial in 0..trials{
                    let seed=first_seed.wrapping_add(trial.wrapping_mul(7919)).max(1);
                    for opponent in opponents{
                        let mut a=Arena::new(Kind::SweepSmite{interval,noise,pressure},seed,true,45,5,noise);
                        let mut b=Arena::new(opponent,seed,true,45,5,noise);
                        let start=Instant::now();let cpu_start=cpu_ns()?;
                        let (mut now,mut cost,mut max_step,mut actions)=(0,0u128,0u128,0u64);
                        while !a.game.dead&&!b.game.dead&&a.next().min(b.next())<cap{
                            now=a.next().min(b.next());
                            let aa=if a.next()==now{
                                let before=cpu_ns()?;
                                let attack=a.step(now);
                                let used=cpu_ns()?.saturating_sub(before);
                                cost+=used;max_step=max_step.max(used);actions+=1;
                                attack
                            }else{Attack::default()};
                            let bb=if b.next()==now{b.step(now)}else{Attack::default()};
                            a.receive(bb);b.receive(aa);
                        }
                        let outcome=match(a.game.dead,b.game.dead){
                            (true,true)=>"double-topout",(true,false)=>"loss",(false,true)=>"win",
                            (false,false)=>{now=cap;"time-limit"}
                        };
                        let total=cpu_ns()?.saturating_sub(cpu_start);
                        writeln!(report,"{interval},{noise},{pressure},{seed},{},{outcome},{now},{cap},{},{},{},{},{},{},{},{actions},{}",
                            opponent.name(),a.game.placed,b.game.placed,a.game.rows,b.game.rows,cost/1000,total/1000,max_step/1000,start.elapsed().as_millis())?;
                        report.flush()?;
                    }
                }
                eprintln!("Smite: {interval}ms {noise}% noise {pressure}% pressure complete");
            }
        }
    }
    eprintln!("Report: {}",path.display());Ok(())
}

#[cfg(test)]
mod calibrated_tests {
    use super::*;
    #[test]
    fn calibrated_live_policy_matches_sweep_and_legacy_cadence_stays_fixed() {
        let interval=defense::SMITE_INTERVAL_MS;
        let noise=bot::SMITE_NOISE_PCT;
        let mut live=Arena::new(Kind::Tier(6),19001,true,45,5,noise);
        let mut sweep=Arena::new(Kind::SweepSmite{interval:60,noise:0,pressure:100},19001,true,45,5,0);
        let legacy=Arena::new(Kind::LegacySmite,19001,true,45,5,noise);
        assert_eq!((interval,noise),(60,0));
        assert_eq!(legacy.action_ms(),180);
        assert_eq!(live.next_gravity,u64::MAX);
        // Exercise the same whole-piece planner across ordinary gravity
        // deadlines and compare both settled state and actual attacks.
        for i in 1..=12 {
            let now=i*interval;
            assert_eq!(live.next(),now);
            assert_eq!(sweep.next(),now);
            assert_eq!(live.step(now),sweep.step(now));
            assert_eq!(live.game.snapshot(),sweep.game.snapshot());
            assert_eq!(live.game.placed,sweep.game.placed);
            assert_eq!(live.game.dead,sweep.game.dead);
            assert!(!live.game.dead);
        }
    }
}
