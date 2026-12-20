# Packet Crossing

Original Rust traffic- and water-avoidance game for Fail2Play.
No third-party level layouts, artwork, audio or engine code are used.
See the [project license](../../../LICENSE).

## Campaign

Guide your packet (@) through 36 original 33 × 15 crossings, grouped into
six chapters of six stages. Every stage has a generated gate position,
lane timing and obstacle arrangement.

| Stages | Chapter | New challenge |
|---|---|---|
| 1–6 | Transit | Alternating road lanes; increasing speed and vehicle length |
| 7–12 | Canals | Moving rafts and water; learn to account for drift |
| 13–18 | Interchange | Mixed road and water, long/short vehicle convoys, divider openings |
| 19–24 | Tidal Locks | Extended water routes, currents that move and pause, narrower routes |
| 25–30 | Freight | Faster mixed traffic, narrow openings, irregular vehicle spacing |
| 31–36 | Floodgate | Combined hazards, tight openings and a single-cell destination |

The start row, middle relay (=), and destination row are safe. The gate (G)
is three cells wide in the first five chapters and one cell in the last.
Traffic (< and >) is deadly on contact, including when it moves into a
stationary packet. On water (~), land on a raft ([ travels left, ] travels
right). Rafts carry the packet with them, even when no key is pressed.
Landing in unsupported water or being carried off either edge costs a life.
The sides do not wrap the player. Some lanes move in bursts with brief
pauses; look at their timing before crossing. Walls (#) block movement,
and the gaps (.) in dividers allow passage.

Three lives; reach the relay to respawn there for the remainder of that
stage, otherwise respawn at the start. Gain 10 points per newly reached
northern row in a stage (no points for repeating progress after a death).
Each delivery awards 100 + 50 × stage points and advances automatically.
36 deliveries finish the challenge; zero lives ends it. Neither outcome
grants actual access. The scoring formula is unchanged; the longer, harder
campaign permits higher scores. Existing score records remain intact.

## Controls

| Key | Action |
|---|---|
| W / K / Up / 8 | Move up |
| S / J / Down / 2 | Move down |
| A / H / Left / 4 | Move left |
| D / L / Right / 6 | Move right |
| Space / . / 5 | Wait |
| Q / Ctrl-C | Exit |

No Enter required. The simulation advances every 100 ms whether or not
movement is requested. A frame accepts at most one movement, with limited
input processing. CSI and SS3 arrows/keypad sequences are supported.
A session lasts at most 30 minutes or five minutes without actions.
Each session has its own lanes and progress. The existing SQLite
score table uses `packet-crossing` as game ID and delivered packets as depth.

## Play, test and watch

```sh
cargo test --locked
cargo build --release --locked
target/release/fail2play --game packet-crossing
python3 tests/test_packet_crossing_pty.py
python3 tests/test_live_keypress.py
python3 tests/test_bot_benchmark.py
# Optional extended test (512 campaigns)
cargo test --release --locked extended_campaign_stress -- --ignored
```

The load-test bot uses time-expanded search with a fixed search budget across the
same transitions as a player, including raft displacement and divider
collisions. No score writes, SSH transport or production room sharing.

```sh
target/release/fail2play --benchmark packet-crossing --bots 32 --seconds 60
```

For SSH testing, follow the [disposable session setup](../../../docs/DISPOSABLE-SESSION-SETUP.md).

## Validation and limitations

- Implemented: 36-stage generated campaign, six chapter layouts,
  road/convoy hazards, water support and drift, pulsed lanes, dividers,
  checkpoints, score persistence, immediate controls and local bots.
- Automated coverage: chapter terrain, gap bounds, collisions before and
  after movement, drowning, edge drift, pulsed currents, impenetrable
  dividers, checkpoint and scoring behavior, seeded full campaigns and
  PTY input/score persistence. See tests for reproducible seeds.
- No multiplayer or persistent campaign saves by design.
- Terminal output designed for 80 × 24; very small terminals may scroll.
