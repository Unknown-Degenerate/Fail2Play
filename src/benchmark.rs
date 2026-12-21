//! Operator-only, headless load tests of the actual game adapters.
//! No SSH listener, production score writes or live room state.
use crate::games::{self, GameId};
use std::{collections::VecDeque,fs::{self,OpenOptions},io::{self,Write},
    path::{Path,PathBuf},sync::{Arc,Condvar,Mutex},thread,time::{Duration,Instant,SystemTime,UNIX_EPOCH}};

const GAMES:[GameId;6]=[GameId::BlockTarpit,GameId::TheCounter,GameId::PacketPaddle,GameId::BruteForceBricks,GameId::PacketCrossing,GameId::PortInvaders];
const MAX_BOTS:usize=256;
const MAX_SECONDS:u64=3600;
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidInput,s)}
pub struct Pilot {
    pub deadline:Instant, pub rng:u64, pub keys:VecDeque<u8>, pub piece:u64,
    pub multiplayer:bool, pub actions:u64, next:Instant,
}
impl Pilot {
    fn new(deadline:Instant,seed:u64,multiplayer:bool)->Self{
        Self{deadline,rng:seed.max(1),keys:VecDeque::new(),piece:u64::MAX,
            multiplayer,actions:0,next:Instant::now()}
    }
    pub fn expired(&self)->bool{Instant::now()>=self.deadline}
    pub fn random(&mut self)->u64{self.rng^=self.rng<<13;self.rng^=self.rng>>7;self.rng^=self.rng<<17;self.rng}
    pub fn wait_until(&self,until:Instant){thread::sleep(until.min(self.deadline).saturating_duration_since(Instant::now()));}
    pub fn wait_action(&mut self,wake:Instant,interval:Duration)->bool{
        self.wait_until(wake.min(self.next));
        if self.expired()||Instant::now()<self.next{return false;}
        self.next=Instant::now()+interval; self.actions+=1;true
    }
    pub fn count(&mut self){self.actions+=1;}
}
#[derive(Default)]
pub struct Output{pub bytes:u64,pub frames:u64}
impl Write for Output{
    fn write(&mut self,b:&[u8])->io::Result<usize>{self.bytes=self.bytes.saturating_add(b.len() as u64);Ok(b.len())}
    fn flush(&mut self)->io::Result<()>{self.frames+=1;Ok(())}
}
#[derive(Default)]
struct ResultStats{sessions:u64,actions:u64,bytes:u64,frames:u64,errors:u64}
impl ResultStats{
    fn worker(game:GameId,path:&Path,seed:u64,multiplayer:bool,deadline:Instant)->Self{
        let mut r=Self::default();
        while Instant::now()<deadline{
            let mut p=Pilot::new(deadline,seed.wrapping_add(r.sessions*7919),multiplayer);
            let mut out=Output::default();
            let result=games::benchmark_session(game,path,&mut p,&mut out);
            r.sessions+=1;r.actions+=p.actions;r.bytes+=out.bytes;r.frames+=out.frames;
            if result.is_err(){r.errors+=1;}
            // Never busy-loop if a room refuses a session or a DB is busy.
            if !p.expired(){p.wait_until(Instant::now()+Duration::from_millis(150));}
        }
        r
    }
    fn add(&mut self,r:Self){self.sessions+=r.sessions;self.actions+=r.actions;self.bytes+=r.bytes;self.frames+=r.frames;self.errors+=r.errors;}
}

struct Temp(PathBuf);
impl Temp {
    fn create()->io::Result<Self>{
        let path=std::env::temp_dir().join(format!("fail2play-bench-{}-{}",std::process::id(),stamp()?));
        let builder=fs::DirBuilder::new();
        #[cfg(unix)]
        let builder={use std::os::unix::fs::DirBuilderExt; let mut builder=builder;builder.mode(0o700);builder};
        builder.create(&path)?;Ok(Self(path))
    }
}
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn stamp()->io::Result<u128>{Ok(SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?.as_nanos())}
#[cfg(unix)]
fn cpu_seconds()->io::Result<f64>{
    let mut ts=libc::timespec{tv_sec:0,tv_nsec:0};
    // SAFETY: valid writable timespec; process-wide clock counts all threads.
    if unsafe{libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID,&mut ts)}!=0{return Err(io::Error::last_os_error());}
    Ok(ts.tv_sec as f64+ts.tv_nsec as f64/1e9)
}
#[cfg(not(unix))]
fn cpu_seconds()->io::Result<f64>{Err(io::Error::new(io::ErrorKind::Unsupported,"CPU benchmark requires Unix process clock"))}
#[cfg(unix)]
fn host_cores()->usize{unsafe{libc::sysconf(libc::_SC_NPROCESSORS_ONLN)}.max(1) as usize}
#[cfg(not(unix))]
fn host_cores()->usize{thread::available_parallelism().map_or(1,|n|n.get())}
fn quota()->Option<f64>{
    let s=fs::read_to_string("/sys/fs/cgroup/cpu.max").ok()?;
    let mut p=s.split_whitespace();let q=p.next()?.parse::<f64>().ok()?;let period=p.next()?.parse::<f64>().ok()?;
    (q>0.&&period>0.).then_some(q/period)
}
fn room_group(game:GameId,index:usize,total:usize)->(usize,bool){
    match game{
        GameId::TheCounter=>(index/8,true),
        GameId::BlockTarpit=>(index/32,true),
        GameId::PacketPaddle=>(index/32,!(total%2==1&&index==total-1)),
        _=>(index,false),
    }
}
fn run_game(game:GameId,bots:usize,seconds:u64,dir:&Path)->io::Result<()> {
    let tmp=Temp::create()?;
    let gate=Arc::new((Mutex::new(None::<Instant>),Condvar::new()));
    let mut threads=Vec::new();
    let mut spawn_failed=0;
    for i in 0..bots {
        let gate=gate.clone();let (group,multi)=room_group(game,i,bots);
        let path=tmp.0.join(format!("arena-{group}.sqlite3"));
        match thread::Builder::new().name(format!("bot-{i}")).stack_size(1024*1024).spawn(move||{
            let (lock,cv)=&*gate;
            let mut d=lock.lock().unwrap();while d.is_none(){d=cv.wait(d).unwrap();}
            let deadline=d.unwrap();drop(d);
            ResultStats::worker(game,&path,(i as u64+1)*31,multi,deadline)
        }){
            Ok(t)=>threads.push(t),
            Err(e)=>{eprintln!("Could not start bot {}: {e}",i+1);spawn_failed=bots-i;break;}
        }
    }
    let started=threads.len();
    let cores=host_cores();let limit=quota();
    let start=Instant::now();let cpu0=cpu_seconds();
    // Release every successfully spawned worker even if the CPU clock fails.
    {let (lock,cv)=&*gate;*lock.lock().unwrap()=Some(start+Duration::from_secs(if cpu0.is_ok(){seconds}else{0}));cv.notify_all();}
    let mut stats=ResultStats::default();
    let mut active=0;
    for t in threads{
        match t.join(){Ok(r)=>{if r.actions>0{active+=1;}stats.add(r);},Err(_)=>stats.errors+=1}
    }
    let wall=start.elapsed().as_secs_f64().max(0.000001);let cpu=(cpu_seconds()?-cpu0?).max(0.);
    let equivalent_cores=cpu/wall;
    let quota_json=limit.map_or_else(||"null".to_owned(),|q|format!("{q:.6}"));
    let quota_pct=limit.map_or_else(||"null".to_owned(),|q|format!("{:.6}",equivalent_cores*100./q));
    let per_bot=if started==0{0.}else{cpu/started as f64};
    fs::create_dir_all(dir)?;
    let file=dir.join(format!("{}-{}bots-{}.json",game.id(),bots,stamp()?));
    let mut f=OpenOptions::new().create_new(true).write(true).open(&file)?;
    writeln!(f,"{{\"game\":\"{}\",\"requested_bots\":{},\"started_bots\":{},\"active_bots\":{},\"spawn_failed\":{},\"requested_seconds\":{},\"wall_seconds\":{:.6},\"cpu_seconds\":{:.6},\"cpu_percent_one_core\":{:.6},\"host_logical_cores\":{},\"cpu_percent_host\":{:.6},\"cgroup_quota_cores\":{},\"cpu_percent_quota\":{},\"cpu_seconds_per_started_bot\":{:.6},\"sessions\":{},\"actions\":{},\"rendered_frames\":{},\"rendered_bytes\":{},\"worker_errors\":{},\"scope\":\"game_adapters_and_bot_logic_no_ssh_or_score_writes\"}}",
        game.id(),bots,started,active,spawn_failed,seconds,wall,cpu,equivalent_cores*100.,cores,
        equivalent_cores*100./cores as f64,quota_json,quota_pct,per_bot,stats.sessions,stats.actions,stats.frames,stats.bytes,stats.errors)?;
    println!("{} | requested {} / started {} / active {} | {:.3}s CPU over {:.3}s | {:.2}% of one core | {:.3}% host CPU | {} errors\nReport: {}",
        game.id(),bots,started,active,cpu,wall,equivalent_cores*100.,equivalent_cores*100./cores as f64,stats.errors,file.display());
    if started!=bots||active!=bots||stats.errors!=0{return Err(io::Error::other("incomplete load test; see report"));}
    Ok(())
}
pub fn command(args:&[String])->io::Result<()>{
    // ForceCommand never forwards client args. Reject SSH-originated invocation
    // as a second independent guard against accidental live-session load tests.
    if std::env::var_os("SSH_CONNECTION").is_some(){return Err(invalid("benchmark is local operator-only"));}
    let game=args.first().ok_or_else(||invalid("missing game ID or all"))?;
    let list:Vec<GameId>=if game=="all"{GAMES.to_vec()}else{
        let g=GameId::from_id(game).filter(|g|GAMES.contains(g)).ok_or_else(||invalid("benchmark supports block-tarpit, the-counter, packet-paddle, brute-force-bricks, packet-crossing, port-invaders or all"))?;vec![g]
    };
    let mut bots=None;let mut seconds=60;let mut dir=PathBuf::from("benchmarks");
    if (args.len()-1)%2!=0{return Err(invalid("expected flag/value pairs"));}
    for pair in args[1..].chunks_exact(2){match pair[0].as_str(){
        "--bots"=>bots=Some(pair[1].parse::<usize>().map_err(io::Error::other)?),
        "--seconds"=>seconds=pair[1].parse::<u64>().map_err(io::Error::other)?,
        "--report-dir"=>dir=PathBuf::from(&pair[1]),
        _=>return Err(invalid("unknown benchmark option")),
    }}
    let bots=bots.filter(|n|(1..=MAX_BOTS).contains(n)).ok_or_else(||invalid("--bots must be between 1 and 256"))?;
    if !(1..=MAX_SECONDS).contains(&seconds){return Err(invalid("--seconds must be between 1 and 3600"));}
    let mut failed=false;
    for g in list{if let Err(e)=run_game(g,bots,seconds,&dir){eprintln!("{}: {e}",g.id());failed=true;}}
    if failed{Err(io::Error::other("one or more benchmarks were incomplete"))}else{Ok(())}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn game_groups_respect_live_caps(){
        assert_eq!(room_group(GameId::TheCounter,8,20),(1,true));
        assert_eq!(room_group(GameId::BlockTarpit,32,64),(1,true));
        assert_eq!(room_group(GameId::PacketPaddle,4,5),(0,false));
        assert_eq!(room_group(GameId::PacketPaddle,3,5),(0,true));
    }
}
