# Brute Force Bricks — v0.14.0 preview

Original Rust terminal brick-breaking game. Inspired by the supplied arcade
prototype's mechanics; no external code, commercial layouts or artwork.

## Play

```sh
cargo build --release --locked
target/release/fail2play --game brute-force-bricks
```

The compact 60 × 18 arena fits an 80 × 24 SSH terminal, with 12 five-cell
brick columns and six rows. The physics runs at approximately 30 Hz using
four collision substeps, aspect-aware angled rebounds, and increasing ball
speed. Twenty-four original layouts plus a boss cycle indefinitely with mirrored layouts and
increasing armor (up to three HP). Speed increases through stage 13; the
30-minute session limit bounds endless play. Steel never needs to be cleared.

| Key | Action |
| --- | --- |
| A/H/4/←, D/L/6/→ | Move left/right; brief continuation on a tap |
| Space / ↑ | Serve |
| G | Toggle continuous glide |
| S / ↓ | Stop movement |
| C | Spend one charge, firing a centered pulse after one second |
| F | Fire twin lasers (one ammo, short cooldown) |
| P | Pause/resume |
| Q / Ctrl-C | Quit |

The paddle is 10 cells wide (16 while widened). Three initial lives, five
maximum. Missing the last active ball consumes a life. Serve after a miss
or stage advance. Compatible terminals display colored bricks and balls;
TERM=dumb and noninteractive output use ASCII.

| Item | Effect |
| --- | --- |
| # / 2 / 3 | One-, two-, or three-hit bricks |
| X | Indestructible steel |
| W | Wider paddle for about 15 active seconds |
| S | Slower balls for about 10 active seconds |
| M | Split a ball into three (at most six active balls) |
| + | Extra life, maximum five |
| C | Two charge pulses (maximum six) |
| L | Six twin laser volleys (maximum 24) |

Destroyed bricks have a 14% seeded chance of spawning one of six power-ups.
Catch falling items; at most 12 can exist. Paddle rebounds reset the
consecutive-hit combo; the bonus grows by two points per hit up to 20.
A life loss or stage change clears temporary effects.

A charge does three damage to the first obstacle on its vertical path
after 30 active ticks; a twin laser volley does one damage per beam. Steel
blocks shots. Charge and laser ammo are bounded and reset on a life/stage
change (boss serves grant a fresh allocation).

## Stage 25 — Checksum Sentinel

An original moving enemy spans two rows, alternates a closed shield with
an exposed core, and launches visible interference packets. Its 18-HP
core (increasing on later cycles) accepts ball, laser and charge damage
only while open. A packet that strikes the paddle costs one life; surviving
or missing a ball does not restore boss HP. Each boss serve grants two
charges and six laser volleys. Destroy the core to advance into the next
mirrored, tougher campaign. Boss hits earn 100 points per HP removed.
No external levels, character art or boss geometry are copied.

## Scoring and session safety

10 points per damage hit plus the combo bonus, 40 per destroyed brick,
100 per caught power-up, and 250 × stage for clearing a stage. The existing
per-game score database and prior records are retained. Because physics and
scoring changed, old and new scores are not directly comparable. Solo only;
no persistent in-progress saves. Idle recognized input for 300 seconds
or a 30-minute total session closes the connection; quitting/disconnecting
normally is always possible. No actual access is granted, and no bans or
authentication changes are made. Existing shared CPU and container limits
remain unchanged.

## Validation

```sh
cargo test --locked
cargo build --release --locked
python3 tests/test_brute_force_bricks_pty.py --complete
python3 tests/test_live_keypress.py
python3 tests/test_game_scores.py
```

For real SSH, pin `brute-force-bricks` in rotation.conf on an isolated test
deployment, run `./start.sh`, then run the PTY test with
`--ssh --complete`. Inspect scores with `./highscores.sh brute-force-bricks`.

- [x] Bounded physics, armor/steel, combo, multiball/life cap, glide/stop,
  pause, distinct layouts, stage advancement and legal first-stage clear
  in Rust tests.
- [x] 109 Rust tests, release build, local PTY controls, actual damage,
  complete three-life defeat, terminal restoration, disconnect and score
  persistence; legacy records preserved.
- [x] 24 distinct original layouts, shield and weapon interaction tests,
  boss projectile/life handling, and a legal-input boss defeat in simulation.
- [ ] Complete 25-stage campaign and a sustained human boss playthrough.
- [ ] Human balance and terminal variation.
- [ ] Docker SSH and collective CPU/memory/PID measurement.
- [ ] Stable integration.

Fixed compact arena instead of the prototype's 60 × 24 field to fit standard
terminals. Timing may slow under CPU contention. Endless later stages reuse
the 24 original patterns and boss; difficulty is deliberately capped.

See [local bot benchmarks](../../../docs/BOT-BENCHMARK.md) for CPU measurement.
