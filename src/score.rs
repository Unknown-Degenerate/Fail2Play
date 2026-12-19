//! Parameterized per-game records; legacy high_score is intentionally unchanged.
use crate::games::GameId;
use rusqlite::{params, Connection, TransactionBehavior};
use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;

const UPSERT: &str = "INSERT INTO game_high_score(game_id,source_ip,score,depth,duration_seconds,outcome,updated_at) VALUES(?1,?2,?3,?4,?5,?6,unixepoch()) ON CONFLICT(game_id,source_ip) DO UPDATE SET score=excluded.score,depth=excluded.depth,duration_seconds=excluded.duration_seconds,outcome=excluded.outcome,updated_at=excluded.updated_at WHERE (excluded.score,excluded.depth,excluded.duration_seconds)>=(game_high_score.score,game_high_score.depth,game_high_score.duration_seconds)";
const PRUNE: &str = "DELETE FROM game_high_score WHERE game_id=?1 AND source_ip IN (SELECT source_ip FROM game_high_score WHERE game_id=?1 ORDER BY score DESC,depth DESC,duration_seconds DESC,updated_at DESC,source_ip LIMIT -1 OFFSET 10000)";

#[derive(Clone, Copy)]
pub enum Outcome { Playing, Dead, Cleared, Quit, Disconnect, OutputError }
impl Outcome {
    pub fn label(self)->&'static str {
        match self {Self::Playing=>"playing",Self::Dead=>"dead",Self::Cleared=>"cleared",
            Self::Quit=>"quit",Self::Disconnect=>"disconnect",Self::OutputError=>"output_error"}
    }
}
pub struct Recorder { game:GameId, ip:IpAddr, path:PathBuf }
impl Recorder {
    pub fn from_session(game:GameId)->Option<Self> {
        let conn=std::env::var("SSH_CONNECTION").ok()?;
        let ip=conn.split_whitespace().next()?.parse().ok()?;
        let path=PathBuf::from(std::env::var_os("TARPIT_SCORE_DB")?);
        Some(Self{game,ip,path})
    }
    pub fn save(&self,score:u64,depth:u16,seconds:u64,outcome:Outcome)->rusqlite::Result<()> {
        let mut conn=Connection::open(&self.path)?;
        conn.busy_timeout(Duration::from_secs(2))?;
        let tx=conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let score=score.min(i64::MAX as u64) as i64;
        let seconds=seconds.min(i64::MAX as u64) as i64;
        tx.execute(UPSERT,params![self.game.id(),self.ip.to_string(),score,depth,seconds,outcome.label()])?;
        tx.execute(PRUNE,[self.game.id()])?;
        tx.commit()
    }
}
