//! One authoritative arena per pair, synchronized by immediate transactions.
//! Each connection owns one lease. A departed duel is never re-paired.
use super::model::{Game, Side, TICK_MS};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::{path::Path, time::{Duration, SystemTime, UNIX_EPOCH}};

const LEASE_MS: i64 = 15_000;
const MAX_ROOMS: i64 = 16;
const MOVE_MS: i64 = 80;

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
        .as_millis().min(i64::MAX as u128) as i64
}

fn cleanup(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<()> {
    let lower = now.saturating_sub(LEASE_MS);
    let upper = now.saturating_add(LEASE_MS);
    tx.execute("UPDATE paddle_room SET left_at=NULL WHERE left_at<?1 OR left_at>?2",params![lower,upper])?;
    tx.execute("UPDATE paddle_room SET right_at=NULL WHERE right_at<?1 OR right_at>?2",params![lower,upper])?;
    tx.execute("DELETE FROM paddle_room WHERE left_at IS NULL AND right_at IS NULL",[])?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum View { Waiting, Active(Game), OpponentLeft(Game), Expired }

pub struct Client {
    conn: Connection,
    pub room: i64,
    pub side: Side,
}

struct Room {
    paired: bool,
    heartbeat: [Option<i64>;2],
    moved: [i64;2],
    next_tick: i64,
    game: Game,
}

impl Client {
    pub fn connect(path: &Path) -> rusqlite::Result<Option<Self>> { Self::connect_at(path,now_ms()) }
    fn connect_at(path: &Path, now: i64) -> rusqlite::Result<Option<Self>> {
        let mut conn=Connection::open(path)?;
        conn.busy_timeout(Duration::from_millis(500))?;
        conn.execute_batch(include_str!("schema.sql"))?;
        let tx=conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        cleanup(&tx,now)?;
        let waiting:Option<i64>=tx.query_row(
            "SELECT id FROM paddle_room WHERE paired=0 AND left_at IS NOT NULL ORDER BY id LIMIT 1",
            [],|r|r.get(0)).optional()?;
        let (room,side)=if let Some(id)=waiting {
            tx.execute("UPDATE paddle_room SET paired=1,right_at=?1,next_tick=?2,state=?3,left_move=0,right_move=0 WHERE id=?4",
                params![now,now.saturating_add(TICK_MS),Game::default().encode().as_slice(),id])?;
            (id,Side::Right)
        } else {
            let count:i64=tx.query_row("SELECT COUNT(*) FROM paddle_room",[],|r|r.get(0))?;
            if count>=MAX_ROOMS {return Ok(None);}
            tx.execute("INSERT INTO paddle_room(left_at,next_tick,state) VALUES(?1,?2,?3)",
                params![now,now.saturating_add(TICK_MS),Game::default().encode().as_slice()])?;
            (tx.last_insert_rowid(),Side::Left)
        };
        tx.commit()?;
        Ok(Some(Self{conn,room,side}))
    }
    pub fn poll(&mut self, direction:i8) -> rusqlite::Result<View> { self.poll_at(direction,now_ms()) }
    fn poll_at(&mut self, direction:i8, now:i64) -> rusqlite::Result<View> {
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        cleanup(&tx,now)?;
        let row=tx.query_row(
            "SELECT paired,left_at,right_at,left_move,right_move,next_tick,state FROM paddle_room WHERE id=?1",
            [self.room], |r| {
                let blob:Vec<u8>=r.get(6)?;
                Ok(Room{paired:r.get::<_,i64>(0)?==1,heartbeat:[r.get(1)?,r.get(2)?],
                    moved:[r.get(3)?,r.get(4)?],next_tick:r.get(5)?,
                    game:Game::decode(&blob).ok_or(rusqlite::Error::InvalidQuery)?})
            }).optional()?;
        let Some(mut r)=row else {tx.commit()?;return Ok(View::Expired)};
        let me=self.side.index();let peer=self.side.other().index();
        if r.heartbeat[me].is_none() {tx.commit()?;return Ok(View::Expired);}
        r.heartbeat[me]=Some(now);
        let view=if !r.paired {View::Waiting}
        // A completed game is visible to the remaining player even if the
        // winner/loser closes the session before that player's next poll.
        else if r.game.winner().is_some() {View::Active(r.game)}
        else if r.heartbeat[peer].is_none() {View::OpponentLeft(r.game)}
        else {
            if direction!=0 && (r.moved[me]==0 || now.saturating_sub(r.moved[me])>=MOVE_MS || now<r.moved[me]) {
                r.game.move_paddle(self.side,direction);r.moved[me]=now;
            }
            // Exactly one transaction can advance the same deadline. No
            // unbounded catch-up after a process stall or a wall-clock jump.
            if now>=r.next_tick || r.next_tick>now.saturating_add(TICK_MS) {
                r.game.tick();r.next_tick=now.saturating_add(TICK_MS);
            }
            View::Active(r.game)
        };
        tx.execute("UPDATE paddle_room SET left_at=?1,right_at=?2,left_move=?3,right_move=?4,next_tick=?5,state=?6 WHERE id=?7",
                params![r.heartbeat[0],r.heartbeat[1],r.moved[0],r.moved[1],r.next_tick,r.game.encode().as_slice(),self.room])?;
        tx.commit()?;
        Ok(view)
    }
    fn leave(&mut self) -> rusqlite::Result<()> {
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sql=match self.side {
            Side::Left=>"UPDATE paddle_room SET left_at=NULL WHERE id=?1",
            Side::Right=>"UPDATE paddle_room SET right_at=NULL WHERE id=?1",
        };
        tx.execute(sql,[self.room])?;
        tx.execute("DELETE FROM paddle_room WHERE id=?1 AND left_at IS NULL AND right_at IS NULL",[self.room])?;
        tx.commit()
    }
}
impl Drop for Client { fn drop(&mut self){let _=self.leave();} }

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf,sync::atomic::{AtomicUsize,Ordering}};
    static NEXT:AtomicUsize=AtomicUsize::new(0);
    struct Db(PathBuf);
    impl Db {
        fn new()->Self {
            let dir=std::env::temp_dir().join(format!("f2p-paddle-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir.join("paddle.sqlite3"))
        }
        fn player(&self,time:i64)->Client {Client::connect_at(&self.0,time).unwrap().unwrap()}
    }
    impl Drop for Db {fn drop(&mut self){let _=std::fs::remove_dir_all(self.0.parent().unwrap());}}
    fn active(v:View)->Game {match v {View::Active(g)=>g,_=>panic!("not active: {v:?}")}}
    #[test]
    fn four_clients_two_authoritative_arenas() {
        let db=Db::new();let mut a=db.player(1000);
        assert_eq!(a.poll_at(0,1000).unwrap(),View::Waiting);
        let mut b=db.player(1000);let mut c=db.player(1000);
        assert_eq!(c.poll_at(0,1000).unwrap(),View::Waiting);
        let mut d=db.player(1000);
        assert_eq!((a.room,a.side),(b.room,Side::Left));assert_eq!(b.side,Side::Right);
        assert_eq!(c.room,d.room);assert_ne!(a.room,c.room);
        let first=active(a.poll_at(-1,1100).unwrap());
        let same=active(b.poll_at(0,1100).unwrap());
        assert_eq!(first,same);assert_eq!(first.paddles,[5,7]);assert_eq!(first.serve,7);
        let second=active(b.poll_at(1,1200).unwrap());
        assert_eq!(second,active(a.poll_at(0,1200).unwrap()));
        assert_eq!(second.paddles,[5,9]);assert_eq!(second.serve,6);
        let other=active(c.poll_at(0,1200).unwrap());
        assert_eq!(other,active(d.poll_at(0,1200).unwrap()));
        assert_eq!(other.paddles,[7,7]);assert_eq!(other.serve,7);
    }
    #[test]
    fn departure_stale_and_new_pair_do_not_retarget() {
        let db=Db::new();let mut a=db.player(1000);let b=db.player(1000);
        drop(b);assert!(matches!(a.poll_at(0,1100).unwrap(),View::OpponentLeft(_)));
        let mut c=db.player(1200);assert_ne!(a.room,c.room);
        let mut d=db.player(1200);assert_eq!(c.room,d.room);
        c.poll_at(0,15_900).unwrap();
        assert!(matches!(c.poll_at(0,16_300).unwrap(),View::OpponentLeft(_)));
        assert_eq!(d.poll_at(0,16_300).unwrap(),View::Expired);
        assert_eq!(a.poll_at(0,16_300).unwrap(),View::Expired);
    }
    #[test]
    fn finished_state_lingers_until_both_leave() {
        let db=Db::new();let a=db.player(1000);let mut b=db.player(1000);
        let mut g=Game::default();g.points[0]=super::super::model::TARGET;
        a.conn.execute("UPDATE paddle_room SET state=?1 WHERE id=?2",params![g.encode().as_slice(),a.room]).unwrap();
        drop(a);assert_eq!(active(b.poll_at(0,1100).unwrap()),g);
        drop(b);
        let conn=Connection::open(&db.0).unwrap();
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM paddle_room",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    }
    #[test]
    fn room_limit_and_movement_rate() {
        let db=Db::new();let mut players:Vec<_>=(0..MAX_ROOMS*2).map(|_|db.player(1000)).collect();
        assert!(Client::connect_at(&db.0,1000).unwrap().is_none());
        let p=&mut players[0];
        let a=active(p.poll_at(-1,1100).unwrap());
        let b=active(p.poll_at(-1,1101).unwrap());
        assert_eq!(a,b);assert_eq!(a.paddles[0],5);
        assert_eq!(active(p.poll_at(-1,1200).unwrap()).paddles[0],3);
    }
    #[test]
    fn concurrent_writes_never_double_tick() {
        let db=Db::new();let mut a=db.player(1000);let mut b=db.player(1000);
        let (x,y)=std::thread::scope(|s|{
            let x=s.spawn(||a.poll_at(-1,1100).unwrap());
            let y=s.spawn(||b.poll_at(1,1100).unwrap());
            (x.join().unwrap(),y.join().unwrap())
        });
        assert_eq!(active(x).serve,7);assert_eq!(active(y).serve,7);
        let final_state=active(a.poll_at(0,1100).unwrap());
        assert_eq!(final_state.paddles,[5,9]);assert_eq!(final_state.serve,7);
    }
}
