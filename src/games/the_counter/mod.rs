//! The Counter: a persistent cooperative campaign of original crate puzzles.
mod model;
mod store;

use self::model::{Room, Direction, LEVEL_COUNT, MAX_PLAYERS};
use self::store::{Store, Action, Event, Join, View};
use crate::{games::GameId, score::{Outcome, Recorder}};
use std::{io::{self, Write}, path::PathBuf, sync::mpsc::{Receiver, RecvTimeoutError},
    thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

const POLL: Duration = Duration::from_millis(500);
const ACTION_INTERVAL: Duration = Duration::from_millis(75);
const SAVE_INTERVAL: Duration = Duration::from_secs(30);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().min(i64::MAX as u64) as i64
}
fn storage_error(_: rusqlite::Error) -> io::Error {
    io::Error::other("shared room storage unavailable")
}
fn key_action(key: u8) -> Option<Action> {
    Some(match key {
        b'w'|b'W'|b'k'|b'K' => Action::Move(Direction::Up),
        b's'|b'S'|b'j'|b'J' => Action::Move(Direction::Down),
        b'a'|b'A'|b'h'|b'H' => Action::Move(Direction::Left),
        b'd'|b'D'|b'l'|b'L' => Action::Move(Direction::Right),
        b'r'|b'R' => Action::Reset,
        _=>return None,
    })
}
fn glyph(id: i64, own: i64, index: usize) -> char {
    if id == own { '@' } else { (b'A'+index as u8) as char }
}
fn draw(out: &mut impl Write, room: &Room, id: i64, moves: u64, score: usize,
        message: &str, time: i64, interactive: bool) -> io::Result<()> {
    if interactive { write!(out,"\x1b[2J\x1b[H")?; }
    let level=room.template();
    writeln!(out,"THE COUNTER | SHARED ROOM | LEVEL {}/{} | SIZE {}x{}",room.step+1,LEVEL_COUNT,level.width,level.height)?;
    writeln!(out,"PLAYER P{} | PLAYERS {}/{} | REVISION {}",id,room.players.len(),MAX_PLAYERS,room.revision)?;
    writeln!(out,"CRATES ON TARGETS {}/{} | MOVES {} | SCORE {}",room.covered(),level.crate_count,moves,score)?;
    for y in 0..level.height {
        for x in 0..level.width {
            let pos=y*level.width+x;
            let cell=if let Some((index,p))=room.players.iter().enumerate().find(|(_,p)|p.pos==pos) {
                glyph(p.id,id,index)
            } else if room.crates.contains(&pos) {
                if level.target(pos) {'*'} else {'$'}
            } else if !level.floor(pos) {'#'} else if level.target(pos) {'o'} else {' '};
            write!(out,"{}",cell)?;
        }
        writeln!(out)?;
    }
    write!(out,"Players:")?;
    for (i,p) in room.players.iter().enumerate() {
        write!(out," {}=P{}",glyph(p.id,id,i),p.id)?;
    }
    writeln!(out)?;
    writeln!(out,"@ YOU  $ CRATE  o TARGET  * CRATE ON TARGET")?;
    if room.solved() {
        writeln!(out,"LEVEL COMPLETE — ALL TARGETS COVERED")?;
        return out.flush();
    }
    if let Some(reset)=room.last_reset {
        writeln!(out,"Last reset: P{} | Reset cooldown: {}s",reset.by,room.reset_wait(time))?;
    }
    writeln!(out,"WASD/HJKL MOVE & PUSH   R RESET   Q QUIT")?;
    writeln!(out,"{}",message)?;
    out.flush()
}
fn message(event: Event) -> &'static str {
    match event {
        Event::Idle=>"Push every crate onto a target.",
        Event::Moved=>"Moved.",
        Event::Pushed=>"Crate moved.",
        Event::Blocked=>"Blocked.",
        Event::Reset=>"Room reset.",
        Event::Cooldown=>"Reset is on cooldown.",
        Event::Completed=>"Campaign complete.",
        Event::Advanced{..}=>"Level complete — next level loaded.",
        Event::LevelChanged=>"Next level loaded.",
    }
}
#[derive(Default)]
struct ProgressScore { previous:usize,best:usize }
impl ProgressScore {
    fn observe(&mut self, old_level:usize, view:&View) {
        match view.event {
            Event::Pushed=>self.best=self.best.max(view.room.covered()),
            Event::Advanced{targets}=>self.best=self.best.max(targets),
            _=>{},
        }
        if view.room.level!=old_level {
            self.previous=self.previous.saturating_add(self.best);
            self.best=0;
        }
    }
    fn total(&self)->usize {self.previous.saturating_add(self.best)}
}
fn save(recorder: Option<&Recorder>, score: usize, level:usize, start: Instant, outcome: Outcome) {
    if let Some(r)=recorder {
        let _=r.save(score as u64,(level+1) as u16,start.elapsed().as_secs(),outcome);
    }
}
fn run(out: &mut impl Write, input: Receiver<u8>, store: &mut Store,
       recorder: Option<&Recorder>, interactive: bool) -> io::Result<()> {
    run_controlled(out,input,store,recorder,interactive,None)
}
fn run_controlled(out:&mut impl Write,input:Receiver<u8>,store:&mut Store,
    recorder:Option<&Recorder>,interactive:bool,mut pilot:Option<&mut crate::benchmark::Pilot>)->io::Result<()> {
    let start=Instant::now();
    let (id,mut room)=match store.join(now()).map_err(storage_error)? {
        Join::Joined(id,room)=>(id,room),
        Join::Full=>{
            writeln!(out,"ROOM FULL — ACCESS DENIED")?;
            return out.flush();
        }
        Join::Finishing=>{
            writeln!(out,"LEVEL COMPLETE — ROOM RESTARTING | SESSION CLOSED")?;
            return out.flush();
        }
    };
    let mut moves=0u64;
    let mut score=ProgressScore::default();
    let mut status=message(Event::Idle);
    let mut next_poll=Instant::now()+POLL;
    let mut next_save=Instant::now()+SAVE_INTERVAL;
    let mut last_cooldown=room.reset_wait(now());
    let result:io::Result<Outcome>=(||{
        draw(out,&room,id,moves,score.total(),status,now(),interactive)?;
        loop {
            if pilot.as_ref().is_some_and(|p|p.expired()){return Ok(Outcome::Quit);}
            if Instant::now()>=next_save {
                save(recorder,score.total(),room.step,start,Outcome::Playing);
                next_save=Instant::now()+SAVE_INTERVAL;
            }
            if Instant::now()>=next_poll {
                let time=now();
                let Some(view)=store.action(id,Action::Poll,time,room.level).map_err(storage_error)? else {
                    writeln!(out,"SESSION EXPIRED")?;
                    return Ok(Outcome::Disconnect);
                };
                let changed=view.room.revision!=room.revision || view.room.reset_wait(time)!=last_cooldown;
                if view.room.level!=room.level {status=message(Event::LevelChanged);}
                score.observe(room.level,&view);
                room=view.room;
                last_cooldown=room.reset_wait(time);
                if changed || room.solved() { draw(out,&room,id,moves,score.total(),status,time,interactive)?; }
                if room.solved() { return Ok(Outcome::Cleared); }
                next_poll=Instant::now()+POLL;
            }
            let wake=next_poll.min(next_save);
            let key=if let Some(p)=pilot.as_deref_mut(){
                if p.wait_action(wake,Duration::from_millis(150)){Ok(bot_key(&room,id,p))}
                else{Err(RecvTimeoutError::Timeout)}
            }else{input.recv_timeout(wake.saturating_duration_since(Instant::now()))};
            match key {
                Ok(b'q'|b'Q'|3)=>return Ok(Outcome::Quit),
                Ok(key)=>{
                    if let Some(action)=key_action(key) {
                        let time=now();
                        let Some(view)=store.action(id,action,time,room.level).map_err(storage_error)? else {
                            writeln!(out,"SESSION EXPIRED")?;
                            return Ok(Outcome::Disconnect);
                        };
                        if matches!(view.event,Event::Moved|Event::Pushed|Event::Advanced{..}) { moves=moves.saturating_add(1); }
                        score.observe(room.level,&view);
                        status=message(view.event);
                        room=view.room;
                        last_cooldown=room.reset_wait(time);
                        draw(out,&room,id,moves,score.total(),status,time,interactive)?;
                        if room.solved() { return Ok(Outcome::Cleared); }
                        next_poll=Instant::now()+POLL;
                    }
                    // Bound both legal input and floods; no line reading.
                    thread::sleep(ACTION_INTERVAL);
                }
                Err(RecvTimeoutError::Timeout)=>{},
                Err(RecvTimeoutError::Disconnected)=>return Ok(Outcome::Disconnect),
            }
        }
    })();
    // Best effort cleanup on every normal exit/error; dead processes expire via lease.
    let _=store.leave(id);
    let outcome=match &result {
        Ok(value)=>*value,
        Err(_)=>Outcome::OutputError,
    };
    save(recorder,score.total(),room.step,start,outcome);
    result?;
    let ending=match outcome {
        Outcome::Cleared=>"CHALLENGE COMPLETE — SESSION CLOSED",
        _=>"ACCESS DENIED — SESSION CLOSED",
    };
    writeln!(out,"{} | Score {} | Elapsed {}s",ending,score.total(),start.elapsed().as_secs())?;
    out.flush()
}

// Choose legal pushes that improve target distance; otherwise explore.
fn bot_key(room:&Room,id:i64,p:&mut crate::benchmark::Pilot)->u8{
    let dirs=[(b'w',Direction::Up),(b's',Direction::Down),(b'a',Direction::Left),(b'd',Direction::Right)];
    let level=room.template();
    let distance=|pos:usize| (0..level.width*level.height).filter(|&q|level.target(q)&&!room.crates.contains(&q))
        .map(|q|(pos%level.width).abs_diff(q%level.width)+(pos/level.width).abs_diff(q/level.width)).min().unwrap_or(0);
    let mut best=None;let mut key=b' ';
    for (k,dir) in dirs{
        let Some(m)=room.movement(id,dir)else{continue;};
        let mut score=(p.random()%9) as i32;
        if let Some((from,to))=m.crate_move{
            score+=if level.target(to){50}else if level.target(from){-60}else{12*(distance(from) as i32-distance(to) as i32)-5};
        }
        if best.is_none_or(|old|score>old){best=Some(score);key=k;}
    }
    key
}
pub fn benchmark(path:&std::path::Path,pilot:&mut crate::benchmark::Pilot,out:&mut crate::benchmark::Output)->io::Result<()> {
    let (_tx,rx)=std::sync::mpsc::channel();
    let mut store=Store::open(path).map_err(storage_error)?;
    run_controlled(out,rx,&mut store,None,true,Some(pilot))
}
pub fn launch() -> io::Result<()> {
    // The SSH wrapper supplies a fixed path inside the persistent /data volume.
    // The local override is only for operators and isolated tests.
    let path=std::env::var_os("TARPIT_COUNTER_DB").map(PathBuf::from)
        .unwrap_or_else(||PathBuf::from("counter.sqlite3"));
    let recorder=Recorder::from_session(GameId::TheCounter);
    crate::terminal::run_with_io(|out,input,interactive|{
        let mut store=Store::open(&path).map_err(storage_error)?;
        run(out,input,&mut store,recorder.as_ref(),interactive)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rendered_room_shows_player_identity_without_source_ip_or_hidden_state() {
        use super::model::{levels, Player};
        let room=Room{revision:4,level:0,step:0,crates:levels()[0].initial_crates.clone(),players:vec![
            Player{id:2,pos:14,seen:0},Player{id:37,pos:15,seen:0}],last_reset:None};
        let mut out=Vec::new();
        draw(&mut out,&room,2,0,0,"Ready",0,false).unwrap();
        let text=String::from_utf8(out).unwrap();
        assert!(text.contains("PLAYER P2 | PLAYERS 2/8 | REVISION 4"));
        assert!(text.contains("@=P2 B=P37"));
        assert!(text.contains("CRATES ON TARGETS 0/3"));
        assert!(!text.contains('\x1b'));
    }
    #[test]
    fn winning_push_scores_previous_targets_not_new_board() {
        let next=Room{revision:3,level:1,step:1,crates:model::levels()[1].initial_crates.clone(),
            players:vec![],last_reset:None};
        let mut score=ProgressScore{previous:0,best:2};
        score.observe(0,&View{room:next.clone(),event:Event::Advanced{targets:3}});
        assert_eq!(score.total(),3);
        assert_eq!(score.best,0);
        let mut peer=ProgressScore{previous:0,best:1};
        peer.observe(0,&View{room:next,event:Event::LevelChanged});
        assert_eq!(peer.total(),1);
    }

    #[test]
    fn command_parser_never_accepts_coordinates_or_requires_enter() {
        assert_eq!(key_action(b'd'),Some(Action::Move(Direction::Right)));
        assert_eq!(key_action(b'r'),Some(Action::Reset));
        assert_eq!(key_action(b'\n'),None);
        assert_eq!(key_action(b'9'),None);
    }
}
