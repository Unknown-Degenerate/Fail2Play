# Fail2Play

**v1.0.0-rc.3 · eleven-game release candidate — not yet stable**

An isolated SSH arcade honeypot with immediate-keypress terminal games and
one game per UTC day. No game, score, password or supplied command grants
real SSH access. Players may disconnect freely.

## Games

| Game | Dedicated README |
|---|---|
| Block-Tarpit | [Falling-block puzzle, multiplayer, cascade specials and defensive bots](src/games/block_tarpit/README.md) |
| Rogue Access | [Original procedural roguelike](src/games/rogue_access/README.md) |
| The Counter | [Persistent shared crate puzzles](src/games/the_counter/README.md) |
| The Depths | [Shared dungeon, pets and inventory](src/games/the_depths/README.md) |
| NetHack | [Upstream isolated terminal adapter](src/games/nethack/README.md) |
| Packet Paddle | [Solo and multiplayer paddle game](src/games/packet_paddle/README.md) |
| Brute Force Bricks | [Brick-breaker, abilities and bosses](src/games/brute_force_bricks/README.md) |
| Packet Crossing | [36 traffic and water stages](src/games/packet_crossing/README.md) |
| Port Invaders | [30 waves and six bosses](src/games/port_invaders/README.md) |
| Brogue CE | [Upstream isolated terminal adapter preview](src/games/brogue_ce/README.md) |
| Angband | [Upstream isolated terminal adapter preview](src/games/angband/README.md) |

The full roster is registered in this integration candidate. The operator confirmed Brogue CE, Angband and rotation work;
full live SSH and deployment gates remain pending; do not use this preview as a public
production deployment yet. Each game's development branch and documentation
are retained. See [release review](docs/RELEASE-REVIEW.md).

## Low CPU usage

Historical v0.14.0 operator measurements, on a 22-logical-CPU host with
32 simultaneous benchmark bots per game:

| Game | Average host CPU |
|---|---:|
| Block-Tarpit | 0.31% |
| The Counter | 0.37% |
| Packet Paddle | 0.37% |
| Brute Force Bricks | 0.19% |

All 28 historical benchmark reports completed without worker errors. These
exclude SSH transport and production high-score writes and do not establish
the performance of every game in the eleven-game candidate.
The single container shares a hard quota of 10% of online logical CPUs when
started with start.sh (0.10 CPU by default for direct Compose starts).
Keep the memory and PID limits; do not multiply the quota across replicas.

## Play and test

```sh
cargo test --locked
cargo build --release --locked
target/release/fail2play --game block-tarpit
target/release/fail2play --today
python3 tests/test_carousel.py
./start.sh
ssh -tt -p 2222 visitor@127.0.0.1
./highscores.sh
```

The carousel uses UTC dates and selects once per login. Local --game overrides
the schedule; remote arguments are ignored. For a dedicated SSH test put one
game ID in rotation.conf, rebuild, and restore the full roster afterwards.
Use an actual PTY; native text prompts may require confirmation, while normal
game actions do not require Enter.

## Block-Tarpit

The 10×20 internal well has 16 visible rows. The 2,000-row fictional milestone
does not terminate the game. Four-or-more-row clears enable recursive gravity;
special garbage for more than four rows matches the cleared height, while
only exact quads advance the four-quad cycle. After 15 seconds of solo play per visitor, automatic human matchmaking begins.
Multiplayer, local bot duels,
and escalating superhuman-play protection are available. Survivor is a
separate three-ply local test pilot; Divine Smite uses a victory-focused
variant. The calibrated final opponent won 40/40 duels across eight seeds,
with a measured projected average of 1.99% of one logical CPU for its
game-processing workload (not the full SSH service).

```sh
FAIL2PLAY_BOT_DUEL="hunter seer" BOT_KEY_MS=45 target/release/fail2play --game block-tarpit
BOT_SEED=17 FAIL2PLAY_SURVIVOR_TEST=1 target/release/fail2play --game block-tarpit
```

[Bot lab, endurance reports and Divine Smite CPU calibration](docs/BLOCK-TARPIT-BOT-LAB.md) ·
[Garbage formations](docs/GARBAGE-FORMATIONS.md) ·
[Rollback netcode considerations](docs/BLOCK-TARPIT-NETCODE.md) ·
[CPU benchmarking](docs/BOT-BENCHMARK.md)

## Packet Paddle

Play against AI immediately; each visitor becomes eligible for human
matchmaking after 30 seconds. Completed practice rounds restart automatically;
a fresh shared match begins when both eligible players are paired. A human
duel ends on victory, defeat or disconnection.

## Deployment and documentation

- [Release review and integration gates](docs/RELEASE-REVIEW.md)
- [Minecraft host, dual-stack decoy and private management SSH](docs/MINECRAFT-HOST-DEPLOYMENT.md)
- [Roadmap and separate game development branches](docs/ROADMAP.md)
- [Key-only legitimate SSH](docs/SSH-KEYS-ONLY.md)
- [Three-failure IPv4 lab scenario](docs/SSH-THREE-FAILURES.md)
- [Rogue Access reference](docs/ROGUE-ACCESS.md)
- [Optional MIDI source and licensing](assets/SOUNDTRACK.md)

Default binding is localhost:2222. The empty-password visitor exists only in
the decoy. No legitimate credentials are collected or reused. Never expose
the unvalidated preview, give it host credentials, or mount Minecraft data.
Preserve the named data volume, keep IP-linked scores private, and back up
before schema changes. No game outcome grants real access.

**Carousel update:** slot 7 is Brogue CE; slot 10 is Brute Force Bricks.
Angband uses explicit private session directories. Native startup retest is pending.
