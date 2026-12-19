//! The Depths: persistent multiplayer roguelike preview.
mod map;
mod model;
mod store;
use self::{map::*,model::*,store::Store};
use crate::{games::GameId,score::{Outcome,Recorder}};
use std::{io::{self,Write},path::PathBuf,sync::mpsc::{Receiver,RecvTimeoutError},thread,
    time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
const POLL:Duration=Duration::from_millis(500);
const PACE:Duration=Duration::from_millis(100);
const SAVE:Duration=Duration::from_secs(30);
fn now()->i64{SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().min(i64::MAX as u64) as i64}
fn storage(_:rusqlite::Error)->io::Error{io::Error::other("shared dungeon storage unavailable")}
fn key_action(key:u8,inventory:bool)->Option<Action>{
    if inventory{
        return match key.to_ascii_lowercase(){
            b'1'|b'e'=>Some(Action::Eat),b'2'|b'f'=>Some(Action::Feed),_=>None
        };
    }
    Some(match key.to_ascii_lowercase(){
        b'w'|b'k'=>Action::Move(Dir::Up),b'a'|b'h'=>Action::Move(Dir::Left),
        b's'|b'j'=>Action::Move(Dir::Down),b'd'|b'l'=>Action::Move(Dir::Right),
        b'.'=>Action::Wait,b'g'=>Action::Pick,b'e'=>Action::Eat,b'f'=>Action::Feed,b'>'=>Action::Exit,
        _=>return None
    })
}
fn zone(p:Pos)->&'static str{
    if safe(p){"entry"}else if p%WIDTH<GATE_X{"western galleries"}else if p%WIDTH>GATE_X{"eastern galleries"}else{"gate"}
}
fn draw(out:&mut impl Write,w:&World,p:Player,message:&str,who:bool,inventory:bool,interactive:bool)->io::Result<()>{
    if interactive{write!(out,"\x1b[2J\x1b[H")?;}
    writeln!(out,"THE DEPTHS | SHARED DUNGEON")?;
    writeln!(out,"PLAYER P{} | PLAYERS {}/{} | REVISION {} | TURNS {}",p.id,w.players.len(),MAX_PLAYERS,w.revision,p.turns)?;
    writeln!(out,"HP {}/{} | HUNGER {}/{} | FOOD {} | KEY {} | BLADE {} | SCORE {}",
        p.hp,HP,p.hunger,HUNGER,p.food,if p.key{"Y"}else{"N"},if p.blade{"Y"}else{"N"},p.score)?;
    if inventory{
        writeln!(out,"INVENTORY")?;
        writeln!(out,"RATIONS {}/{} | 1/E EAT | 2/F FEED PET",p.food,MAX_FOOD)?;
        writeln!(out,"Eat: restores up to {} hunger and {} HP.",RATION_HUNGER,RATION_HEAL)?;
        writeln!(out,"Feed: one ration; pet must be next to you.")?;
        writeln!(out,"PET IN REACH: {}",if distance(p.pos,w.pet)==1{"YES"}else{"NO"})?;
        writeln!(out,"KEY: {}",if p.key{"Carried — used automatically at the locked gate"}else{"None"})?;
        writeln!(out,"BLADE: {}",if p.blade{"Equipped — 2 damage"}else{"None — unarmed damage 1"})?;
        writeln!(out,"I / ESC BACK | Q QUIT")?;
        writeln!(out,"{message}")?;
        return out.flush();
    }
    // Important controls and feedback come before the map, so they remain
    // visible even in a short SSH terminal.
    writeln!(out,"I INVENTORY | E EAT | F FEED | G PICK | Q QUIT")?;
    writeln!(out,"WASD/HJKL MOVE/ATTACK | . WAIT | > EXIT | ? WHO")?;
    writeln!(out,"{message}")?;
    for y in 0..HEIGHT{
        for x in 0..WIDTH{
            let cell=pos(x,y);
            let c=if let Some((i,other))=w.players.iter().enumerate().find(|(_,a)|a.pos==cell){
                if other.id==p.id{'@'}else{(b'A'+i as u8) as char}
            }else if w.pet==cell{'p'}
            else if w.enemies.iter().any(|e|e.pos==cell){'g'}
            else if !w.map.tile(cell){'#'}
            else if cell==w.map.door&&!w.unlocked{'+'}
            else if w.items.iter().any(|a|a.pos==cell&&a.kind==Kind::Key){Kind::Key.glyph()}
            else if w.items.iter().any(|a|a.pos==cell&&a.kind==Kind::Blade){Kind::Blade.glyph()}
            else if w.corpses.iter().any(|c|c.pos==cell){'%'}
            else if w.items.iter().any(|a|a.pos==cell){Kind::Food.glyph()}
            else if cell==w.map.exit{'>'}
            else{'.'};
            write!(out,"{c}")?;
        }
        writeln!(out)?;
    }
    writeln!(out,"@ YOU A-H ALLY g FOE p PET + LOCK ? KEY ! FOOD ) BLADE % CORPSE > EXIT")?;
    write!(out,"Pet: ")?;
    if let Some(id)=w.owner{writeln!(out,"follows P{id}")?;}else{writeln!(out,"unclaimed")?;}
    if who{
        writeln!(out,"WHO | THE DEPTHS")?;
        for (i,a) in w.players.iter().enumerate(){
            writeln!(out,"{} P{} | {} | HP {}/{}",if a.id==p.id{'@'}else{(b'A'+i as u8) as char},a.id,zone(a.pos),a.hp,HP)?;
        }
        writeln!(out,"Corpses in dungeon: {}",w.corpses.len())?;
        for c in &w.corpses{
            writeln!(out,"% P{} | {} | deceased",c.id,zone(c.pos))?;
        }
    }
    out.flush()
}
fn save(rec:Option<&Recorder>,p:Player,start:Instant,outcome:Outcome){
    if let Some(r)=rec{let _=r.save(p.score as u64,1,start.elapsed().as_secs(),outcome);}
}
fn run(out:&mut impl Write,input:Receiver<u8>,store:&mut Store,rec:Option<&Recorder>,interactive:bool)->io::Result<()>{
    let Some(initial)=store.join(now()).map_err(storage)?else{
        writeln!(out,"DUNGEON FULL — ACCESS DENIED")?;return out.flush()
    };
    let mut w=initial.world;let mut p=initial.turn.player;let id=p.id;
    let start=Instant::now();let mut next_poll=start+POLL;let mut next_save=start+SAVE;
    let mut who=false;let mut inventory=false;let mut status=initial.turn.message.to_string();
    let result:io::Result<Outcome>=(||{
        draw(out,&w,p,&status,who,inventory,interactive)?;
        loop{
            if Instant::now()>=next_save{save(rec,p,start,Outcome::Playing);next_save=Instant::now()+SAVE;}
            if Instant::now()>=next_poll{
                let Some(v)=store.action(id,Action::Poll,now()).map_err(storage)?else{
                    writeln!(out,"SESSION EXPIRED")?;return Ok(Outcome::Disconnect)
                };
                let changed=v.world.revision!=w.revision;p=v.turn.player;w=v.world;
                if changed{draw(out,&w,p,&status,who,inventory,interactive)?;}
                next_poll=Instant::now()+POLL;
            }
            match input.recv_timeout(next_poll.min(next_save).saturating_duration_since(Instant::now())){
                Ok(b'q'|b'Q'|3)=>return Ok(Outcome::Quit),
                Ok(b'i'|b'I')=>{
                    inventory=!inventory;who=false;
                    draw(out,&w,p,&status,who,inventory,interactive)?;thread::sleep(PACE);
                }
                Ok(27)=>{
                    inventory=false;who=false;
                    draw(out,&w,p,&status,who,inventory,interactive)?;thread::sleep(PACE);
                }
                Ok(b'?')=>{
                    inventory=false;who=!who;
                    draw(out,&w,p,&status,who,inventory,interactive)?;thread::sleep(PACE);
                }
                Ok(k)=>{
                    if let Some(action)=key_action(k,inventory){
                        let Some(v)=store.action(id,action,now()).map_err(storage)?else{
                            writeln!(out,"SESSION EXPIRED")?;return Ok(Outcome::Disconnect)
                        };
                        w=v.world;p=v.turn.player;
                        status=match v.turn.warning{
                            Some(warning)=>format!("{} {}",v.turn.message,warning),
                            None=>v.turn.message.to_string()
                        };
                        draw(out,&w,p,&status,who,inventory,interactive)?;
                        match v.turn.end{
                            Some(End::Dead)=>return Ok(Outcome::Dead),
                            Some(End::Escaped)=>return Ok(Outcome::Cleared),
                            None=>{}
                        }
                        next_poll=Instant::now()+POLL;
                    }
                    thread::sleep(PACE);
                }
                Err(RecvTimeoutError::Timeout)=>{},
                Err(RecvTimeoutError::Disconnected)=>return Ok(Outcome::Disconnect),
            }
        }
    })();
    let _=store.leave(id);
    let outcome=match &result{Ok(o)=>*o,Err(_)=>Outcome::OutputError};
    save(rec,p,start,outcome);result?;
    let ending=match outcome{
        Outcome::Dead=>"YOU DIED — ACCESS DENIED — SESSION CLOSED",
        Outcome::Cleared=>"EXPEDITION COMPLETE — SESSION CLOSED",
        _=>"ACCESS DENIED — SESSION CLOSED",
    };
    writeln!(out,"{ending} | Score {}",p.score)?;out.flush()
}
pub fn launch()->io::Result<()>{
    let path=std::env::var_os("TARPIT_DEPTHS_DB").map(PathBuf::from).unwrap_or_else(||PathBuf::from("depths.sqlite3"));
    let recorder=Recorder::from_session(GameId::TheDepths);
    crate::terminal::run_with_io(|out,input,interactive|{
        let mut s=Store::open(&path).map_err(storage)?;
        run(out,input,&mut s,recorder.as_ref(),interactive)
    })
}
