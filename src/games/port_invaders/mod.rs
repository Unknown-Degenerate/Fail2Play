//! Independent Port Invaders terminal adapter. No external engine.
mod model;
use crate::{games::GameId,score::{Outcome,Recorder},terminal};
use model::{Action,Event,Game,Phase,WIDTH,HEIGHT,WAVES,FRAME_MS};
use std::{io::{self,Write},sync::mpsc::{Receiver,RecvTimeoutError},time::{Duration,Instant}};
const SESSION_LIMIT:Duration=Duration::from_secs(30*60);
const INPUT_BUDGET:usize=64;
// A normal SSH PTY sends repeat bytes, not a physical key-up event.
// Keep fire requested between repeats, then expire promptly after silence.
const SPACE_HOLD_GRACE:Duration=Duration::from_millis(250);

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Key { Move(i8), Space, Fire, Pulse, Quit, Ignore }
#[derive(Default)]
struct Keys { escape:u8, parameters:u8, fire_until:Option<Instant> }
impl Keys {
    fn feed(&mut self,b:u8)->Key {
        if matches!(b,b'q'|b'Q'|3){self.escape=0;return Key::Quit;}
        if b==27 {self.escape=1;self.parameters=0;return Key::Ignore;}
        if self.escape==1 {
            self.escape=match b {b'['=>2,b'O'=>3,_=>0};
            if self.escape!=0{return Key::Ignore;}
        }else if self.escape>=2 {
            if self.escape==2&&(b'0'..=b'?').contains(&b){
                self.parameters+=1;if self.parameters>=8{self.escape=0;}
                return Key::Ignore;
            }
            let ss3=self.escape==3;self.escape=0;
            return match b{b'D'=>Key::Move(-1),b'C'=>Key::Move(1),b't' if ss3=>Key::Move(-1),b'v' if ss3=>Key::Move(1),_=>Key::Ignore};
        }
        match b.to_ascii_lowercase() {
            b'a'|b'h'|b'4'=>Key::Move(-1),b'd'|b'l'|b'6'=>Key::Move(1),
            b' '=>Key::Space,b'f'|b'w'|b'8'=>Key::Fire,b'e'=>Key::Pulse,_=>Key::Ignore,
        }
    }
    fn repeat_space(&mut self,now:Instant){
        self.fire_until=Some(now+SPACE_HOLD_GRACE);
    }
    fn held_at(&self,now:Instant)->bool{
        self.fire_until.is_some_and(|until|now<until)
    }
    fn finish(&self,mut action:Action,now:Instant)->Action{
        action.fire|=self.held_at(now);
        action
    }
}
fn collect(input:&Receiver<u8>,keys:&mut Keys,until:Instant)->Result<Action,Outcome>{
    let mut a=Action::default();
    for _ in 0..INPUT_BUDGET {
        let now=Instant::now();if now>=until{return Ok(keys.finish(a,now));}
        match input.recv_timeout(until.saturating_duration_since(now)){
            Ok(b)=>match keys.feed(b){
                Key::Move(d)=>a.direction=d,
                Key::Space=>{keys.repeat_space(Instant::now());a.fire=true;},
                Key::Fire=>a.fire=true,Key::Pulse=>a.pulse=true,
                Key::Quit=>return Err(Outcome::Quit),Key::Ignore=>{},
            },
            Err(RecvTimeoutError::Timeout)=>return Ok(keys.finish(a,Instant::now())),Err(RecvTimeoutError::Disconnected)=>return Err(Outcome::Disconnect),
        }
    }
    std::thread::sleep(until.saturating_duration_since(Instant::now()));Ok(keys.finish(a,Instant::now()))
}

// Original two-character terminal sprites. Every sprite occupies exactly
// one logical collision cell; no imported graphics or wide Unicode glyphs.
fn sprite(glyph:char,alternate:bool)->(&'static str,u8){
    match glyph{
        '^'=>("/\\",46),
        'v'=>(if alternate{"\\/"}else{"<>"},82),
        'H'=>("[]",214),'h'=>("][",208),
        'r'=>(if alternate{"}{"}else{"{}"},201),
        'B'=>("!!",208),'V'=>("vv",147),'~'=>("..",240),'T'=>("><",213),
        'M'=>("MM",196),'m'=>("==",196),'C'=>("CC",201),'c'=>("##",201),
        '['=>("<<",196),']'=>(">>",196),'U'=>("<+",51),
        '*'=>("**",208),'?'=>(" ?",213),
        '|'=>(" |",51),'!'=>(" !",196),
        '#'=>("##",40),'+'=>("++",76),'.'=>("..",142),
        _=>("  ",0),
    }
}
fn draw(out:&mut impl Write,g:&Game,interactive:bool,notice:&str)->io::Result<()>{
    if interactive{write!(out,"\x1b[2J\x1b[H")?;}
    if let Some((name,_))=g.boss_status(){writeln!(out,"PORT INVADERS | {}",name)?;}else{writeln!(out,"PORT INVADERS")?;}
    write!(out,"WAVE {}/{} {} | LIVES {} | SCORE {}",g.wave,WAVES,g.chapter(),g.lives,g.score)?;
    if let Some((_,hp))=g.boss_status(){write!(out," | BOSS HP {}",hp)?;}writeln!(out)?;
    write!(out,"SHIP COL {} | MOVES {} | SHOTS {} | PULSES {} | HOSTILES {}",g.x+1,g.moves,g.fired,g.pulses,g.enemies())?;
    writeln!(out)?;
    writeln!(out,"SHIELDS {} | LASER {}",g.shield_health(),if g.laser_ready(){"READY"}else{"RECHARGING"})?;
    writeln!(out,"+{}+","-".repeat(WIDTH as usize*2))?;
    for y in 0..HEIGHT{
        write!(out,"|")?;
        for x in 0..WIDTH{
            let (pic,color)=sprite(g.glyph(x,y),g.animation_phase());
            if interactive&&color!=0 {write!(out,"\x1b[38;5;{}m{}\x1b[0m",color,pic)?;}
            else {write!(out,"{}",pic)?;}
        }
        writeln!(out,"|")?;
    }
    writeln!(out,"+{}+","-".repeat(WIDTH as usize*2))?;
    writeln!(out,"/\\ YOU [] ARMOR !! BOMB .. CLOAK >< TRACK <+ REPAIR ## SHIELD")?;
    writeln!(out,"A/D MOVE  HOLD SPACE AUTO-FIRE  F FIRE  E PULSE  Q QUIT")?;
    writeln!(out,"{notice}")?;
    out.flush()
}
fn run_controlled(out:&mut impl Write,input:Receiver<u8>,rec:Option<&Recorder>,interactive:bool,
    mut pilot:Option<&mut crate::benchmark::Pilot>)->io::Result<()> {
    let start=Instant::now();
    let seed=pilot.as_ref().map_or_else(||std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default().as_nanos() as u64,|p|p.rng);
    let mut g=Game::new(seed);
    let result:io::Result<Outcome>=(||{
        let mut notice="Clear all hostiles before the formation breaches your line.";
        let mut keys=Keys::default();let mut last_input=start;
        draw(out,&g,interactive,notice)?;
        while start.elapsed()<SESSION_LIMIT {
            let until=(Instant::now()+Duration::from_millis(FRAME_MS)).min(start+SESSION_LIMIT);
            let a=if let Some(p)=pilot.as_deref_mut(){
                p.wait_until(until);if p.expired(){return Ok(Outcome::Quit);}
                p.count();g.bot_action()
            }else{match collect(&input,&mut keys,until){Ok(a)=>a,Err(o)=>return Ok(o)}};
            if start.elapsed()>=SESSION_LIMIT{break;}
            if a!=Action::default(){last_input=Instant::now();}
            if last_input.elapsed()>=Duration::from_secs(300){break;}
            g.step(a);
            match g.event {
                Event::None=>{},Event::Hit=>notice="Ship hit! Brief recovery.",
                Event::Breach=>notice="Formation breached! Surviving hostiles regroup.",
                Event::Wave=>notice="Wave cleared. Next formation incoming.",
                Event::Pulse=>notice="Defensive pulse cleared nearby hostile shots.",
                Event::Repair=>notice="Supply courier intercepted; damaged bunker repaired.",
                Event::Boss=>notice="Capital ship destroyed; field repair awarded.",
            }
            if g.phase==Phase::Won{notice="CHALLENGE COMPLETE";}
            if g.phase==Phase::Lost{notice="NO LIVES LEFT";}
            draw(out,&g,interactive,notice)?;
            match g.phase{Phase::Won=>return Ok(Outcome::Cleared),Phase::Lost=>return Ok(Outcome::Dead),_=>{}}
        }
        Ok(Outcome::Disconnect)
    })();
    if let Some(rec)=rec {
        let o=match &result{Ok(o)=>*o,Err(_)=>Outcome::OutputError};
        let _=rec.save(g.score,g.cleared,start.elapsed().as_secs(),o);
    }
    result?;
    writeln!(out,"\nACCESS DENIED — SESSION CLOSED | Score {}",g.score)?;
    out.flush()
}
pub fn launch()->io::Result<()>{
    let rec=Recorder::from_session(GameId::PortInvaders);
    terminal::run_with_io(|out,input,interactive|run_controlled(out,input,rec.as_ref(),interactive,None))
}
pub fn benchmark(pilot:&mut crate::benchmark::Pilot,out:&mut crate::benchmark::Output)->io::Result<()>{
    let (_tx,rx)=std::sync::mpsc::channel();run_controlled(out,rx,None,true,Some(pilot))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn keys_without_return_and_bounded_flood(){
        let mut k=Keys::default();
        assert_eq!(k.feed(b'a'),Key::Move(-1));assert_eq!(k.feed(b'6'),Key::Move(1));
        for &b in b"\x1b[1;5D".iter().take(5){assert_eq!(k.feed(b),Key::Ignore);}
        assert_eq!(k.feed(b'D'),Key::Move(-1));assert_eq!(k.feed(b' '),Key::Space);
        assert_eq!(k.feed(b'e'),Key::Pulse);assert_eq!(k.feed(b'\r'),Key::Ignore);assert_eq!(k.feed(3),Key::Quit);
        let(tx,rx)=std::sync::mpsc::channel();
        for _ in 0..100{tx.send(b'd').unwrap();}let action=collect(&rx,&mut Keys::default(),Instant::now()+Duration::from_millis(10));
        assert!(matches!(action,Ok(Action{direction:1,fire:false,pulse:false})));
    }
    #[test]fn hold_space_bridges_repeats_but_expires_and_keeps_cooldown(){
        let start=Instant::now();
        let mut keys=Keys::default();
        let mut g=Game::new(5);
        let mut last_fired=0;
        let mut fire_ticks=Vec::new();
        for tick in 0..36 {
            // Simulate only one repeated space every 200 ms, including
            // empty input frames. Stop providing repeats after two seconds.
            let now=start+Duration::from_millis(tick*FRAME_MS);
            if tick<20&&tick%2==0 {keys.repeat_space(now);}
            let a=keys.finish(Action::default(),now);
            if tick>=21 {assert!(!a.fire);}
            g.step(a);
            if g.fired!=last_fired {fire_ticks.push(tick);last_fired=g.fired;}
        }
        assert!(fire_ticks.len()>=3,"{fire_ticks:?}");
        assert!(fire_ticks.windows(2).all(|p|p[1]-p[0]>=6));
        assert!(fire_ticks.iter().all(|&t|t<21));
        assert!(!keys.held_at(start+Duration::from_secs(3)));
    }
    #[test]fn terminal_frame_fits(){
        let mut b=Vec::new();draw(&mut b,&Game::new(1),false,"Ready").unwrap();
        let s=String::from_utf8(b).unwrap();
        assert!(s.lines().count()<=24&&s.lines().all(|l|l.len()<=80)&&s.len()<8192);
        assert!(s.contains("WAVE 1/30")&&s.contains("SHIP COL 20"));
    }
}
