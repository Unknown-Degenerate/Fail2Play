//! Container-local, transactional pair matchmaking. No network endpoints,
//! credentials or peer IP addresses are exposed by this component.
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use super::{HEIGHT, WIDTH, GARBAGE_KIND};
use super::garbage::Attack;

const STALE_MS: i64 = 15_000;
const INTRO_MS: i64 = 2_000;
const MAX_PENDING: u32 = 32;
const MAX_PATTERNS: u32 = 4;
const MAX_PLAYERS: i64 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub board: Vec<u8>,
    pub score: u64,
    pub lines: u64,
}
impl Snapshot {
    fn valid(&self) -> bool {
        self.board.len() == WIDTH * HEIGHT && self.board.iter().all(|&v| v <= GARBAGE_KIND)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rival {
    pub id: i64,
    pub snapshot: Snapshot,
    pub pause_ms: u64,
}

#[derive(Debug)]
pub struct Exchange {
    pub rival: Option<Rival>,
    pub incoming: Attack,
}

pub struct MatchClient {
    conn: Connection,
    id: i64,
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
        .as_millis().min(i64::MAX as u128) as i64
}
fn integer(v: u64) -> i64 { v.min(i64::MAX as u64) as i64 }

fn clean(tx: &Transaction<'_>, now: i64) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM match_player WHERE heartbeat_ms < ?1",
               [now.saturating_sub(STALE_MS)])?;
    // Drop stale or nonreciprocal links and pending garbage atomically.
    tx.execute(
        "UPDATE match_player SET partner=NULL, pause_until_ms=0, incoming=0,incoming_patterns=0,incoming_cascades=0
         WHERE partner IS NOT NULL AND NOT EXISTS(
             SELECT 1 FROM match_player AS peer
             WHERE peer.id=match_player.partner AND peer.partner=match_player.id
         )", [],
    )?;
    Ok(())
}

fn register(tx: &Transaction<'_>, now: i64, s: &Snapshot) -> rusqlite::Result<i64> {
    if !s.valid() { return Err(rusqlite::Error::InvalidQuery); }
    let count: i64 = tx.query_row("SELECT COUNT(*) FROM match_player",[],|r|r.get(0))?;
    if count >= MAX_PLAYERS { return Err(rusqlite::Error::QueryReturnedNoRows); }
    tx.execute(
        "INSERT INTO match_player(heartbeat_ms,board,score,lines) VALUES(?1,?2,?3,?4)",
        params![now,s.board.as_slice(),integer(s.score),integer(s.lines)],
    )?;
    Ok(tx.last_insert_rowid())
}

impl MatchClient {
    pub fn connect(path: &Path, snapshot: &Snapshot) -> rusqlite::Result<Self> {
        Self::connect_at(path, snapshot, now_ms())
    }
    fn connect_at(path: &Path, snapshot: &Snapshot, now: i64) -> rusqlite::Result<Self> {
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_millis(200))?;
        conn.execute_batch(include_str!("../../../match_schema.sql"))?;
        conn.execute_batch("PRAGMA synchronous=NORMAL;")?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Upgrade existing session registries in-place under the write lock.
        let has_cascades:bool=tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('match_player') WHERE name='incoming_cascades')",
            [],|r|r.get(0))?;
        if !has_cascades {
            tx.execute_batch("ALTER TABLE match_player ADD COLUMN incoming_cascades INTEGER NOT NULL DEFAULT 0 CHECK(incoming_cascades BETWEEN 0 AND 1048575);")?;
        }
        clean(&tx, now)?;
        let id = register(&tx, now, snapshot)?;
        tx.commit()?;
        Ok(Self { conn, id })
    }

    /// Snapshot and garbage exchange is one atomic transaction. Unsuitable or
    /// disconnected peers never receive queued attacks from an old match.
    pub fn poll(&mut self, snapshot: &Snapshot, intended_peer: Option<i64>,
                outgoing: Attack) -> rusqlite::Result<Exchange> {
        self.poll_at(snapshot, intended_peer, outgoing, now_ms())
    }
    fn poll_at(&mut self, s: &Snapshot, intended_peer: Option<i64>, outgoing: Attack,
               now: i64) -> rusqlite::Result<Exchange> {
        if !s.valid() { return Err(rusqlite::Error::InvalidQuery); }
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut id = self.id;
        let updated = tx.execute(
            "UPDATE match_player SET heartbeat_ms=?1,board=?2,score=?3,lines=?4 WHERE id=?5",
            params![now,s.board.as_slice(),integer(s.score),integer(s.lines),id],
        )?;
        clean(&tx,now)?;
        if updated == 0 {
            id = register(&tx,now,s)?;
        }
        let mut partner: Option<i64> = tx.query_row(
            "SELECT partner FROM match_player WHERE id=?1",[id],|r|r.get(0)
        )?;
        if partner.is_none() {
            let candidate: Option<i64> = tx.query_row(
                "SELECT id FROM match_player WHERE partner IS NULL AND id<>?1 ORDER BY id LIMIT 1",
                [id],|r|r.get(0),
            ).optional()?;
            if let Some(peer) = candidate {
                tx.execute(
                    "UPDATE match_player SET partner=CASE WHEN id=?1 THEN ?2 ELSE ?1 END,
                        pause_until_ms=?3,incoming=0,incoming_patterns=0,incoming_cascades=0 WHERE id IN (?1,?2)",
                    params![id,peer,now.saturating_add(INTRO_MS)],
                )?;
                partner=Some(peer);
            }
        }
        let mut exchange=Exchange { rival: None, incoming: Attack::default() };
        if let Some(peer)=partner {
            let (pause_until,pending,patterns,cascades):(i64,i64,i64,u32)=tx.query_row(
                "SELECT pause_until_ms,incoming,incoming_patterns,incoming_cascades FROM match_player WHERE id=?1",[id],
                |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))
            )?;
            let rival=tx.query_row(
                "SELECT board,score,lines FROM match_player WHERE id=?1 AND partner=?2",
                params![peer,id],
                |r|Ok(Snapshot { board:r.get(0)?,score:r.get::<_,i64>(1)?.max(0) as u64,
                                   lines:r.get::<_,i64>(2)?.max(0) as u64 }),
            )?;
            if !rival.valid() { return Err(rusqlite::Error::InvalidQuery); }
            if now >= pause_until {
                if intended_peer == Some(peer) && !outgoing.is_empty() {
                    let existing:u32=tx.query_row("SELECT incoming_cascades FROM match_player WHERE id=?1",
                        [peer],|r|r.get(0))?;
                    let mut queue=Attack { cascades:existing,..Attack::default() };
                    queue.accumulate(outgoing);
                    tx.execute(
                        "UPDATE match_player SET incoming=MIN(32,incoming+?1), incoming_patterns=MIN(4,incoming_patterns+?2),incoming_cascades=?3 WHERE id=?4 AND partner=?5",
                        params![outgoing.lines.min(MAX_PENDING),outgoing.patterns.min(MAX_PATTERNS),queue.cascades,peer,id],
                    )?;
                }
                exchange.incoming=Attack { lines:pending.clamp(0,MAX_PENDING as i64) as u32,
                    patterns:patterns.clamp(0,MAX_PATTERNS as i64) as u32, cascades };
                if !exchange.incoming.is_empty() {
                    tx.execute("UPDATE match_player SET incoming=0,incoming_patterns=0,incoming_cascades=0 WHERE id=?1",[id])?;
                }
            }
            exchange.rival=Some(Rival { id:peer,snapshot:rival,
                pause_ms:pause_until.saturating_sub(now).max(0) as u64 });
        }
        tx.commit()?;
        self.id=id;
        Ok(exchange)
    }

    /// Atomically leave only when unpaired, so a newly formed real duel
    /// cannot be preempted by a local defensive opponent.
    pub fn withdraw_if_solo(&mut self) -> rusqlite::Result<bool> {
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let partner:Option<Option<i64>>=tx.query_row(
            "SELECT partner FROM match_player WHERE id=?1",[self.id],|r|r.get(0)).optional()?;
        if partner.flatten().is_some(){return Ok(false);}
        tx.execute("DELETE FROM match_player WHERE id=?1",[self.id])?;
        tx.commit()?;Ok(true)
    }

    fn disconnect(&mut self) -> rusqlite::Result<()> {
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("UPDATE match_player SET partner=NULL,pause_until_ms=0,incoming=0,incoming_patterns=0,incoming_cascades=0 WHERE partner=?1",[self.id])?;
        tx.execute("DELETE FROM match_player WHERE id=?1",[self.id])?;
        tx.commit()
    }
}

impl Drop for MatchClient {
    fn drop(&mut self) { let _=self.disconnect(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT:AtomicUsize=AtomicUsize::new(0);
    struct Db(PathBuf);
    impl Db {
        fn new()->Self {
            let dir=std::env::temp_dir().join(format!("block-tarpit-test-{}-{}",
                std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir.join("match.db"))
        }
    }
    impl Drop for Db {
        fn drop(&mut self) { let _=std::fs::remove_dir_all(self.0.parent().unwrap()); }
    }
    fn snap(n:u64)->Snapshot {
        Snapshot { board:vec![0;WIDTH*HEIGHT],score:n,lines:n }
    }
    #[test]
    fn cascade_queue_round_trips_exact_heights_in_existing_registry(){
        let db=Db::new();
        // Simulate a pre-cascade registry, including the old legacy counters.
        let conn=Connection::open(&db.0).unwrap();
        let old=include_str!("../../../match_schema.sql").replace(
            ",\n    incoming_cascades INTEGER NOT NULL DEFAULT 0 CHECK(incoming_cascades BETWEEN 0 AND 1048575)","");
        conn.execute_batch(&old).unwrap();drop(conn);
        let t=100_000;
        let mut a=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        let mut b=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        a.poll_at(&snap(0),None,Attack::default(),t).unwrap();
        let mut attack=Attack::cascade(5);attack.accumulate(Attack::cascade(12));
        a.poll_at(&snap(0),Some(b.id),attack,t+INTRO_MS).unwrap();
        a.poll_at(&snap(0),Some(b.id),Attack::cascade(8),t+INTRO_MS+1).unwrap();
        let result=b.poll_at(&snap(0),Some(a.id),Attack::default(),t+INTRO_MS+2).unwrap();
        assert_eq!(result.incoming.cascade_sizes().collect::<Vec<_>>(),vec![5,12,8]);
        assert_eq!(result.incoming.lines,0);
        assert_eq!(b.poll_at(&snap(0),Some(a.id),Attack::default(),t+INTRO_MS+3).unwrap().incoming,Attack::default());
    }
    #[test]
    fn two_players_match_pause_exchange_then_disconnect() {
        let db=Db::new(); let t=1000;
        let mut a=MatchClient::connect_at(&db.0,&snap(1),t).unwrap();
        assert!(a.poll_at(&snap(1),None,Attack::default(),t).unwrap().rival.is_none());
        let mut b=MatchClient::connect_at(&db.0,&snap(2),t).unwrap();
        let b_view=b.poll_at(&snap(2),None,Attack::default(),t).unwrap().rival.unwrap();
        assert_eq!(b_view.id,a.id);
        assert_eq!(b_view.pause_ms,2000);
        let a_view=a.poll_at(&snap(1),None,Attack::default(),t+100).unwrap().rival.unwrap();
        assert_eq!(a_view.id,b.id);
        assert_eq!(a_view.snapshot.score,2);
        assert_eq!(a_view.pause_ms,1900);
        a.poll_at(&snap(10),Some(b.id),Attack { lines:2, patterns:1 , ..Attack::default() },t+INTRO_MS).unwrap();
        let received=b.poll_at(&snap(2),Some(a.id),Attack::default(),t+INTRO_MS).unwrap();
        assert_eq!(received.incoming,Attack { lines:2, patterns:1 , ..Attack::default() });
        assert_eq!(received.rival.unwrap().snapshot.score,10);
        assert_eq!(b.poll_at(&snap(2),Some(a.id),Attack::default(),t+INTRO_MS+1).unwrap().incoming,Attack::default());
        drop(b);
        assert!(a.poll_at(&snap(10),None,Attack::default(),t+INTRO_MS+2).unwrap().rival.is_none());
    }
    #[test]
    fn solo_withdrawal_is_atomic_and_never_interrupts_a_paired_human() {
        let db=Db::new();let t=1000;
        let mut a=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        let mut b=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        b.poll_at(&snap(0),None,Attack::default(),t).unwrap();
        // A has not polled yet, but B already paired them.
        assert!(!a.withdraw_if_solo().unwrap());
        drop(b);
        assert!(a.withdraw_if_solo().unwrap());
        let mut c=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        assert!(c.poll_at(&snap(0),None,Attack::default(),t).unwrap().rival.is_none());
        drop(a);
        let mut returned=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        assert_eq!(returned.poll_at(&snap(0),None,Attack::default(),t).unwrap().rival.unwrap().id,c.id);
    }
    #[test]
    fn four_players_make_two_independent_pairs() {
        let db=Db::new(); let t=1000;
        let mut a=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        let mut b=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        a.poll_at(&snap(0),None,Attack::default(),t).unwrap();
        let mut c=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        assert!(c.poll_at(&snap(0),None,Attack::default(),t).unwrap().rival.is_none());
        let mut d=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        assert_eq!(d.poll_at(&snap(0),None,Attack::default(),t).unwrap().rival.unwrap().id,c.id);
        assert_eq!(b.poll_at(&snap(0),None,Attack::default(),t).unwrap().rival.unwrap().id,a.id);
    }
    #[test]
    fn stale_peers_are_removed_and_old_attacks_are_not_retargeted() {
        let db=Db::new(); let t=1000;
        let mut a=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        let b=MatchClient::connect_at(&db.0,&snap(0),t).unwrap();
        a.poll_at(&snap(0),None,Attack::default(),t).unwrap();
        let old=b.id;
        // Refresh A, then let B become stale.
        a.poll_at(&snap(0),Some(old),Attack::default(),t+STALE_MS-1).unwrap();
        assert!(a.poll_at(&snap(0),Some(old),Attack { lines:2, patterns:1 , ..Attack::default() },t+STALE_MS+1).unwrap().rival.is_none());
        let mut c=MatchClient::connect_at(&db.0,&snap(0),t+STALE_MS+2).unwrap();
        c.poll_at(&snap(0),None,Attack::default(),t+STALE_MS+2).unwrap();
        a.poll_at(&snap(0),Some(old),Attack { lines:2, patterns:1 , ..Attack::default() },t+STALE_MS+INTRO_MS+2).unwrap();
        let result=c.poll_at(&snap(0),Some(a.id),Attack::default(),t+STALE_MS+INTRO_MS+2).unwrap();
        assert_eq!(result.incoming,Attack::default());
        drop(b);
    }
}
