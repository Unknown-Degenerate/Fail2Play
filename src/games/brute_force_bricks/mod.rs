//! Brute Force Bricks: single-player original terminal arcade adapter.
mod model;

use model::{Game,Phase,WIDTH,HEIGHT,PADDLE_Y,FRAME_MS};
use crate::{games::GameId,score::{Outcome,Recorder},terminal};
use std::{io::{self,Write},sync::mpsc::{Receiver,RecvTimeoutError},time::{Duration,Instant}};

const SESSION_LIMIT:Duration=Duration::from_secs(30*60);
const INPUT_BUDGET:usize=64;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Key { Move(i8), Launch, Pause, Stop, Glide, Charge, Laser, Quit, Ignore }

#[derive(Default)]
struct Keys { escape:u8, parameters:u8 }
impl Keys {
    fn feed(&mut self,byte:u8)->Key {
        // Quit always wins, including an incomplete terminal escape sequence.
        if matches!(byte,b'q'|b'Q'|3) {self.escape=0;return Key::Quit;}
        if byte==27 {self.escape=1;self.parameters=0;return Key::Ignore;}
        if self.escape==1 {
            self.escape=if byte==b'[' {2}else if byte==b'O' {3}else{0};
            if self.escape!=0 {return Key::Ignore;}
        } else if self.escape>=2 {
            // Consume bounded CSI modifiers rather than mistaking their digits
            // for numpad directions. Plain CSI and SS3 arrows work as well.
            if self.escape==2 && (b'0'..=b'?').contains(&byte) {
                self.parameters+=1;if self.parameters>=8 {self.escape=0;}
                return Key::Ignore;
            }
            let ss3=self.escape==3;self.escape=0;
            return match byte {
                b'D'=>Key::Move(-1),b'C'=>Key::Move(1),b'A'=>Key::Launch,b'B'=>Key::Stop,
                b't' if ss3=>Key::Move(-1),b'v' if ss3=>Key::Move(1),
                _=>Key::Ignore,
            };
        }
        match byte.to_ascii_lowercase() {
            b'a'|b'h'|b'4'=>Key::Move(-1),
            b'd'|b'l'|b'6'=>Key::Move(1),
            b' '=>Key::Launch,b'p'=>Key::Pause,b's'=>Key::Stop,b'g'=>Key::Glide,b'c'=>Key::Charge,b'f'=>Key::Laser,_=>Key::Ignore,
        }
    }
}

#[derive(Default,Debug,PartialEq,Eq)]
struct Actions {direction:i8,launch:bool,pause:bool,stop:bool,glide:bool,charge:bool,laser:bool}
fn collect(input:&Receiver<u8>,keys:&mut Keys,deadline:Instant)->Result<Actions,Outcome> {
    let mut action=Actions::default();
    for _ in 0..INPUT_BUDGET {
        let now=Instant::now();if now>=deadline {return Ok(action);}
        match input.recv_timeout(deadline.saturating_duration_since(now)) {
            Ok(byte)=>match keys.feed(byte) {
                Key::Move(d)=>{action.direction=d;action.stop=false;},
                Key::Launch=>action.launch=true,
                Key::Pause=>action.pause=!action.pause,
                Key::Stop=>{action.stop=true;action.direction=0;},
                Key::Glide=>action.glide=!action.glide,
                Key::Charge=>action.charge=true,
                Key::Laser=>action.laser=true,
                Key::Quit=>return Err(Outcome::Quit),
                Key::Ignore=>{},
            },
            Err(RecvTimeoutError::Timeout)=>return Ok(action),
            Err(RecvTimeoutError::Disconnected)=>return Err(Outcome::Disconnect),
        }
    }
    // No input flood can cause more than one movement per simulation frame.
    std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
    Ok(action)
}

fn draw(out:&mut impl Write,g:&Game,interactive:bool)->io::Result<()> {
    if interactive {write!(out,"\x1b[2J\x1b[H")?;}
    writeln!(out,"BRUTE FORCE BRICKS")?;
    if let Some((hp,open))=g.boss_status(){writeln!(out,"STAGE {} {} | HP {} {} | LIVES {} | SCORE {}",g.level,g.title(),hp,if open{"OPEN"}else{"SHIELD"},g.lives,g.score)?;}
    else{writeln!(out,"STAGE {} {} | LIVES {} | SCORE {} | BRICKS {}",g.level,g.title(),g.lives,g.score,g.remaining)?;}
    let status=match g.phase {
        Phase::Serve=>"READY: SPACE TO SERVE",
        Phase::Playing if g.paused=>"PAUSED: P TO RESUME",
        Phase::Playing=>"BALL ACTIVE",
        Phase::Lost=>"NO LIVES LEFT",
    };
    writeln!(out,"{status} | PADDLE COL {}",g.paddle_col()+1)?;
    let color=interactive && std::env::var("TERM").is_ok_and(|t|t!="dumb");
    writeln!(out,"COMBO {} | BALLS {} | W {}s S {}s | GLIDE {} | C {}{} F {}",g.combo*2,g.ball_count(),g.wide.div_ceil(30),g.slow.div_ceil(30),if g.glide {"ON"}else{"OFF"},g.charges,if g.charging>0{"*"}else{""},g.lasers)?;
    for y in 0..HEIGHT {
        write!(out,"|")?;
        let mut prior=0;
        for x in 0..WIDTH {
            let cell=if g.ball_at(x,y) {'o'}
                else if y==PADDLE_Y && g.covered(x) {'='}
                else if let Some(c)=g.drop_glyph(x,y) {c}
                else if let Some(c)=g.boss_glyph(x,y){c}
                else {g.brick_glyph(x,y)};
            if color {
                let hue=match cell {'#'=>45,'2'=>215,'3'=>203,'X'=>245,'='=>81,'o'=>231,'B'=>245,'b'=>196,'!'=>208,'|'=>226,' '=>0,_=>118};
                if hue!=prior {write!(out,"\x1b[0m")?;if hue!=0 {write!(out,"\x1b[38;5;{hue}m")?;}prior=hue;}
                write!(out,"{}",match cell {'#'|'2'|'3'|'X'=>'█','='=>'━','o'=>'●',c=>c})?;
            }else{write!(out,"{cell}")?;}
        }
        if color&&prior!=0 {write!(out,"\x1b[0m")?;}
        writeln!(out,"|")?;
    }
    writeln!(out,"+{}+","-".repeat(WIDTH as usize))?;
    write!(out,"A/D MOVE SPACE SERVE G GLIDE S STOP C CHARGE F LASER P PAUSE Q QUIT")?;
    if !interactive {writeln!(out)?;}
    out.flush()
}

fn run(out:&mut impl Write,input:Receiver<u8>,rec:Option<&Recorder>,interactive:bool)->io::Result<()> {
    run_controlled(out,input,rec,interactive,None)
}
fn run_controlled(out:&mut impl Write,input:Receiver<u8>,rec:Option<&Recorder>,interactive:bool,
    mut pilot:Option<&mut crate::benchmark::Pilot>)->io::Result<()> {
    let start=Instant::now();let seed=pilot.as_ref().map_or_else(||std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().subsec_nanos(),|p|p.rng as u32);
    let mut game=Game::new(seed);
    let result:io::Result<Outcome>=(|| {
        draw(out,&game,interactive)?;
        let mut keys=Keys::default();
        let mut last_input=start;let mut last_render=start;let mut dirty=false;
        while start.elapsed()<SESSION_LIMIT {
            let step=Duration::from_millis(FRAME_MS);
            let until=(Instant::now()+step).min(start+SESSION_LIMIT);
            let action=if let Some(p)=pilot.as_deref_mut(){
                p.wait_until(until);if p.expired(){return Ok(Outcome::Quit);}
                p.count();let offset=(p.random()%7) as f32-3.;
                let delta=game.bot_target(offset)-game.paddle;
                let direction=if delta.abs()>1.5{delta.signum() as i8}else{0};
                let open=game.boss_status().is_none_or(|(_,open)|open);
                Actions{direction,launch:game.phase==Phase::Serve,stop:direction==0,
                    charge:open&&game.charges>0,laser:open&&game.lasers>0,..Actions::default()}
            }else{match collect(&input,&mut keys,until){Ok(a)=>a,Err(o)=>return Ok(o)}};

            if start.elapsed()>=SESSION_LIMIT {return Ok(Outcome::Disconnect);}
            if action!=Actions::default(){last_input=Instant::now();}
            if last_input.elapsed()>=Duration::from_secs(300){return Ok(Outcome::Disconnect);}
            let previous=game;
            if action.pause {game.toggle_pause();}
            if action.glide {game.toggle_glide();}
            if action.stop {game.stop();}
            if action.direction!=0 {game.move_paddle(action.direction);}
            if action.launch {game.launch();}
            if action.charge {game.start_charge();}
            if action.laser {game.fire_laser();}
            game.tick();
            dirty|=game!=previous;
            if (dirty && last_render.elapsed()>=Duration::from_millis(66)) || game.phase!=previous.phase || action.pause || action.glide {draw(out,&game,interactive)?;last_render=Instant::now();dirty=false;}
            match game.phase {
                Phase::Lost=>return Ok(Outcome::Dead),
                _=>{},
            }
        }
        Ok(Outcome::Disconnect)
    })();
    if let Some(rec)=rec {
        let outcome=match &result {Ok(o)=>*o,Err(_)=>Outcome::OutputError};
        let _=rec.save(game.score,game.level,start.elapsed().as_secs(),outcome);
    }
    result?;
    writeln!(out,"\nACCESS DENIED — SESSION CLOSED | Score {}",game.score)?;
    out.flush()
}

pub fn benchmark(pilot:&mut crate::benchmark::Pilot,out:&mut crate::benchmark::Output)->io::Result<()> {
    let (_tx,rx)=std::sync::mpsc::channel();run_controlled(out,rx,None,true,Some(pilot))
}
pub fn launch()->io::Result<()> {
    let recorder=Recorder::from_session(GameId::BruteForceBricks);
    terminal::run_with_io(|out,input,interactive|run(out,input,recorder.as_ref(),interactive))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_accept_directions_space_pause_and_quit_without_return() {
        let mut k=Keys::default();
        for byte in [b'a',b'H',b'4'] {assert_eq!(k.feed(byte),Key::Move(-1));}
        for byte in [b'd',b'L',b'6'] {assert_eq!(k.feed(byte),Key::Move(1));}
        for seq in [b"\x1b[D".as_slice(),b"\x1bOD",b"\x1bOt",b"\x1b[1;5D"] {
            for &byte in &seq[..seq.len()-1] {assert_eq!(k.feed(byte),Key::Ignore);}
            assert_eq!(k.feed(seq[seq.len()-1]),Key::Move(-1));
        }
        for seq in [b"\x1b[C".as_slice(),b"\x1bOC",b"\x1bOv"] {
            for &byte in &seq[..seq.len()-1] {assert_eq!(k.feed(byte),Key::Ignore);}
            assert_eq!(k.feed(seq[seq.len()-1]),Key::Move(1));
        }
        assert_eq!(k.feed(b' '),Key::Launch);assert_eq!(k.feed(b'p'),Key::Pause);
        assert_eq!(k.feed(b'\r'),Key::Ignore);assert_eq!(k.feed(3),Key::Quit);
    }
    #[test]
    fn draw_fits_terminal_and_frame_budget() {
        let mut buf=Vec::new();draw(&mut buf,&Game::default(),false).unwrap();
        assert!(buf.len()<8192);
        let rendered=String::from_utf8(buf).unwrap();
        assert!(rendered.contains("PADDLE COL 31"));
        assert!(rendered.contains("READY: SPACE TO SERVE"));
        assert!(rendered.lines().count()<=24);
        assert!(rendered.lines().all(|line|line.len()<80));
    }
    #[test]
    fn input_budget_keeps_moves_bounded_and_quit_immediate() {
        let (tx,rx)=std::sync::mpsc::channel();let mut keys=Keys::default();
        for _ in 0..100 {tx.send(b'd').unwrap();}
        let a=collect(&rx,&mut keys,Instant::now()+Duration::from_millis(20)).ok().unwrap();
        assert_eq!(a,Actions{direction:1,..Actions::default()});
        let remaining=rx.try_iter().count();assert!(remaining>=100-INPUT_BUDGET);
        tx.send(b'q').unwrap();
        assert!(matches!(collect(&rx,&mut keys,Instant::now()+Duration::from_secs(1)),Err(Outcome::Quit)));
    }
}
