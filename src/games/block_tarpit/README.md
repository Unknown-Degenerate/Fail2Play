# Block-Tarpit

An original falling-block terminal game in Fail2Play. Play on a 10 × 20
well (16 visible rows plus four hidden rows) with the seven tetrominoes, next-piece preview, piece statistics, score,
and row counter. The displayed milestone is **2000 rows for release**.
The row counter continues past 2000 with no automatic completion or time
limit. Game over, voluntary exit, disconnection or failed output end a session.

## Playfield and vanish zone

The four topmost rows are a hidden buffer. The engine retains all 200
cells and displays the bottom 160 in both local and rival wells.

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

Every action uses a single keypress, without Enter. Gravity advances every 850 ms, regardless of input. Interactive terminals render colored blocks;
non-PTY streams use plain ASCII. See the
[shared terminal implementation](../../terminal.rs).

## Play

From the Fail2Play repository root:

```sh
cargo run --release -- --game block-tarpit
```

For SSH testing, follow the [disposable session setup](../../../docs/DISPOSABLE-SESSION-SETUP.md). Open a second SSH terminal to test a duel.

## Multiplayer: ADH-D-DoS

**ADH-D-DoS** means "a denial of service aimed at the other well." It is
an in-game garbage mechanic, not a network denial-of-service attack.

Each new session plays solo for at least 15 seconds before entering human
matchmaking or local defense. Once two eligible unpaired players match,
both games pause for two seconds and
display **A new challenger has arrived** with alternating highlighted
frames. The second well then displays the rival's board. A disconnected
or defeated rival returns the remaining player to solo play. Additional
unpaired players can form separate matches.

| Lines cleared with one piece | Attack |
| ---: | --- |
| 0–1 | None |
| 2 | One garbage row |
| 3 | Two garbage rows |
| Exactly 4 (first three in cycle) | Three ordinary garbage rows |
| Exactly 4 (fourth in cycle) | One original special formation |
| 5–20 | One special formation with exactly as many rows as cleared |

Clearing exactly four rows advances the quad cycle. A larger
cascade always sends an exact-height special and neither advances nor resets
that counter. Solo clears do not count. Each player tracks the cycle for the current duel.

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
A transaction queues exact cascade heights separately from ordinary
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

Local bot-versus-bot exhibitions and CPU load tests are described below.

## Quad-clear garbage formations

See the [canonical formation diagrams and delivery rules](../../../docs/GARBAGE-FORMATIONS.md).
The engine's [garbage masks](garbage.rs) are checked against that reference by
`tests/test_garbage_formations.py`.

## Scoring

| Event | Solo | Duel |
| --- | ---: | ---: |
| Piece placed | 5 | 10 |
| 1 row | 100 | 200 |
| 2 rows in one clear | 300 | 600 |
| 3 rows in one clear | 600 | 1,200 |
| 4 rows in one clear | 1,000 | 2,000 |
| 5 rows in one cascade | 1,500 | 3,000 |

The row-clear award is 50 × n × (n + 1) points for n rows cleared by
one piece lock, including any cascade rows. Separate locks earn separate
awards. Piece placement points are additional. Active duels double all
points earned during the duel, not earlier scores or the actual row count.

High scores are persisted per game; view them using
`./highscores.sh block-tarpit` from the repository root. Existing scores
remain stored but were earned under the previous scoring rule and are not
directly comparable. See the [project README](../../../README.md) for
retention and privacy details.

## Validation status — v1.0.0

RC3 and the subsequent integration CI passed the Block-Tarpit container SSH
job, including live keypress and duel tests. Offline coverage includes the
200-cell well, garbage masks, scoring, cascade and matchmaking contracts.
The private rootless SSH test verified single-key actions and a clean exit.

Remaining work: sustained live defensive escalation, multi-player cascade
cadence under real SSH load, human balance, long-running resource use
and complete target-host deployment validation.

```sh
cargo test --locked
cargo build --release --locked
python3 tests/test_garbage_formations.py
python3 tests/test_match_db.py
python3 tests/test_live_keypress.py
# With the isolated SSH service running this game:
python3 tests/test_live_keypress.py --ssh block-tarpit
python3 tests/test_duel_ssh.py
```

## CPU load test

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
hidden. This local exhibition is separate from live SSH matches
and the headless CPU benchmark.


### Exercise superhuman-play protection with a master pilot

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

Survivor evaluates the current piece, the preview and each possible third
tetromino. Its action cadence is slower in solo play and faster during
defensive duels. Divine Smite uses the same search with a victory-focused
objective. Seer introduces random legal placements; Smite uses its calibrated
deterministic policy.

Use the [bot lab](../../../docs/BLOCK-TARPIT-BOT-LAB.md) for the complete
policy roster, configuration, round-robin and survival commands,
calibration results and CPU measurements. Save reports locally and compare
matched seeds and action cadences. These experiments do not enter visitor
matchmaking or alter player scores. Full-session load testing remains pending.
