//! Rogue Access, an original turn-based terminal dungeon challenge.
mod dungeon;
use self::dungeon::{Game, Pos, Status, Menu, ItemKind, H, W, LAST_DEPTH,
    HP_MAX, FOOD_MAX, INVENTORY_CAP, levels_at_depth};
use crate::{games::GameId, score::{Outcome, Recorder}};
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn draw(out:&mut impl Write,g:&Game,interactive:bool)->io::Result<()> {
    if interactive {write!(out,"\x1b[2J\x1b[H")?;}
    writeln!(out,"FAIL2PLAY | ROGUE ACCESS")?;
    writeln!(out,"DEPTH {}/{}  SECTOR {}/{}  HP {:02}/{}  FOOD {:03}/{}",
        g.depth,LAST_DEPTH,g.sector,levels_at_depth(g.depth),g.hp,HP_MAX,g.food,FOOD_MAX)?;
    writeln!(out,"ATK {}  DEF {}  WARD {}  SCORE {}  TURNS {}",
        g.attack(),g.armor.defense(),g.ward,g.score(),g.turns)?;
    if g.menu==Menu::Inventory||g.menu==Menu::Drop{
        writeln!(out,"\n{} // {}/{} SLOTS",if g.menu==Menu::Drop{"DROP ITEM"}else{"INVENTORY"},g.inventory.len(),INVENTORY_CAP)?;
        writeln!(out,"Weapon: {} (+{} blessing) | Armor: {}",g.weapon.name(),g.temper,g.armor.name())?;
        for (i,item) in g.inventory.iter().enumerate(){
            match item{
                ItemKind::Weapon(w)=>writeln!(out,"{}  {}  [attack {}{}]",i+1,w.name(),w.attack(),if *w==dungeon::Weapon::Maul{", heavy"}else{""})?,
                ItemKind::Armor(a)=>writeln!(out,"{}  {}  [defense {}{}]",i+1,a.name(),a.defense(),if *a==dungeon::Armor::Plate{", heavy"}else{""})?,
                _=>writeln!(out,"{}  {}",i+1,item.name())?,
            }
        }
        writeln!(out,"Select a slot to {}. X toggles drop mode. I / ESC closes.",
            if g.menu==Menu::Drop{"drop"}else{"use or equip"})?;
    }else if g.menu==Menu::Altar{
        let remains=g.inventory.iter().filter(|i|**i==ItemKind::Corpse).count();
        writeln!(out,"\nOFFERING ALTAR | {} uses remaining | {} remains carried",g.floor.altar_uses,remains)?;
        writeln!(out,"Each blessing consumes one set of remains.")?;
        writeln!(out,"1  Renewal: +14 HP and +35 food")?;
        writeln!(out,"2  Temper: +1 permanent attack (up to +3)")?;
        writeln!(out,"3  Ward: protect the next four hits")?;
        writeln!(out,"V / ESC closes.")?;
    }else{
        writeln!(out,"+{}+","-".repeat(W))?;
        for y in 0..H{
            write!(out,"|")?;
            for x in 0..W{write!(out,"{}",g.cell(Pos{x,y}))?;}
            writeln!(out,"|")?;
        }
        writeln!(out,"+{}+","-".repeat(W))?;
        writeln!(out,"@ YOU  > STAIRS  X SEALED  A ALTAR  B WARDEN  * MARK")?;
        writeln!(out,"s/G/r ENEMIES | $ TOKEN ! TONIC % FOOD ) WEAPON [ ARMOR & REMAINS")?;
        writeln!(out,"HJKL/WASD MOVE  YUBN DIAGONAL  . WAIT  > DESCEND")?;
        writeln!(out,"G PICK UP  I INVENTORY  V OFFERING")?;
    }
    writeln!(out,"{}",g.message)?;
    out.flush()
}

fn save(recorder:Option<&Recorder>,g:&Game,start:Instant,outcome:Outcome) {
    if let Some(r)=recorder {
        let _=r.save(g.score(),u16::from(g.depth),start.elapsed().as_secs(),outcome);
    }
}
fn run(out:&mut impl Write,input:Receiver<u8>,seed:u64,recorder:Option<&Recorder>,interactive:bool)->io::Result<()> {
    let start=Instant::now();
    let mut next_save=start+Duration::from_secs(30);
    let mut game=Game::new(seed);
    let result:io::Result<Outcome>=(||{
        writeln!(out,"[ FAIL2PLAY / ROGUE ACCESS ]\nInteractive verification required.\nExplore 13 sectors across five depths and recover the archive.\nChallenge completion closes this decoy session.")?;
        out.flush()?;
        draw(out,&game,interactive)?;
        loop {
            if Instant::now()>=next_save {
                save(recorder,&game,start,Outcome::Playing);
                next_save=Instant::now()+Duration::from_secs(30);
            }
            match input.recv_timeout(Duration::from_secs(1)) {
                Ok(b'q'|b'Q'|3)=>return Ok(Outcome::Quit),
                Ok(key)=>{
                    if game.command(key) {
                        draw(out,&game,interactive)?;
                        match game.status {
                            Status::Cleared=>return Ok(Outcome::Cleared),
                            Status::Dead=>return Ok(Outcome::Dead),
                            Status::Playing=>{},
                        }
                        thread::sleep(Duration::from_millis(150));
                    } else {thread::sleep(Duration::from_millis(20));}
                }
                Err(RecvTimeoutError::Timeout)=>{},
                Err(RecvTimeoutError::Disconnected)=>return Ok(Outcome::Disconnect),
            }
        }
    })();
    let outcome=match &result {Ok(v)=>*v,Err(_)=>Outcome::OutputError};
    save(recorder,&game,start,outcome);
    result?;
    // All endings close the SSH session. None returns any actual credential.
    writeln!(out,"{} | {} | Depth {} sector {} | Score {} | Elapsed {}s",
        match outcome {Outcome::Cleared=>"CHALLENGE COMPLETE — SESSION CLOSED",
            Outcome::Dead=>"GAME OVER — ACCESS DENIED",_=>"ACCESS DENIED — SESSION CLOSED"},
        outcome.label(),game.depth,game.sector,game.score(),start.elapsed().as_secs())?;
    out.flush()
}
pub fn launch()->io::Result<()> {
    let seed=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    let recorder=Recorder::from_session(GameId::RogueAccess);
    crate::terminal::run_with_io(|out,input,interactive|
        run(out,input,seed,recorder.as_ref(),interactive))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventory_and_dungeon_render_separately_without_numpad_hint(){
        let mut game=Game::new(3);let mut output=Vec::new();
        draw(&mut output,&game,false).unwrap();
        let map=String::from_utf8(output).unwrap();
        assert!(map.contains("G PICK UP  I INVENTORY  V OFFERING"));
        assert!(!map.to_lowercase().contains("numpad"));
        assert!(!map.contains("1/3/7/9"));
        game.command(b'i');let mut output=Vec::new();draw(&mut output,&game,false).unwrap();
        let menu=String::from_utf8(output).unwrap();
        assert!(menu.contains("INVENTORY"));assert!(menu.contains("Field knife"));
    }
    #[test]
    fn scripted_session_ends_on_quit_without_shell() {
        let (tx,rx)=std::sync::mpsc::channel();
        tx.send(b'.').unwrap();tx.send(b'q').unwrap();drop(tx);
        let mut output=Vec::new();
        run(&mut output,rx,19,None,false).unwrap();
        let text=String::from_utf8(output).unwrap();
        assert!(text.contains("ROGUE ACCESS"));
        assert!(text.contains("TURNS 1"));
        assert!(text.contains("ACCESS DENIED"));
        assert!(!text.contains("\x1b"));
    }
}
