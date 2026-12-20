# The Counter

An original persistent cooperative crate-pushing campaign. All connected
players share the current level, push crates onto targets, and automatically
advance when every target is covered. Progress survives when everyone leaves.
There are **474 original puzzles**, with no imported commercial levels or
artwork.

## The level packs

| Collection | Original puzzles | Stable catalog IDs (1-based) |
| --- | ---: | --- |
| Introduction | 1 | 1 |
| Showcases | 3 | 2–4 |
| Legacy collection | 250 | 5–254 |
| Compact | 50 | 255–304 |
| Warehouse | 100 | 305–404 |
| Challenge | 70 | 405–474 |

The three new collections are independently generated, not conversions of
commercial Sokoban (MSX), Boxxle, or Sokoban Perfect layouts. They explore
compact rooms, larger warehouses and obstacle-rich challenges respectively.
All 254 previously published boards and certificates remain byte-identical.

For a fresh campaign the introductory puzzle is always first. Thereafter the
room mixes each collection's next ten levels: 1–10, then 11–20, then 21–30,
and so forth until every collection is exhausted. Each batch is randomly
shuffled, with the three legacy showcases inserted into bands 1, 2 and 16
to approximate their generation difficulty. Every catalog ID occurs exactly
once. The entire permutation is saved in SQLite, so reconnecting or resetting
does not reshuffle the campaign. The HUD shows the campaign step, not the
stable layout ID. After the last puzzle, the next campaign shuffles anew.

Maps have sealed rectangular boundaries, use at most 24 × 16 tiles and
support up to eight participants. Every puzzle has a concrete legal solution
in `levels.solutions`. Both Python and Rust replay the witnesses; Python
checks for duplicates under rotation/reflection while ignoring the player
start. The generation budget and crate count are proxies for difficulty,
not optimal solution lengths or a human difficulty assessment.

To reproduce the complete catalog offline:

```sh
python3 src/games/the_counter/generate_levels.py
python3 src/games/the_counter/expand_levels.py
python3 tests/test_counter_schema.py
```

The first command recreates the original 254 puzzles; the second appends the
220 new layouts deterministically. No external game assets are required.

## Controls

| Key | Action |
| --- | --- |
| W / K | Up |
| A / H | Left |
| S / J | Down |
| D / L | Right |
| R | Reset the current shared level |
| Q / Ctrl-C | Disconnect |

Every action uses one keypress without Enter. Walk into a crate to push it
one tile. You cannot pull crates, push crate chains, cross walls or occupy
another participant's tile. `@` marks you, letters mark peers, `$` is a crate,
`o` is a target, and `*` is a crate on a target. Session pseudonyms identify
players without exposing source addresses or SSH usernames.

## Persistent multiplayer and progression

The room admits up to eight players. All movements are validated against the
latest shared board inside a SQLite immediate transaction. A winning push
loads the next level and moves all active players to safe spawn positions
atomically, preserving their IDs. The winning player and peers receive the
new board; stale moves/reset requests from the previous level are ignored.
The current level and crates survive disconnects and container recreation.

The final level freezes the solved board, announces campaign completion
and closes participating sessions normally. After those sessions leave or
their leases expire, the next connection starts a fresh campaign.

Reset restores the current level and respawns active players without
discarding campaign progress. It has a
global 45-second cooldown, and the previous 16 resets remain in the database.
Normal quits clean up membership; unresponsive players expire after a
30-second lease. Clients receive updated frames approximately every 500 ms.
Additional players can move out of one another's way. A badly blocked puzzle
can still be reset; there is no runtime solver or automatic deadlock rescue.

## Scoring

Score sums the greatest target coverage earned by each session through its
own successful pushes in each level it plays. A winning push receives the
previous level's full target count, not the next room's initial coverage.
An automatic advance banks the previous level's best contribution once;
resets and walking give no additional points. Other participants retain
their own earned scores when a peer finishes a level. The per-game high-score
record also stores the campaign step reached, through 474. A score
represents individual rather than collective contribution.

Inspect the per-game scoreboard:

```sh
./highscores.sh the-counter
```

## Local validation

```sh
cargo test
cargo build --release
python3 tests/test_counter_schema.py
python3 tests/test_live_keypress.py
python3 tests/test_counter_multiplayer.py
TARPIT_COUNTER_DB="$PWD/counter.sqlite3" cargo run --release -- --game the-counter
```

Multiple terminals with the same database path cooperate. The local default
is `counter.sqlite3` in the working directory. The integration test uses a
disposable database: it tests four participants, crate persistence, reset,
level advancement and reconnect, then a separate final-level fixture to
verify campaign completion and restart.

For SSH testing, follow the [disposable session setup](../../../docs/DISPOSABLE-SESSION-SETUP.md).
Then run `python3 tests/test_counter_multiplayer.py --ssh`.

## CPU load test

```sh
target/release/fail2play --benchmark the-counter --bots 8 --seconds 60
```

See [local bot benchmarking](../../../docs/BOT-BENCHMARK.md) for private test rooms,
per-game CPU reports and Docker resource limits.
