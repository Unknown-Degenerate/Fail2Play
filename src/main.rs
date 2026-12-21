//! Fail2Play: select an installed game once at session start.
mod games;
mod rotation;
mod terminal;
mod score;
mod benchmark;

use std::io;
use std::time::SystemTime;

fn main() -> io::Result<()> {
    #[cfg(windows)]
    if std::env::var_os("SSH_CONNECTION").is_some() {
        return Err(io::Error::new(io::ErrorKind::Unsupported,
            "NT port is local-only until confinement and transport are verified"));
    }
    // This schedule is embedded at build time, is not provided by SSH clients,
    // and cannot name a filesystem path or an arbitrary command.
    #[cfg(windows)]
    let schedule_text = include_str!("../rotation.nt.conf");
    #[cfg(not(windows))]
    let schedule_text = include_str!("../rotation.conf");
    let schedule = rotation::parse_schedule(schedule_text)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let args:Vec<_>=std::env::args().skip(1).collect();
    let diagnostic=matches!(args.as_slice(),[flag,_] if flag=="--today-at")
        && std::env::var_os("SSH_CONNECTION").is_none();
    let unix_seconds=if diagnostic{
        args[1].parse::<u64>().map_err(|_|io::Error::new(io::ErrorKind::InvalidInput,"expected nonnegative Unix seconds"))?
    }else{
        SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(io::Error::other)?.as_secs()
    };
    let game = rotation::select_daily(&schedule, unix_seconds)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "empty game schedule"))?;
    // Direct local invocation supports an allowlisted override for development.
    // The SSH ForceCommand wrapper never passes any user-supplied arguments.
    if args.first().is_some_and(|s|s=="--benchmark"){return benchmark::command(&args[1..]);}
    let game=match args.as_slice() {
        []=>game,
        [flag,id] if flag=="--game"=>games::GameId::from_id(id)
            .ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"unknown game ID"))?,
        [flag,_] if flag=="--today-at" && diagnostic=>{println!("{}",game.id());return Ok(());},
        [flag] if flag=="--today"=>{println!("{}",game.id());return Ok(());},
        _=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"usage: fail2play [--today | --today-at UNIX_SECONDS | --game ID | --benchmark ID|all --bots N --seconds S --report-dir PATH]")),
    };
    // No re-selection within a live session, even across midnight.
    if game != games::GameId::BlockTarpit {
        println!("Fail2Play: today's game is {}", game.id());
    }
    games::launch(game)
}
