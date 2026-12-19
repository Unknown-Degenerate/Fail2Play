//! Packet Paddle: original real-time terminal arcade; solo AI and local duels.
mod model;
mod store;

use model::{Game, Side, HALF, HEIGHT, WIDTH, TARGET, TICK_MS};
use store::{Client,View};
use crate::{games::GameId,score::{Outcome,Recorder},terminal};
use std::{io::{self,Write},path::{Path,PathBuf},sync::mpsc::{Receiver,RecvTimeoutError},
    time::{Duration,Instant}};

const TICK:Duration=Duration::from_millis(TICK_MS as u64);
const MATCH_LIMIT:Duration=Duration::from_secs(30*60);
const SOLO_GRACE:Duration=Duration::from_secs(30);
const WAIT_POLL:Duration=Duration::from_millis(500);

fn clear(out:&mut impl Write,interactive:bool)->io::Result<()> {
    if interactive {write!(out,"\x1b[2J\x1b[H")?;}
    Ok(())
}
fn draw(out:&mut impl Write,g:Game,side:Side,room:Option<i64>,interactive:bool)->io::Result<()> {
    clear(out,interactive)?;
    writeln!(out,"PACKET PADDLE")?;
    if let Some(room)=room {writeln!(out,"DUEL ROOM {room} | YOU {}",side.name())?;}
    else {writeln!(out,"SOLO | YOU LEFT | AI RIGHT")?;}
    writeln!(out,"LEFT {} : {} RIGHT | FIRST TO {} | SCORE {}",g.points[0],g.points[1],TARGET,g.score(side))?;
    writeln!(out,"PADDLE ROW {} | LEFT ROW {} | RIGHT ROW {}",g.paddles[side.index()]+1,g.paddles[0]+1,g.paddles[1]+1)?;
    if let Some(winner)=g.winner() {
        writeln!(out,"{} | FINAL RALLY {}",if winner==side{"YOU WIN"}else{"YOU LOSE"},g.rally)?;
    } else if g.serve>0 {writeln!(out,"SERVE {} | RALLY {}",g.serve,g.rally)?;}
    else {writeln!(out,"RALLY {} | RETURNS {}",g.rally,g.returns[side.index()])?;}
    writeln!(out,"+{}+","-".repeat(WIDTH as usize))?;
    for y in 0..HEIGHT {
        write!(out,"|")?;
        for x in 0..WIDTH {
            let cell=if (x,y)==(g.x,g.y) {'o'}
                else if x==0 && (y-g.paddles[0]).abs()<=HALF {'#'}
                else if x==WIDTH-1 && (y-g.paddles[1]).abs()<=HALF {'#'}
                else if x==WIDTH/2 {'·'} else {' '};
            write!(out,"{cell}")?;
        }
        writeln!(out,"|")?;
    }
    writeln!(out,"+{}+","-".repeat(WIDTH as usize))?;
    writeln!(out,"W/S  K/J  8/2  ↑/↓  MOVE | Q QUIT")?;
    out.flush()
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Key { Move(i8), Quit, Ignore }
#[derive(Default)]
struct Keys { escape:u8 }
impl Keys {
    fn feed(&mut self,key:u8)->Key {
        if matches!(key,b'q'|b'Q'|3) {self.escape=0;return Key::Quit;}
        if key==27 {self.escape=1;return Key::Ignore;}
        if self.escape==1 && matches!(key,b'['|b'O') {self.escape=2;return Key::Ignore;}
        let escaped=self.escape==2;self.escape=0;
        if escaped {
            return match key {b'A'=>Key::Move(-1),b'B'=>Key::Move(1),_=>Key::Ignore};
        }
        match key.to_ascii_lowercase() {
            b'w'|b'k'|b'8'=>Key::Move(-1),b's'|b'j'|b'2'=>Key::Move(1),_=>Key::Ignore
        }
    }
}

// Wait until a fixed step deadline, accepting at most one direction per step.
// A maximum of 64 input bytes per step prevents a flood from busy-spinning.
fn collect(input:&Receiver<u8>,keys:&mut Keys,deadline:Instant)->Result<i8,Outcome> {
    let mut direction=0;
    for _ in 0..64 {
        let now=Instant::now();if now>=deadline {return Ok(direction);}
        match input.recv_timeout(deadline.saturating_duration_since(now)) {
            Ok(byte)=>match keys.feed(byte) {
                Key::Quit=>return Err(Outcome::Quit),
                Key::Move(d)=>direction=d,
                Key::Ignore=>{},
            },
            Err(RecvTimeoutError::Timeout)=>return Ok(direction),
            Err(RecvTimeoutError::Disconnected)=>return Err(Outcome::Disconnect),
        }
    }
    std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
    Ok(direction)
}
fn win(g:Game,side:Side)->Option<Outcome> {
    g.winner().map(|winner|if winner==side {Outcome::Cleared}else{Outcome::Dead})
}

fn run(out:&mut impl Write,input:Receiver<u8>,path:&Path,rec:Option<&Recorder>,interactive:bool)->io::Result<()> {
    run_controlled(out,input,path,rec,interactive,None)
}
fn run_controlled(out:&mut impl Write,input:Receiver<u8>,path:&Path,rec:Option<&Recorder>,
    interactive:bool,mut pilot:Option<&mut crate::benchmark::Pilot>)->io::Result<()> {
    let opened=Instant::now();
    let mut score=0;
    let result:io::Result<Outcome>=(|| {
        // Normal visitors never wait at a menu. Each plays AI for at least
        // 30 seconds before advertising availability in the local arena.
        // Operator benchmark modes retain their explicit solo/duel selection.
        let eligible=pilot.as_ref().map_or(true,|p|p.multiplayer);
        let grace=if pilot.is_some(){Duration::ZERO}else{SOLO_GRACE};
        let mut next_poll=opened+grace;
        let mut client:Option<Client>=None;
        let mut paired_at:Option<Instant>=None;
        let mut direction=0;
        let mut keys=Keys::default();
        let mut solo=Game::default();
        let mut solo_restart:Option<Instant>=None;
        let mut duel:Option<Game>=None;
        draw(out,solo,Side::Left,None,interactive)?;
        loop {
            let now=Instant::now();
            if pilot.as_ref().is_some_and(|p|p.expired()){return Ok(Outcome::Quit);}
            if now.saturating_duration_since(paired_at.unwrap_or(opened))>=MATCH_LIMIT{
                return Ok(Outcome::Disconnect);
            }
            if eligible && now>=next_poll {
                if client.is_none(){
                    // Capacity/temporary database errors must not interrupt AI play.
                    client=Client::connect(path).ok().flatten();
                }
                if let Some(c)=client.as_mut(){
                    match c.poll(if duel.is_some(){direction}else{0}){
                        Ok(View::Waiting)=>{},
                        Ok(View::Active(g))=>{
                            let first=duel.is_none();
                            if first {paired_at=Some(now);}
                            score=score.max(g.score(c.side));
                            if first||duel!=Some(g){draw(out,g,c.side,Some(c.room),interactive)?;}
                            duel=Some(g);
                            if let Some(o)=win(g,c.side){return Ok(o);}
                        }
                        Ok(View::OpponentLeft(g))=>{
                            score=score.max(g.score(c.side));
                            writeln!(out,"OPPONENT LEFT | DUEL CLOSED")?;
                            return Ok(Outcome::Disconnect);
                        }
                        Ok(View::Expired)|Err(_) if duel.is_some()=>return Err(io::Error::other("paddle arena unavailable")),
                        Ok(View::Expired)|Err(_)=>{client=None;}
                    }
                }
                next_poll=now+if duel.is_some(){TICK}else{WAIT_POLL};
            }
            let (g,side)=if let (Some(g),Some(c))=(duel,client.as_ref()){(g,c.side)}else{(solo,Side::Left)};
            direction=if let Some(p)=pilot.as_deref_mut(){
                p.wait_until(Instant::now()+TICK);if p.expired(){return Ok(Outcome::Quit);}
                p.count();bot_direction(g,side,p)
            }else{match collect(&input,&mut keys,Instant::now()+TICK){Ok(d)=>d,Err(o)=>return Ok(o)}};
            if duel.is_none(){
                // A completed practice round must not disconnect someone
                // before the grace period or while awaiting a human.
                if let Some(restart)=solo_restart{
                    if Instant::now()>=restart{
                        solo=Game::default();solo_restart=None;
                        draw(out,solo,Side::Left,None,interactive)?;
                    }
                }else{
                    let previous=solo;
                    solo.move_paddle(Side::Left,direction);solo.ai();solo.tick();
                    score=score.max(solo.score(Side::Left));
                    if previous!=solo{draw(out,solo,Side::Left,None,interactive)?;}
                    if win(solo,Side::Left).is_some(){
                        solo_restart=Some(Instant::now()+Duration::from_secs(1));
                    }
                }
            }
        }
    })();
    if let Some(rec)=rec {
        let outcome=match &result {Ok(o)=>*o,Err(_)=>Outcome::OutputError};
        let _=rec.save(score,0,opened.elapsed().as_secs(),outcome);
    }
    result?;
    writeln!(out,"ACCESS DENIED — SESSION CLOSED | Score {score}")?;
    out.flush()
}

fn bot_direction(g:Game,side:Side,p:&mut crate::benchmark::Pilot)->i8{
    // Bounded imperfect return policy. Occasional aim offset creates points.
    let target=(g.y+(p.random()%5) as i8-2).clamp(HALF,HEIGHT-1-HALF);
    let delta=target-g.paddles[side.index()];
    if delta.abs()<=1{0}else{delta.signum() as i8}
}
pub fn benchmark(path:&Path,pilot:&mut crate::benchmark::Pilot,out:&mut crate::benchmark::Output)->io::Result<()> {
    let (_tx,rx)=std::sync::mpsc::channel();run_controlled(out,rx,path,None,true,Some(pilot))
}
pub fn launch()->io::Result<()> {
    let path=std::env::var_os("TARPIT_PADDLE_DB").map(PathBuf::from)
        .unwrap_or_else(||PathBuf::from("paddle.sqlite3"));
    let recorder=Recorder::from_session(GameId::PacketPaddle);
    terminal::run_with_io(|out,input,interactive|run(out,input,&path,recorder.as_ref(),interactive))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directional_bytes_and_terminal_arrows() {
        let mut k=Keys::default();
        for key in [b'w',b'K',b'8'] {assert_eq!(k.feed(key),Key::Move(-1));}
        for key in [b's',b'J',b'2'] {assert_eq!(k.feed(key),Key::Move(1));}
        for sequence in [b"\x1b[A",b"\x1bOA"] {
            assert_eq!(k.feed(sequence[0]),Key::Ignore);assert_eq!(k.feed(sequence[1]),Key::Ignore);
            assert_eq!(k.feed(sequence[2]),Key::Move(-1));
        }
        assert_eq!(k.feed(b'\r'),Key::Ignore);assert_eq!(k.feed(b'q'),Key::Quit);
    }
    #[test]
    fn initial_and_final_frames_fit_terminal_writer() {
        let mut out=Vec::new();let mut g=Game::default();
        draw(&mut out,g,Side::Left,None,true).unwrap();
        assert!(out.len()<8192);assert!(String::from_utf8(out).unwrap().contains("PADDLE ROW 8"));
        g.points[1]=TARGET;let mut out=Vec::new();draw(&mut out,g,Side::Right,Some(1),false).unwrap();
        assert!(String::from_utf8(out).unwrap().contains("YOU WIN"));
    }
}
