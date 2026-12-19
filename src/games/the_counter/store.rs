//! Each mutation acquires SQLite's writer lock before reading the room.
//! A winning push advances everyone in the same transaction.
use super::model::*;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::{path::Path, time::Duration};

const SCHEMA: &str = include_str!("schema.sql");
const HISTORY_LIMIT: i64 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action { Poll, Move(Direction), Reset }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event { Idle, Moved, Pushed, Blocked, Reset, Cooldown, Completed,
    Advanced{targets:usize}, LevelChanged }

pub enum Join { Joined(i64, Room), Full, Finishing }
pub struct View { pub room: Room, pub event: Event }
pub struct Store { conn: Connection }

fn invalid() -> rusqlite::Error { rusqlite::Error::InvalidQuery }

fn bump(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute("UPDATE counter_room SET revision=revision+1 WHERE id=1", [])?;
    Ok(())
}

fn load(tx: &Transaction<'_>) -> rusqlite::Result<Room> {
    let (version, revision, level, step): (i64, i64, i64, i64) = tx.query_row(
        "SELECT r.layout_version,r.revision,r.level_index,o.step FROM counter_room r JOIN counter_order o ON r.level_index=o.level_index WHERE r.id=1", [],
        |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    if version != 3 || level<0 || level as usize>=levels().len() || step<0 || step as usize>=LEVEL_COUNT { return Err(invalid()); }
    let crates = {
        let mut s = tx.prepare("SELECT position FROM counter_crates ORDER BY position")?;
        let rows = s.query_map([], |r| r.get::<_, i64>(0).map(|p| p as Position))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let players = {
        let mut s = tx.prepare("SELECT id,position,seen FROM counter_players ORDER BY id")?;
        let rows = s.query_map([], |r| Ok(Player { id:r.get(0)?,pos:r.get::<_, i64>(1)? as Position,seen:r.get(2)? }))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let last_reset = tx.query_row(
        "SELECT player_id,reset_at FROM counter_reset_log ORDER BY revision DESC LIMIT 1",
        [], |r| Ok(Reset { by:r.get(0)?,at:r.get(1)? })).optional()?;
    let room = Room { revision,level:level as usize,step:step as usize,crates,players,last_reset };
    if !room.valid() { return Err(invalid()); }
    Ok(room)
}

fn purge(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<()> {
    let removed = tx.execute("DELETE FROM counter_players WHERE seen <= ?1",
        [now.saturating_sub(LEASE_SECONDS)])?;
    if removed > 0 { bump(tx)?; }
    Ok(())
}

// Keep a completed legacy prefix (including the in-progress board) intact.
// New campaigns always start with the tutorial. Shuffle only within bands,
// inside the same transaction as room creation/reset.
fn create_order(tx:&Transaction<'_>, legacy_prefix:usize) -> rusqlite::Result<()> {
    if legacy_prefix>=LEGACY_COUNT {return Err(invalid());}
    tx.execute("DELETE FROM counter_order", [])?;
    let mut order:Vec<usize>=(0..=legacy_prefix).collect();
    for band in campaign_bands() {
        let mut shuffled=Vec::new();
        for id in band.into_iter().filter(|&id|id>legacy_prefix) {
            let key:i64=tx.query_row("SELECT random()",[],|r|r.get(0))?;
            shuffled.push((key,id));
        }
        shuffled.sort_unstable();
        order.extend(shuffled.into_iter().map(|(_,id)|id));
    }
    if order.len()!=LEVEL_COUNT {return Err(invalid());}
    let mut stmt=tx.prepare("INSERT INTO counter_order(step,level_index) VALUES(?1,?2)")?;
    for (step,id) in order.into_iter().enumerate() {
        stmt.execute(params![step as i64,id as i64])?;
    }
    Ok(())
}

fn next_level(tx:&Transaction<'_>, room:&Room) -> rusqlite::Result<usize> {
    tx.query_row("SELECT level_index FROM counter_order WHERE step=?1",
        [(room.step+1) as i64], |r|r.get::<_,i64>(0).map(|id|id as usize))
}

// Restore a level or advance to a different one, preserving live session IDs.
fn replace_level(tx:&Transaction<'_>, room:&Room, level:usize) -> rusqlite::Result<()> {
    let template=levels().get(level).ok_or_else(invalid)?;
    let step:i64=tx.query_row("SELECT step FROM counter_order WHERE level_index=?1",
        [level as i64],|r|r.get(0))?;
    let mut fresh=Room{revision:room.revision,level,step:step as usize,crates:template.initial_crates.clone(),
        players:Vec::new(),last_reset:room.last_reset};
    for mut p in room.players.iter().copied() {
        p.pos=fresh.spawn().ok_or_else(invalid)?;
        fresh.players.push(p);
    }
    if !fresh.valid() { return Err(invalid()); }
    tx.execute("DELETE FROM counter_crates", [])?;
    tx.execute("DELETE FROM counter_players", [])?;
    for pos in fresh.crates {
        tx.execute("INSERT INTO counter_crates(position) VALUES(?1)",[pos as i64])?;
    }
    for p in fresh.players {
        tx.execute("INSERT INTO counter_players(id,position,seen) VALUES(?1,?2,?3)",
            params![p.id,p.pos as i64,p.seen])?;
    }
    tx.execute("UPDATE counter_room SET level_index=?1,revision=revision+1 WHERE id=1",[level as i64])?;
    Ok(())
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> { Self::initialize(Connection::open(path)?) }

    fn initialize(mut conn: Connection) -> rusqlite::Result<Self> {
        conn.busy_timeout(Duration::from_millis(900))?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version:i64=tx.query_row("PRAGMA user_version",[],|r|r.get(0))?;
        match version {
            0=>{
                let exists:i64=tx.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name='counter_room'",[],|r|r.get(0))?;
                if exists!=0 {
                    let old:i64=tx.query_row("SELECT layout_version FROM counter_room WHERE id=1",[],|r|r.get(0))?;
                    if old!=1 {return Err(invalid());}
                    tx.execute_batch(include_str!("migration_before.sql"))?;
                    tx.execute_batch(include_str!("schema_v2.sql"))?;
                    tx.execute_batch(include_str!("migration_after.sql"))?;
                    Self::migrate_v2(&tx)?;
                } else {
                    tx.execute_batch(SCHEMA)?;
                    tx.execute("INSERT INTO counter_room VALUES(1,3,0,0)",[])?;
                    for &pos in &levels()[0].initial_crates {
                        tx.execute("INSERT INTO counter_crates(position) VALUES(?1)",[pos as i64])?;
                    }
                    create_order(&tx,0)?;
                }
                tx.execute_batch("PRAGMA user_version=3;")?;
            }
            2=>{
                Self::migrate_v2(&tx)?;
                tx.execute_batch("PRAGMA user_version=3;")?;
            }
            3=>{},
            _=>return Err(invalid()),
        }
        let count:i64=tx.query_row("SELECT count(*) FROM counter_order",[],|r|r.get(0))?;
        if count != LEVEL_COUNT as i64 {return Err(invalid());}
        load(&tx)?;
        tx.commit()?;
        Ok(Self { conn })
    }

    fn migrate_v2(tx:&Transaction<'_>) -> rusqlite::Result<()> {
        let (version,current):(i64,i64)=tx.query_row("SELECT layout_version,level_index FROM counter_room WHERE id=1",
            [],|r|Ok((r.get(0)?,r.get(1)?)))?;
        if version!=2 || current<0 || current as usize>=LEGACY_COUNT {return Err(invalid());}
        tx.execute_batch(include_str!("migration_v2_before.sql"))?;
        tx.execute_batch(SCHEMA)?;
        tx.execute_batch(include_str!("migration_v2_after.sql"))?;
        create_order(tx,current as usize)
    }

    pub fn join(&mut self, now: i64) -> rusqlite::Result<Join> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        purge(&tx, now)?;
        let mut room = load(&tx)?;
        if room.solved() {
            if room.final_level() && !room.players.is_empty() {
                tx.commit()?;
                return Ok(Join::Finishing);
            }
            // A previously solved v1 room resumes at level two. Only a solved
            // final level restarts the whole campaign when its last member leaves.
            let next=if room.final_level() {create_order(&tx,0)?; 0} else {next_level(&tx,&room)?};
            replace_level(&tx,&room,next)?;
            room=load(&tx)?;
        }
        if room.players.len() >= MAX_PLAYERS {
            tx.commit()?;
            return Ok(Join::Full);
        }
        let pos=room.spawn().ok_or_else(invalid)?;
        tx.execute("INSERT INTO counter_players(position,seen) VALUES(?1,?2)",params![pos as i64,now])?;
        let id=tx.last_insert_rowid();
        bump(&tx)?;
        let room=load(&tx)?;
        tx.commit()?;
        Ok(Join::Joined(id,room))
    }

    pub fn action(&mut self,id:i64,action:Action,now:i64,expected_level:usize)->rusqlite::Result<Option<View>> {
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        purge(&tx,now)?;
        let mut room=load(&tx)?;
        let Some(player)=room.players.iter_mut().find(|p|p.id==id) else {
            tx.commit()?;
            return Ok(None);
        };
        player.seen=now;
        tx.execute("UPDATE counter_players SET seen=?1 WHERE id=?2",params![now,id])?;
        if room.solved() {
            if room.final_level() {
                tx.commit()?;
                return Ok(Some(View{room,event:Event::Completed}));
            }
            let next=next_level(&tx,&room)?;
            replace_level(&tx,&room,next)?;
            let room=load(&tx)?;
            tx.commit()?;
            return Ok(Some(View{room,event:Event::LevelChanged}));
        }
        // Do not execute a movement/reset sent while the player viewed another
        // level: a peer may have completed it since the last client frame.
        if room.level!=expected_level {
            tx.commit()?;
            return Ok(Some(View{room,event:Event::LevelChanged}));
        }
        let mut event=Event::Idle;
        match action {
            Action::Poll=>{},
            Action::Move(dir)=>{
                if let Some(m)=room.movement(id,dir) {
                    if let Some((from,to))=m.crate_move {
                        tx.execute("UPDATE counter_crates SET position=?1 WHERE position=?2",params![to as i64,from as i64])?;
                        event=Event::Pushed;
                    } else {event=Event::Moved;}
                    tx.execute("UPDATE counter_players SET position=?1 WHERE id=?2",params![m.to as i64,id])?;
                    bump(&tx)?;
                } else {event=Event::Blocked;}
            }
            Action::Reset=>{
                if room.reset_wait(now)>0 {event=Event::Cooldown;}
                else {
                    replace_level(&tx,&room,room.level)?;
                    tx.execute("INSERT INTO counter_reset_log SELECT revision,?1,?2 FROM counter_room WHERE id=1",params![id,now])?;
                    tx.execute("DELETE FROM counter_reset_log WHERE revision NOT IN (SELECT revision FROM counter_reset_log ORDER BY revision DESC LIMIT ?1)",[HISTORY_LIMIT])?;
                    event=Event::Reset;
                }
            }
        }
        let mut room=load(&tx)?;
        if room.solved()&&!room.final_level() {
            let targets=room.template().crate_count;
            let next=next_level(&tx,&room)?;
            replace_level(&tx,&room,next)?;
            room=load(&tx)?;
            event=Event::Advanced{targets};
        }
        tx.commit()?;
        Ok(Some(View{room,event}))
    }

    pub fn leave(&mut self,id:i64)->rusqlite::Result<()> {
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute("DELETE FROM counter_players WHERE id=?1",[id])?>0 {bump(&tx)?;}
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, sync::{Arc, Barrier, atomic::{AtomicUsize, Ordering}}, thread};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct TestDb(PathBuf);
    impl TestDb {
        fn new() -> Self {
            let path=std::env::temp_dir().join(format!("fail2play-counter-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn path(&self)->PathBuf { self.0.join("room.sqlite3") }
    }
    impl Drop for TestDb { fn drop(&mut self) { let _=std::fs::remove_dir_all(&self.0); } }

    fn joined(s: &mut Store, now: i64) -> (i64, Room) {
        match s.join(now).unwrap() {
            Join::Joined(id,room)=>(id,room),
            _=>panic!("expected a joined player"),
        }
    }

    fn order(s:&Store)->Vec<usize> {
        let mut stmt=s.conn.prepare("SELECT level_index FROM counter_order ORDER BY step").unwrap();
        let rows=stmt.query_map([],|r|r.get::<_,i64>(0).map(|id|id as usize)).unwrap();
        rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
    }

    #[test]
    fn shuffled_order_is_a_persistent_permutation_with_ten_level_bands() {
        let db=TestDb::new();
        let mut s=Store::open(&db.path()).unwrap();
        let first=order(&s);
        assert_eq!(first[0],0);
        assert_eq!(first.len(),LEVEL_COUNT);
        let mut offset=1;
        for mut band in campaign_bands() {
            let mut actual=first[offset..offset+band.len()].to_vec();
            actual.sort_unstable();
            band.sort_unstable();
            assert_eq!(actual,band);
            offset+=band.len();
        }
        let (id,_)=joined(&mut s,100);
        s.action(id,Action::Reset,100,0).unwrap().unwrap();
        s.leave(id).unwrap();
        drop(s);
        let s=Store::open(&db.path()).unwrap();
        assert_eq!(order(&s),first);
    }

    #[test]
    fn v2_migration_preserves_partial_board_prefix_ids_and_reset_history() {
        let conn=Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("schema_v2.sql")).unwrap();
        conn.execute_batch("PRAGMA user_version=2; INSERT INTO counter_room VALUES(1,2,47,25);").unwrap();
        let template=&levels()[25];
        // Move one crate according to a legal solution before persisting.
        let mut room=Room{revision:47,level:25,step:25,crates:template.initial_crates.clone(),
            players:vec![Player{id:25,pos:template.start,seen:100}],last_reset:None};
        for key in include_str!("levels.solutions").lines().nth(25).unwrap().bytes() {
            let dir=match key {b'w'=>Direction::Up,b's'=>Direction::Down,b'a'=>Direction::Left,b'd'=>Direction::Right,_=>unreachable!()};
            let m=room.movement(25,dir).unwrap();
            room.players[0].pos=m.to;
            if let Some((from,to))=m.crate_move {
                *room.crates.iter_mut().find(|p|**p==from).unwrap()=to;
                break;
            }
        }
        room.crates.sort_unstable();
        for &p in &room.crates {conn.execute("INSERT INTO counter_crates VALUES(?1)",[p as i64]).unwrap();}
        conn.execute("INSERT INTO counter_players VALUES(25,?1,100)",[room.players[0].pos as i64]).unwrap();
        conn.execute("INSERT INTO counter_reset_log VALUES(14,25,100)",[]).unwrap();
        let mut s=Store::initialize(conn).unwrap();
        let mut scheduled=order(&s);
        assert_eq!(&scheduled[..26],&(0..26).collect::<Vec<_>>());
        scheduled.sort_unstable();
        assert_eq!(scheduled,(0..LEVEL_COUNT).collect::<Vec<_>>());
        let (id,migrated)=joined(&mut s,101);
        assert_eq!((migrated.level,migrated.step),(25,25));
        assert_eq!(migrated.crates,room.crates);
        assert_eq!(migrated.last_reset,Some(Reset{by:25,at:100}));
        assert!(id>25);
    }

    #[test]
    fn all_campaign_steps_advance_once_without_repetition() {
        let mut s=Store::initialize(Connection::open_in_memory().unwrap()).unwrap();
        let schedule=order(&s);
        let (id,mut room)=joined(&mut s,100);
        let solutions:Vec<_>=include_str!("levels.solutions").lines().collect();
        for (step,&level) in schedule.iter().enumerate() {
            assert_eq!((room.level,room.step),(level,step));
            for key in solutions[level].bytes() {
                let dir=match key {b'w'=>Direction::Up,b's'=>Direction::Down,b'a'=>Direction::Left,b'd'=>Direction::Right,_=>unreachable!()};
                let view=s.action(id,Action::Move(dir),100,level).unwrap().unwrap();
                assert_ne!(view.event,Event::Blocked);
                room=view.room;
            }
            if step+1<LEVEL_COUNT {assert_eq!(room.step,step+1);}
        }
        assert!(room.solved()&&room.final_level());
        assert_eq!(room.step,LEVEL_COUNT-1);
    }

    #[test]
    fn room_survives_all_players_leaving_and_reopening() {
        let db=TestDb::new();
        let mut s=Store::open(&db.path()).unwrap();
        let (id,_)=joined(&mut s,100);
        for dir in [Direction::Down,Direction::Right,Direction::Right] {
            s.action(id,Action::Move(dir),101,0).unwrap().unwrap();
        }
        let before=s.action(id,Action::Poll,101,0).unwrap().unwrap().room.crates;
        assert_ne!(before,levels()[0].initial_crates);
        s.leave(id).unwrap();
        drop(s);
        let mut s=Store::open(&db.path()).unwrap();
        let (next,room)=joined(&mut s,200);
        assert_eq!(room.crates,before);
        assert_ne!(next,id);
        assert_eq!(room.players.len(),1);
    }

    #[test]
    fn room_capacity_and_stale_lease_are_bounded() {
        let mut s=Store::initialize(Connection::open_in_memory().unwrap()).unwrap();
        let mut ids=Vec::new();
        for _ in 0..MAX_PLAYERS { ids.push(joined(&mut s,100).0); }
        assert!(matches!(s.join(100).unwrap(),Join::Full));
        let first=ids[0];
        assert!(s.action(first,Action::Poll,129,0).unwrap().is_some());
        let (id,room)=joined(&mut s,130);
        assert_eq!(room.players.len(),2);
        assert!(id>ids[MAX_PLAYERS-1]);
        assert!(s.action(ids[1],Action::Move(Direction::Down),130,0).unwrap().is_none());
    }

    #[test]
    fn reset_restores_crates_and_relocates_players_atomically() {
        let mut s=Store::initialize(Connection::open_in_memory().unwrap()).unwrap();
        let (a,_)=joined(&mut s,100);
        let (b,_)=joined(&mut s,100);
        for dir in [Direction::Down,Direction::Right,Direction::Right] {
            s.action(a,Action::Move(dir),101,0).unwrap().unwrap();
        }
        let reset=s.action(b,Action::Reset,102,0).unwrap().unwrap();
        assert_eq!(reset.event,Event::Reset);
        assert_eq!(reset.room.crates,levels()[0].initial_crates);
        assert!(reset.room.valid());
        assert_eq!(reset.room.players.iter().map(|p|p.id).collect::<Vec<_>>(),vec![a,b]);
        let blocked=s.action(a,Action::Reset,103,0).unwrap().unwrap();
        assert_eq!(blocked.event,Event::Cooldown);
        assert_eq!(blocked.room.revision,reset.room.revision);
        assert_eq!(blocked.room.last_reset,Some(Reset{by:b,at:102}));
    }

    #[test]
    fn solved_level_advances_everyone_and_stale_actions_do_not_move_new_room() {
        let db=TestDb::new();
        let mut s=Store::open(&db.path()).unwrap();
        let (a,_)=joined(&mut s,100);
        let (b,_)=joined(&mut s,100);
        s.conn.execute("UPDATE counter_players SET position=?1 WHERE id=?2",
            params![(13+11) as i64,b]).unwrap();
        let solution=include_str!("levels.solutions").lines().next().unwrap();
        let mut last=None;
        for key in solution.bytes() {
            let dir=match key {b'w'=>Direction::Up,b's'=>Direction::Down,b'a'=>Direction::Left,
                b'd'=>Direction::Right,_=>unreachable!()};
            last=Some(s.action(a,Action::Move(dir),101,0).unwrap().unwrap());
        }
        let view=last.unwrap();
        assert_eq!(view.event,Event::Advanced{targets:3});
        assert_eq!(view.room.step,1);
        assert_eq!(view.room.crates,levels()[view.room.level].initial_crates);
        assert_eq!(view.room.players.iter().map(|p|p.id).collect::<Vec<_>>(),vec![a,b]);
        assert!(view.room.valid());
        // Peer sends a reset based on the previous map. Do not reset level two.
        let peer=s.action(b,Action::Reset,102,0).unwrap().unwrap();
        assert_eq!(peer.event,Event::LevelChanged);
        assert_eq!(peer.room.revision,view.room.revision);
        s.leave(a).unwrap();
        s.leave(b).unwrap();
        drop(s);
        let mut s=Store::open(&db.path()).unwrap();
        let (id,room)=joined(&mut s,103);
        assert_eq!(room.step,1);
        assert_eq!(room.level,view.room.level);
        assert!(id>b);
    }

    #[test]
    fn final_level_freezes_then_new_campaign_starts_after_departure() {
        let mut s=Store::initialize(Connection::open_in_memory().unwrap()).unwrap();
        let (_,room)=joined(&mut s,100);
        let tx=s.conn.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
        let final_index:usize=tx.query_row("SELECT level_index FROM counter_order WHERE step=?1",
            [(LEVEL_COUNT-1) as i64],|r|r.get::<_,i64>(0).map(|id|id as usize)).unwrap();
        replace_level(&tx,&room,final_index).unwrap();
        tx.commit().unwrap();
        let id=room.players[0].id;
        let solution=include_str!("levels.solutions").lines().nth(final_index).unwrap();
        let mut last=None;
        for key in solution.bytes() {
            let dir=match key {b'w'=>Direction::Up,b's'=>Direction::Down,b'a'=>Direction::Left,
                b'd'=>Direction::Right,_=>unreachable!()};
            last=Some(s.action(id,Action::Move(dir),101,final_index).unwrap().unwrap());
            if last.as_ref().unwrap().room.solved() {break;}
        }
        assert!(last.unwrap().room.solved());
        assert!(matches!(s.join(102).unwrap(),Join::Finishing));
        assert_eq!(s.action(id,Action::Reset,102,final_index).unwrap().unwrap().event,Event::Completed);
        s.leave(id).unwrap();
        let (next,fresh)=joined(&mut s,103);
        assert!(next>id);
        assert_eq!(fresh.level,0);
        assert_eq!(fresh.crates,levels()[0].initial_crates);
    }

    #[test]
    fn v1_database_migrates_with_level_one_progress_and_new_player_id() {
        let conn=Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("schema_v1.sql")).unwrap();
        conn.execute("INSERT INTO counter_room VALUES(1,1,11)",[]).unwrap();
        let mut crates=levels()[0].initial_crates.clone();
        crates[0]+=1;
        for &p in &crates {conn.execute("INSERT INTO counter_crates VALUES(?1)",[p as i64]).unwrap();}
        conn.execute("INSERT INTO counter_players(id,position,seen) VALUES(25,14,100)",[]).unwrap();
        let mut s=Store::initialize(conn).unwrap();
        let (id,room)=joined(&mut s,101);
        assert_eq!(room.level,0);
        assert_eq!(room.crates,crates);
        assert!(id>25);
        assert_eq!(room.players.len(),1);
    }

    #[test]
    fn previously_solved_v1_room_resumes_at_level_two() {
        let conn=Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("schema_v1.sql")).unwrap();
        conn.execute("INSERT INTO counter_room VALUES(1,1,47)",[]).unwrap();
        let level=&levels()[0];
        for p in (0..level.width*level.height).filter(|&p|level.target(p)) {
            conn.execute("INSERT INTO counter_crates VALUES(?1)",[p as i64]).unwrap();
        }
        let mut s=Store::initialize(conn).unwrap();
        let (_,room)=joined(&mut s,100);
        assert_eq!(room.step,1);
        assert_eq!(room.crates,levels()[room.level].initial_crates);
        assert!(!room.solved());
    }

    #[test]
    fn reset_history_is_capped_and_cooldown_expires() {
        let mut s=Store::initialize(Connection::open_in_memory().unwrap()).unwrap();
        let (id,_)=joined(&mut s,100);
        let mut now=100;
        for _ in 0..20 {
            assert_eq!(s.action(id,Action::Reset,now,0).unwrap().unwrap().event,Event::Reset);
            s.action(id,Action::Poll,now+20,0).unwrap().unwrap();
            s.action(id,Action::Poll,now+40,0).unwrap().unwrap();
            now+=RESET_COOLDOWN;
        }
        let count:i64=s.conn.query_row("SELECT count(*) FROM counter_reset_log",[],|r|r.get(0)).unwrap();
        assert_eq!(count,HISTORY_LIMIT);
    }

    #[test]
    fn two_connections_cannot_push_the_same_crate_at_once() {
        let db=TestDb::new();
        let mut s=Store::open(&db.path()).unwrap();
        let (a,_)=joined(&mut s,100);
        let (b,_)=joined(&mut s,100);
        s.conn.execute("UPDATE counter_players SET position=?1 WHERE id=?2",params![(2*13+2) as i64,a]).unwrap();
        s.conn.execute("UPDATE counter_players SET position=?1 WHERE id=?2",params![(13+3) as i64,b]).unwrap();
        let barrier=Arc::new(Barrier::new(2));
        let handles=[(a,Direction::Right),(b,Direction::Down)].map(|(id,dir)| {
            let path=db.path();
            let barrier=barrier.clone();
            thread::spawn(move || {
                let mut store=Store::open(&path).unwrap();
                barrier.wait();
                store.action(id,Action::Move(dir),101,0).unwrap().unwrap().event
            })
        });
        let events=handles.map(|h|h.join().unwrap());
        assert_eq!(events.iter().filter(|&&e|e==Event::Pushed).count(),1);
        assert_eq!(events.iter().filter(|&&e|e==Event::Blocked).count(),1);
        let room=s.action(a,Action::Poll,101,0).unwrap().unwrap().room;
        assert!(room.valid());
        assert!(!room.crates.contains(&(2*13+3)));
    }
}
