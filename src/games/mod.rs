//! Compile-time allowlist of installed game adapters.
mod block_tarpit;
mod rogue_access;
mod the_counter;
mod the_depths;
mod nethack;
mod packet_paddle;
mod brute_force_bricks;
mod packet_crossing;
mod port_invaders;
mod brogue_ce;
mod angband;
#[cfg(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64")))]
mod external;

use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameId {
    BlockTarpit,
    RogueAccess,
    TheCounter,
    TheDepths,
    NetHack,
    PacketPaddle,
    BruteForceBricks,
    PacketCrossing,
    PortInvaders,
    BrogueCe,
    Angband,
}
impl GameId {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "block-tarpit" => Some(Self::BlockTarpit),
            "rogue-access" => Some(Self::RogueAccess),
            "the-counter" => Some(Self::TheCounter),
            "the-depths" => Some(Self::TheDepths),
            "nethack" => Some(Self::NetHack),
            "packet-paddle" => Some(Self::PacketPaddle),
            "brute-force-bricks" => Some(Self::BruteForceBricks),
            "packet-crossing" => Some(Self::PacketCrossing),
            "port-invaders" => Some(Self::PortInvaders),
            "brogue-ce" => Some(Self::BrogueCe),
            "angband" => Some(Self::Angband),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::BlockTarpit => "block-tarpit",
            Self::RogueAccess => "rogue-access",
            Self::TheCounter => "the-counter",
            Self::TheDepths => "the-depths",
            Self::NetHack => "nethack",
            Self::PacketPaddle => "packet-paddle",
            Self::BruteForceBricks => "brute-force-bricks",
            Self::PacketCrossing => "packet-crossing",
            Self::PortInvaders => "port-invaders",
            Self::BrogueCe => "brogue-ce",
            Self::Angband => "angband",
        }
    }
}

pub fn launch(game: GameId) -> io::Result<()> {
    // Direct function call. Never run a user-supplied command or executable.
    match game {
        GameId::BlockTarpit => block_tarpit::launch(),
        GameId::RogueAccess => rogue_access::launch(),
        GameId::TheCounter => the_counter::launch(),
        GameId::TheDepths => the_depths::launch(),
        GameId::NetHack => nethack::launch(),
        GameId::PacketPaddle => packet_paddle::launch(),
        GameId::BruteForceBricks => brute_force_bricks::launch(),
        GameId::PacketCrossing => packet_crossing::launch(),
        GameId::PortInvaders => port_invaders::launch(),
        GameId::BrogueCe => brogue_ce::launch(),
        GameId::Angband => angband::launch(),
    }
}

pub fn benchmark_session(game:GameId,path:&std::path::Path,pilot:&mut crate::benchmark::Pilot,out:&mut crate::benchmark::Output)->io::Result<()> {
    match game{
        GameId::BlockTarpit=>block_tarpit::benchmark(path,pilot,out),
        GameId::TheCounter=>the_counter::benchmark(path,pilot,out),
        GameId::PacketPaddle=>packet_paddle::benchmark(path,pilot,out),
        GameId::BruteForceBricks=>brute_force_bricks::benchmark(pilot,out),
        GameId::PacketCrossing=>packet_crossing::benchmark(pilot,out),
        GameId::PortInvaders=>port_invaders::benchmark(pilot,out),
        _=>Err(io::Error::new(io::ErrorKind::InvalidInput,"not a load-test game")),
    }
}
