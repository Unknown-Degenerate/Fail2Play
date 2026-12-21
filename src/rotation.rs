//! UTC daily round robin, with one stable selection per login.
//! The schedule contains only registered, compiled-in game IDs.
use crate::games::GameId;
const DAY: u64 = 86_400;
const MAX_GAMES: usize = 128;

pub fn parse_schedule(text: &str) -> Result<Vec<GameId>, String> {
    let mut games = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let id = line.split('#').next().unwrap_or("").trim();
        if id.is_empty() { continue; }
        let game = GameId::from_id(id)
            .ok_or_else(|| format!("unavailable game on schedule line {}", i+1))?;
        if games.contains(&game) {
            return Err(format!("duplicate game on schedule line {}", i+1));
        }
        if games.len() == MAX_GAMES { return Err("too many scheduled games".into()); }
        games.push(game);
    }
    if games.is_empty() { return Err("no games configured".into()); }
    Ok(games)
}

/// Slot 0 begins 1970-01-01 00:00 UTC; each UTC date advances one slot.
/// Generic to permit tests of rotation with more than one future game.
pub fn select_daily<T: Copy>(schedule: &[T], unix_seconds: u64) -> Option<T> {
    if schedule.is_empty() { return None; }
    let utc_day = unix_seconds / DAY;
    schedule.get((utc_day % schedule.len() as u64) as usize).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycles_each_utc_midnight() {
        let slots = ["a", "b", "c"];
        assert_eq!(select_daily(&slots, 0), Some("a"));
        assert_eq!(select_daily(&slots, DAY-1), Some("a"));
        assert_eq!(select_daily(&slots, DAY), Some("b"));
        assert_eq!(select_daily(&slots, 2*DAY-1), Some("b"));
        assert_eq!(select_daily(&slots, 2*DAY), Some("c"));
        assert_eq!(select_daily(&slots, 3*DAY), Some("a"));
        assert_eq!(select_daily(&slots, 300*DAY+5), Some("a"));
    }
    #[test]
    fn current_catalog_validated() {
        let games=parse_schedule(include_str!("../rotation.conf")).unwrap();
        assert!(games.iter().all(|g| GameId::from_id(g.id())==Some(*g)));
        let roster=parse_schedule("block-tarpit\nrogue-access").unwrap();
        assert_eq!(select_daily(&roster,DAY-1),Some(GameId::BlockTarpit));
        assert_eq!(select_daily(&roster,DAY),Some(GameId::RogueAccess));
        assert_eq!(select_daily(&roster,2*DAY),Some(GameId::BlockTarpit));
        let three=parse_schedule("block-tarpit\nrogue-access\nthe-counter").unwrap();
        assert_eq!(select_daily(&three,2*DAY),Some(GameId::TheCounter));
        assert_eq!(select_daily(&three,3*DAY),Some(GameId::BlockTarpit));
        let four=parse_schedule("block-tarpit\nrogue-access\nthe-counter\nthe-depths").unwrap();
        assert_eq!(select_daily(&four,3*DAY),Some(GameId::TheDepths));
        assert_eq!(select_daily(&four,4*DAY),Some(GameId::BlockTarpit));
        let five=parse_schedule("block-tarpit\nrogue-access\nthe-counter\nthe-depths\nnethack").unwrap();
        assert_eq!(select_daily(&five,4*DAY),Some(GameId::NetHack));
        assert_eq!(select_daily(&five,5*DAY),Some(GameId::BlockTarpit));
        let six=parse_schedule("block-tarpit\nrogue-access\nthe-counter\nthe-depths\nnethack\npacket-paddle").unwrap();
        assert_eq!(select_daily(&six,5*DAY),Some(GameId::PacketPaddle));
        assert_eq!(select_daily(&six,6*DAY),Some(GameId::BlockTarpit));
        let seven=parse_schedule("block-tarpit\nrogue-access\nthe-counter\nthe-depths\nnethack\npacket-paddle\nbrute-force-bricks").unwrap();
        assert_eq!(select_daily(&seven,6*DAY),Some(GameId::BruteForceBricks));
        assert_eq!(select_daily(&seven,7*DAY),Some(GameId::BlockTarpit));
        let eight=parse_schedule("block-tarpit\nrogue-access\nthe-counter\nthe-depths\nnethack\npacket-paddle\nbrute-force-bricks\npacket-crossing").unwrap();
        assert_eq!(select_daily(&eight,7*DAY),Some(GameId::PacketCrossing));
        assert_eq!(select_daily(&eight,8*DAY),Some(GameId::BlockTarpit));
        let nine=parse_schedule("block-tarpit\nrogue-access\nthe-counter\nthe-depths\nnethack\npacket-paddle\nbrute-force-bricks\npacket-crossing\nport-invaders").unwrap();
        assert_eq!(select_daily(&nine,8*DAY),Some(GameId::PortInvaders));
        assert_eq!(select_daily(&nine,9*DAY),Some(GameId::BlockTarpit));
    }
    #[test]
    fn eleven_game_cycle_and_boundaries(){
        let roster=parse_schedule("block-tarpit\nrogue-access\nthe-counter\nthe-depths\nnethack\npacket-paddle\nbrogue-ce\npacket-crossing\nport-invaders\nbrute-force-bricks\nangband").unwrap();
        assert_eq!(roster.len(),11);
        for day in 0..44u64{
            let expected=roster[day as usize%11];
            for second in [0,1,DAY/2,DAY-1]{assert_eq!(select_daily(&roster,day*DAY+second),Some(expected));}
        }
    }
    #[test]
    fn nt_schedule_excludes_unported_native_engines(){
        let nt=parse_schedule(include_str!("../rotation.nt.conf")).unwrap();
        let linux=parse_schedule(include_str!("../rotation.conf")).unwrap();
        let expected:Vec<_>=linux.into_iter().filter(|g|
            !matches!(g,GameId::NetHack|GameId::BrogueCe|GameId::Angband)).collect();
        assert_eq!(nt,expected);
        assert_eq!(nt.len(),8);
        for day in 0..16u64 {
            assert_eq!(select_daily(&nt,day*DAY),Some(nt[(day%8) as usize]));
        }
    }
    #[test]
    fn single_game_test_schedule_is_fixed_across_days() {
        let roster=parse_schedule("block-tarpit\n# rogue-access").unwrap();
        for day in 0..365 {
            assert_eq!(select_daily(&roster,day*DAY),Some(GameId::BlockTarpit));
        }
    }
    #[test]
    fn rejects_unknown_and_duplicate_ids() {
        for schedule in ["", "#comment", "uninstalled-game", "block-tarpit\nblock-tarpit",
                         "block-tarpit\n/bin/sh", "block-tarpit; echo X"] {
            assert!(parse_schedule(schedule).is_err());
        }
        assert!(parse_schedule("# comment\n block-tarpit # comment\n").is_ok());
        assert_eq!(select_daily::<u8>(&[], DAY), None);
    }
}
