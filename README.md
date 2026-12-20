# Fail2Play

**v1.0.0 · Eleven-game SSH arcade suite**

An isolated SSH arcade honeypot with immediate-keypress terminal games and
one game per UTC day. No game, score, password or supplied command grants
real SSH access. Players may disconnect freely.

## Games

| Game | Dedicated README | Development branch |
|---|---|---|
| Block-Tarpit | [Falling-block puzzle, multiplayer, cascade specials and defensive bots](src/games/block_tarpit/README.md) | [games/block-tarpit](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/block-tarpit) |
| Rogue Access | [Original procedural roguelike](src/games/rogue_access/README.md) | [games/rogue-access](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/rogue-access) |
| The Counter | [Persistent shared crate puzzles](src/games/the_counter/README.md) | [games/the-counter](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/the-counter) |
| The Depths | [Shared dungeon, pets and inventory](src/games/the_depths/README.md) | [games/the-depths](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/the-depths) |
| NetHack | [Upstream isolated terminal adapter](src/games/nethack/README.md) | [games/nethack](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/nethack) |
| Packet Paddle | [Solo and multiplayer paddle game](src/games/packet_paddle/README.md) | [games/packet-paddle](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/packet-paddle) |
| Brute Force Bricks | [Brick-breaker, abilities and bosses](src/games/brute_force_bricks/README.md) | [games/brute-force-bricks](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/brute-force-bricks) |
| Packet Crossing | [36 traffic and water stages](src/games/packet_crossing/README.md) | [games/packet-crossing](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/packet-crossing) |
| Port Invaders | [30 waves and six bosses](src/games/port_invaders/README.md) | [games/port-invaders](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/port-invaders) |
| Brogue CE | [Upstream isolated terminal adapter](src/games/brogue_ce/README.md) | [games/brogue-ce](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/brogue-ce) |
| Angband | [Upstream isolated terminal adapter](src/games/angband/README.md) | [games/angband](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/angband) |

All eleven games are registered. The operator confirmed native startup and daily
rotation, and [RC3 CI](https://github.com/Unknown-Degenerate/Fail2Play/actions/runs/50544909584)
passed all 12 jobs, including the eleven container SSH game jobs. The
operator verified SQLite backups and unchanged high scores, Counter campaign
state and Depths world state after service restart. All game development
branches and dedicated documentation are retained.

The v1.0 software baseline is for controlled local/private installation.
Public exposure still requires the separate deployment
security and resource checks in [release review](docs/RELEASE-REVIEW.md).

## Low CPU usage

RC3 Docker benchmarks on a 22-logical-CPU host, with 32 simultaneous
bots per game for 60 seconds (six sequential workloads):

| Game | Average host CPU |
|---|---:|
| Block-Tarpit | 0.225% |
| The Counter | 0.313% |
| Packet Paddle | 0.307% |
| Brute Force Bricks | 0.354% |
| Packet Crossing | 0.131% |
| Port Invaders | 0.129% |

All 192 bot starts were active; zero worker errors. The busiest test used
under 0.36% of host CPU (3.54% of the configured CPU budget).
The actual container quota was 220000 / 100000 = 2.20 logical cores, or 10%.
These game-adapter measurements exclude SSH transport and production score
writes; see [benchmark scope and history](docs/BOT-BENCHMARK.md).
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

## Optional hardened deployment (private preview)

A separate [rootless profile](docs/ROOTLESS-DEPLOYMENT.md) uses dedicated
state, a rootless daemon, a host egress guard and loopback-only SSH.
The operator verified rootless runc startup, three native isolation probes,
all eleven UTC slots and SSH sessions, all three SQLite databases and decoy
key across recreation, remote-command/TCP-forwarding denial and controlled
IPv4 egress denial. Eight built-ins and NetHack verified single-key actions;
Brogue CE and Angband received startup/exit smoke tests only.
Six sequential 32-bot workloads including runtime helpers averaged **0.195%
host CPU**, with a highest workload average of **0.260%**, zero reported bot
errors and zero CPU-throttled periods. Internal bots do not simulate
concurrent SSH clients. See the [rootless validation report](docs/ROOTLESS-DEPLOYMENT.md#operator-validation-report).
Non-loopback IPv6 and second-device LAN ingress remain unverified; use
[the validation harness](docs/ROOTLESS-VALIDATION.md) before deployment.
[gVisor](docs/GVISOR-COMPATIBILITY.md) remains experimental and blocked by
an upstream rootless systemd-cgroup startup error. The normal deployment
is unchanged; the rootless runc profile is for controlled private use only.

## Deployment and documentation

- [Release review and integration gates](docs/RELEASE-REVIEW.md)
- [Roadmap and separate game development branches](docs/ROADMAP.md)
- [Key-only legitimate SSH](docs/SSH-KEYS-ONLY.md)
- [Three-failure IPv4 lab scenario](docs/SSH-THREE-FAILURES.md)
- [Rogue Access reference](docs/ROGUE-ACCESS.md)
- [Optional MIDI source and licensing](assets/SOUNDTRACK.md)

Default binding is localhost:2222. The empty-password visitor exists only in
the decoy. No legitimate credentials are collected or reused. Do not expose it publicly before completing the deployment checks; never
give it host credentials or mount unrelated host data.
Preserve the named data volume, keep IP-linked scores private, and back up
before schema changes. On an idle test service, use
`python3 scripts/verify-persistence.py --restart` to back up SQLite databases
and compare their contents after restart. Keep the backups private.
No game outcome grants real access.

**Carousel update:** slot 7 is Brogue CE; slot 10 is Brute Force Bricks.
Angband uses explicit private session directories; RC3 native SSH tests passed.
