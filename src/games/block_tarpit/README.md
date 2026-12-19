# Block-Tarpit — enhanced cascade preview

An original falling-block terminal game in Fail2Play. Play on a 10 × 20
well (16 visible rows plus four hidden rows) with the seven tetrominoes, next-piece preview, piece statistics, score,
and row counter. The displayed milestone is **2000 rows for release**.
The row counter continues past 2000 with no automatic completion or time
limit. Play ends only on game over, voluntary exit, disconnect or failed
output; gameplay never grants a host shell.

## Playfield and vanish zone

The four topmost rows are a hidden buffer. The engine retains all 200
cells, but displays only the bottom 160 in both local and rival wells.

```text
            10 columns
         +----------+
Hidden   |..........|  row 0
(4 rows) |..........|  row 1
         |..........|  row 2
         |..........|  row 3
         +----------+  visible ceiling
Visible  |          |  row 4
(16 rows)|   ...    |
         |          |  row 19
         +----------+
```

Internal indices run from zero at the top to 19 at the bottom. New pieces
appear with their lowest cells on row 4. Their upper cells may remain hidden
until gravity brings them into view. Hidden cells participate in collision,
row clearing, upward garbage shifts and the settled-row count used for
formation 10. A partial lock in the buffer retains the blocks; clearing
lower rows can bring them back into view. A blocked spawn, a lock entirely
inside the buffer, or garbage overflow past row 0 ends the game. The hidden
rows are not discarded or shown in the opponent's terminal view.

For background on the general concept, see
[TetrisWiki — Playfield](https://tetris.wiki/Playfield#Vanish_zone).

The first and every subsequent gameplay frame begins with `ACCESS VERIFICATION`
in solo play, during the challenger introduction, and during duels.
The opening screen and recurring header do not display the project or game name.

## Controls

| Key | Action |
| --- | --- |
| A / D | Move left / right |
| W | Rotate clockwise |
| Z | Rotate counterclockwise |
| S | Soft drop |
| X | Hard drop |
| Q / Ctrl-C | End the session |

Every action uses a single keypress, without Enter. Gravity advances
independently every 850 ms. Interactive terminals render colored blocks;
non-PTY streams use plain ASCII. See the
[shared terminal implementation](../../terminal.rs).

## Play

From the Fail2Play repository root:

```sh
cargo run --release -- --game block-tarpit
```

The dedicated Block-Tarpit branch can pin `rotation.conf` to Block-Tarpit
for testing. Rebuild/recreate the isolated SSH service and verify the active
title before connecting:

```sh
./start.sh
docker compose exec -T fail2play /usr/local/bin/fail2play --today
ssh -tt -p 2222 visitor@127.0.0.1
```

Open a second independent SSH terminal to test a duel. To return to daily
rotation, uncomment the validated game IDs in `rotation.conf` and rebuild using
`./start.sh`. An operator can
test the standalone game directly in a running container regardless of the
daily schedule:

```sh
docker compose exec -u visitor fail2play /usr/local/bin/fail2play --game block-tarpit
```

## Multiplayer: ADH-D-DoS

**ADH-D-DoS** means "a denial of service aimed at the other well." It is
an in-game garbage mechanic, not a network denial-of-service attack.

Each new session plays solo for at least 15 seconds before entering human
matchmaking or local defense. Once two eligible unpaired players match,
both games pause for two seconds and
display **A new challenger has arrived** with alternating highlighted
frames. The second well then displays the rival's board. A disconnected
or defeated rival returns the remaining player to solo play. Additional
unpaired players can form independent matches.

| Lines cleared with one piece | Attack |
| ---: | --- |
| 0–1 | None |
| 2 | One garbage row |
| 3 | Two garbage rows |
| Exactly 4 (first three in cycle) | Three ordinary garbage rows |
| Exactly 4 (fourth in cycle) | One original special formation |
| 5–20 | One special formation with exactly as many rows as cleared |

Only exactly four total cleared rows advance the quad cycle. A larger
cascade always sends an exact-height special and neither advances nor resets
that counter. Solo clears do not count. Each duel has an independent cycle.

### Quad-triggered cascade

A direct clear of at least four rows activates recursive gravity for that
lock. Surviving connected fragments of each original piece settle as
rigid groups; unrelated blocks do not fuse. Cleared cells sever bonds.
Garbage row segments remain connected across their solid cells. Gravity
also includes the hidden four rows. Any additional complete rows clear
and settle again until stable. One-to-three-row clears retain ordinary
row-shift gravity. Every cleared row scores and counts toward the release
challenge; the entire chain generates one attack based on its total rows.

Ordinary garbage rows have a single randomly positioned hole. Garbage rises
from the bottom and can cause a top-out. The receiving game chooses a
special formation based on its actual settled board after pending
ordinary rows have been added.

| Occupied settled rows on the receiver | Eligible formations |
| ---: | --- |
| 0 | 1–9 |
| 1–2 | 1–10 |
| 3 or more | 1–9 |

The active piece is excluded from the occupied-row count. The last received
special formation motif is excluded even if otherwise eligible; no identical
special layout can be received twice in succession in one game, including
when multiple special attacks arrive together or ordinary rows arrive in
between. Formation 10 is one possible random selection, not a guaranteed
attack. Eligibility is checked again before each incoming special attack.
A cascade repeats or truncates the selected motif to its exact cleared
height; formation 10 additionally requires at least eight cascade rows.
A bounded transaction queues exact cascade heights separately from ordinary
and legacy four-quad attacks. Existing match registries migrate in place;
restart all game instances together. High-score storage is unchanged.

## Bots and superhuman-play protection

Block-Tarpit can summon progressively stronger defensive opponents when
superhuman play is detected. The defensive challenge consists of up to
five bot waves and a final master opponent. Each opponent plays a separate
well under the ordinary movement, scoring and garbage rules. Existing
human duels take precedence and are never interrupted by defensive bots.

The session displays defensive warnings and returns to ordinary gameplay
after the challenge. Players can quit at any time. This protection is a
game mechanic, not proof of cheating, a ban or an authentication decision.

Operators can also watch independent bot-versus-bot exhibitions and run
local CPU load tests; see the commands below.
For potential multiplayer latency improvements, see the
[rollback netcode assessment](../../../docs/BLOCK-TARPIT-NETCODE.md).

## Quad-clear garbage formations

Ten columns; `#` is a garbage block, `.` is empty. Rows are shown in
final top-to-bottom order. These are the supplied ten-bit masks; the game
preserves their gaps exactly, including unsupported cells.

### 1. Formation 1

```text
#.#.#.#.#.
.#.#.#.#.#
```

### 2. Formation 2

```text
..#....#..
.#.####.#.
#...##...#
```

### 3. Formation 3

```text
....##....
..##..##..
##..##..##
```

### 4. Formation 4

```text
..######..
.##.##.##.
.########.
..#.##.#..
```

### 5. Formation 5

```text
###....###
#.#.##.#.#
###....###
```

### 6. Formation 6

```text
#........#
.########.
.########.
#.#.##.#.#
```

### 7. Formation 7

```text
..#....#..
.###..###.
##.####.##
```

### 8. Formation 8

```text
#........#
##..##..##
#.######.#
```

### 9. Formation 9

```text
.########.
.########.
#.#.#.#.#.
```

### 10. Formation 10

```text
#.........
#.........
#.........
#.........
#.........
#.........
#.........
.#.#.#.#.#
```

Formation 10 adds eight rows and is eligible only when the receiver has
exactly one or two occupied settled rows at delivery time. The most recently
received special formation is always excluded from the next special selection.

The diagrams match the supplied masks in [garbage.rs](garbage.rs).

## Scoring

| Event | Solo | Duel |
| --- | ---: | ---: |
| Piece placed | 5 | 10 |
| Line cleared | 100 | 200 |

Only events occurring during an active duel receive double points. Actual
line counts toward the challenge are not doubled. High scores are persisted
per game; operators can view them using `./highscores.sh block-tarpit`
from the repository root. See the [project README](../../../README.md)
for retention, privacy and migration details.

### Upgrade from v0.7.3

Rebuild/recreate the container using `./start.sh`. The ephemeral match
registry under /run now stores 200-cell snapshots rather than 160-cell
snapshots. Existing sessions end during recreation. Keep the high-score
volume: do not use `docker compose down -v`. If using a custom local
match database, use a fresh database path with the new build. Historic
scores remain available, but the hidden buffer changes gameplay difficulty.

## Validation status

- [x] Automated checks for defensive waves, master opponent, warning display,
  real-duel precedence and legal opponent movement.
- [x] Rust tests: 200-cell hidden-buffer behavior, scoring, special
  formations, actual local garbage exchange, two/four-player registry.
- [x] Local defensive session and clean exit verified.
- [ ] Complete real SSH defensive escalation and master play; evaluate
  balance and fairness for human players.
- [ ] Real SSH matchmaking with two, three and four players, top-outs,
  garbage cadence, disconnects and score persistence.
- [ ] Measured shared CPU/memory/PID limits with concurrent SSH sessions.
- [ ] Stable integration and validated UTC rotation.

```sh
cargo test --locked
cargo build --release --locked
python3 tests/test_garbage_formations.py
python3 tests/test_match_db.py
python3 tests/test_live_keypress.py
# Only when the isolated SSH service is running this game:
python3 tests/test_live_keypress.py --ssh block-tarpit
python3 tests/test_duel_ssh.py
```

## Operator CPU load test

```sh
target/release/fail2play --benchmark block-tarpit --bots 8 --seconds 60
```

See [local bot benchmarking](../../../docs/BOT-BENCHMARK.md) for private test rooms,
per-game CPU reports and Docker resource limits.

### Watch local bot battles

```sh
cargo build --release --locked
FAIL2PLAY_BOT_DUEL="hunter seer" BOT_KEY_MS=45 target/release/fail2play --game block-tarpit
```

The two styles may be `steady`, `hunter`, `seer` or `seer-pure`. Set `BOT_SEED=42`
for a repeatable match. `BOT_KEY_MS` controls the delay between bot actions.
Ctrl-C stops the spectator session; run `tput cnorm` if the cursor remains
hidden. This is an operator-side exhibition, separate from live SSH matches
and the headless CPU benchmark.


### Exercise superhuman-play protection with a master pilot (local only)

```sh
FAIL2PLAY_MASTER_TEST=1 target/release/fail2play --game block-tarpit
```

A master pilot plays using the ordinary actions and live clock. The detector,
rather than a forced flag, decides when defensive opponents appear.
The test uses a private session, does not join human matchmaking, and
never writes scores. Ctrl-C quits.

```sh
python3 tests/test_block_tarpit_master_pty.py
```


### Survival-focused pilot and all-bot evaluation

```sh
BOT_SEED=17 FAIL2PLAY_SURVIVOR_TEST=1 target/release/fail2play --game block-tarpit
```

This endurance pilot uses a Seer-derived three-ply strategy. Divine Smite
now uses the same search with a victory-focused objective. Run the
[operator bot lab](../../../docs/BLOCK-TARPIT-BOT-LAB.md) to compare all
13 configurations in round-robin duels and solo survival; send the CSV
for analysis. Both operator tests are isolated from player scores and
matchmaking. Operator calibration and independent validation results are documented in the bot lab; full-session load testing remains pending.

The local Survivor test pilot now slows down in solo play and accelerates during defensive duels. See [the bot lab](../../../docs/BLOCK-TARPIT-BOT-LAB.md) for evaluation commands.

Survivor evaluates the current piece, preview and all seven possible third
pieces. Seer uses 5% random legal placements; calibrated Divine Smite uses no dilution.
The local bot lab exposes adjustable rates and undiluted historical baselines.

The local [Smite calibration sweep](../../../docs/BLOCK-TARPIT-BOT-LAB.md) compares placement cadence, legal-placement dilution and attack weighting, with CPU measurements. The selected tier-six profile won 40/40 duels across eight seeds:
60 ms per whole piece, 0% dilution and the baseline victory weighting.
Projected mean game-processing CPU was 1.99% of one logical CPU. The live
SSH workload and container quota still require release validation.
