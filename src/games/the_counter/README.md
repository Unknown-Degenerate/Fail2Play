# The Counter — v0.9.1 preview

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
their leases expire, the next connection starts a fresh campaign. No game
completion grants a host shell.

Reset restores only the current level and respawns active players. It has a
global 45-second cooldown, and the previous 16 resets remain in the database.
Normal quits clean up membership; unresponsive players expire after a
30-second lease. Clients receive updated frames approximately every 500 ms.
Additional players can move out of one another's way. A badly blocked puzzle
can still be reset; there is no runtime solver or automatic deadlock rescue.

## Database upgrade

The SSH wrapper uses `/data/counter.sqlite3` in the existing persistent
Docker volume. v0.9.1 upgrades the Counter database to schema v3 inside a
single immediate transaction. A v0.9.0 database keeps its stable layout ID,
crate positions, revision history, reset log and player ID sequence. All
earlier legacy campaign steps and the current board retain their positions;
the not-yet-completed legacy maps and the new maps are shuffled by batch
after that prefix. This can temporarily return a migrated campaign to easier
puzzles; fresh campaigns follow the full progressive schedule.

Older v1 rooms are migrated via the v2 schema. Active memberships are cleared
during an upgrade to prevent old processes claiming new sessions. A previously
solved board advances when the next player joins, including an old solved
level 254, which now has additional puzzles waiting.

Stop old Counter sessions before upgrading. Back up the existing volume before
a production upgrade; do not delete the database or use `docker compose down -v`.
The other titles' score tables and matching databases are unchanged. The
Counter's saved depth can now exceed 255 without wrapping; the SQLite score
schema needs no change. Downgrading after the schema upgrade requires
restoring the old Counter database from a backup.

## Scoring

Score sums the greatest target coverage earned by each session through its
own successful pushes in each level it plays. A winning push receives the
previous level's full target count, not the next room's initial coverage.
An automatic advance banks the previous level's best contribution once;
resets and walking give no additional points. Other participants retain
their own earned scores when a peer finishes a level. The per-game high-score
record also stores the campaign step reached, through 474. Score never grants access
or represents everyone's contribution.

Operators can inspect the independent scoreboard:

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

## SSH validation (isolated test host)

This adapter is compiled into the allowlist but **not added to the default
rotation**. Test with a fresh disposable score volume on a dedicated lab host,
not a production service. CI temporarily selects each title independently.

```sh
cp rotation.conf rotation.conf.counter-backup
printf '%s\n' the-counter > rotation.conf
export FAIL2PLAY_SCORE_VOLUME=fail2play_counter_test
./start.sh
python3 tests/test_live_keypress.py --ssh the-counter
python3 tests/test_counter_multiplayer.py --ssh
./highscores.sh the-counter
docker compose down
mv rotation.conf.counter-backup rotation.conf
unset FAIL2PLAY_SCORE_VOLUME
```

## Validation and limitations

- [x] All 474 original layouts and legal solution certificates replayed in
  independent Python and Rust checks. Rotation/reflection duplicates rejected.
- [x] All 474 levels completed in a single automated Rust campaign through
  the transactional store, with no repeated layout IDs.
- [x] Original catalog hashes and v1/v2 migration, persistence, capacity,
  order, reset, stale action and concurrent crate-push tests.
- [x] Release binary compiled; all three local single-key/Ctrl-C PTY tests
  passed. Four local Counter sessions verified shared moves, persistence,
  reset cooldown, advancement and reconnect; final completion recorded depth
  474 and restarted the campaign.
- [ ] Repeat the compiled local tests in the isolated Docker SSH service.
- [ ] Review actual difficulty, multiplayer congestion, resource limits,
  abrupt disconnects and score persistence under deployment constraints.
- [ ] Merge only after validation; leave default rotation unchanged until then.

Validation run: 69 Rust tests, 34 offline Python tests and the CPU quota
calculation mock passed. Docker deployment tests were not run here.

The pack has solution certificates, not an optimal difficulty rating or
human playtesting. Deployment-level SSH isolation and cgroup enforcement
must still be validated on a Docker-enabled host.

## Operator CPU load test

```sh
target/release/fail2play --benchmark the-counter --bots 8 --seconds 60
```

See [local bot benchmarking](../../../docs/BOT-BENCHMARK.md) for private test rooms,
per-game CPU reports and Docker resource limits.
