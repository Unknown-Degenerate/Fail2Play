# The Depths — v0.10.1 preview

An original persistent multiplayer roguelike for Fail2Play. Explore a shared
procedural dungeon, find a key, open the locked gate, and reach the eastern
exit. Cooperate with other players or explore independently. Unlike Rogue
Access, the world is not reset when a session ends.

## Quick start

```sh
cargo build --release --locked
cargo run --release -- --game the-depths
```

Launch the same command from up to eight terminals in the same directory to
join the same dungeon. A completed expedition never grants actual shell access.

## Controls

| Key | Action |
| --- | --- |
| W / K | Move or attack up |
| A / H | Move or attack left |
| S / J | Move or attack down |
| D / L | Move or attack right |
| . | Wait one turn |
| G | Pick up available food, key and equipment |
| I | Open or close inventory |
| 1 / E (in inventory) | Eat a ration |
| 2 / F (in inventory) | Feed the pet |
| Esc | Close inventory |
| E | Eat a ration directly |
| F | Feed the pet, while standing beside it |
| > | Leave through the unlocked eastern exit |
| ? | Toggle the WHO player and corpse list |
| Q / Ctrl-C | Disconnect normally |

All inputs are individual keypresses; no Enter is needed, including inventory
and WHO. Inventory lists carried rations, the key and equipped blade; it
shows whether the pet is in reach. Movement is disabled while browsing it.
Open and close the menu freely without advancing time; eating or feeding
from the menu performs the same validated action as the direct shortcut.
The most important inventory controls and status messages appear above the map.
Walking towards a hostile creature attacks it. Walking into a locked gate
consumes a carried key and opens it for all players.

## Map and creatures

The world is a bounded 29 × 15 rectangular floor. The initial seed is stored
in SQLite, and the original map generator deterministically reconstructs its
layout on reconnect. Western galleries contain the entrance, key, supplies
and blade; eastern galleries contain the exit. Each side is connected, with
a single locked gate separating them. Up to six enemies inhabit the floor.

| Symbol | Meaning |
| --- | --- |
| @ | Your character |
| A–H | Other characters |
| # / . | Wall / floor |
| g | Hostile gallery creature |
| p | Pet |
| + | Locked gate |
| ? | Key |
| ! | Food |
| ) | Blade |
| % | Corpse |
| > | Exit |

Characters and priority items can overlay other map glyphs. WHO displays
pseudonymous player and corpse IDs, their regions, and active players' HP.
No source addresses, actual usernames or credentials are exposed.

## Hunger, combat and progression

- Begin with 12 HP, 40 hunger and three rations. Hunger decreases by one
  every three successful gameplay turns (120 turns to deplete a full
  hunger meter without food). Blocked moves, failed pickups, invalid
  feeding attempts, inventory browsing and WHO cost no turns or enemy
  attacks. Waiting deliberately does cost a turn. At zero hunger, an
  action which spends a turn costs one HP.
- Eat one ration to restore up to 24 hunger and four HP. Carry up to eight
  rations, one key and one blade. Picking up a blade equips it automatically.
- Unarmed attacks deal one damage; a blade deals two. A hostile creature
  has three HP. On a player's turn, the nearest creature within six tiles
  can move towards that player. Adjacent enemies warn on odd personal
  turns and deal one damage on even personal turns, giving the player
  opportunities to react. The entrance is safe from enemy attacks; players
  cannot attack each other.
- Only the acting player is subject to hunger and enemy damage; other
  participants cannot kill idle characters by flooding their own inputs.
- Every defeated creature drops food. Both entry caches restock to at least
  three rations every 12 successful world turns, even if abandoned food
  has accumulated elsewhere. Defeated creatures can return to their lairs
  when nobody is nearby.
- The locked gate consumes one key and remains open for everyone. The exit
  completes the current expedition, not the shared world.

## Pet

Stand next to the pet and press F, or I then 2 (requires one ration). The pet follows the
last feeding character, taking one walking step toward that character each
gameplay turn where a path exists. Feeding it again transfers ownership.
It does not attack enemies in this preview. The pet steps aside in corridors
to prevent permanent obstruction. On the owner's death, normal logout, or
lease expiry, it becomes unclaimed at its current position.

## Permadeath and persistence

The shared world contains up to eight active characters. Each login receives
a monotonically allocated pseudonym, such as P1. Death closes that session
and leaves a corpse and its carried equipment and rations on the floor.
Other characters can stand on the loot and press G to collect it. A later
login creates a new character, not a resurrection. Normal disconnect (or
30-second lease expiry) abandons carried items without a corpse. There is
no account identity or character-resume mechanism in this preview.

SQLite immediate transactions serialize actions; the server checks legal
movement, unique occupancy, pickups, resource bounds, deaths and pet
ownership before committing. Idle clients poll approximately twice per second
and update their lease no more than once every five seconds. Game actions
are rate-limited to ten per second per session, with the existing collective
10% CPU container cap unchanged.

The world is bounded to six enemies, 32 corpses and 96 ground item stacks;
each stack has a quantity cap. The oldest corpse is removed when the corpse
limit is reached; excess food can be discarded at the item limit. Gear and
progression keys take priority. A missing key is replenished while the gate
is locked if no active character carries one.

The database path is `depths.sqlite3` locally, or `/data/depths.sqlite3`
under the SSH wrapper. Set `TARPIT_DEPTHS_DB` locally to choose a test file.
It uses separate schema version 1; Counter, Rogue Access and Block-Tarpit
state and high-score schemas are untouched. Stop active sessions and back up
the data volume before upgrading. Future changes to map generation must
preserve geometry or migrate stored coordinates.

## Scoring

- Defeat an enemy: +10 points.
- Unlock the shared gate: +5 points.
- Complete the expedition through the exit: +25 points.

The independent scoreboard records the best session for each source address
only on the operator side, using the existing per-game score schema. Depth is
1 in this single-floor preview. Play, death, quit, and completion are
recorded when the configured recorder is available.

```sh
./highscores.sh the-depths
```

## Validation

```sh
cargo test --locked
cargo build --release --locked
python3 tests/test_depths_schema.py
python3 tests/test_live_keypress.py
python3 tests/test_depths_multiplayer.py
```

For Docker SSH validation, use a disposable test host and volume. The default
rotation is intentionally unchanged.

```sh
cp rotation.conf rotation.conf.depths-backup
printf '%s\n' the-depths > rotation.conf
export FAIL2PLAY_SCORE_VOLUME=fail2play_depths_test
./start.sh
python3 tests/test_live_keypress.py --ssh the-depths
python3 tests/test_depths_multiplayer.py --ssh
./highscores.sh the-depths
docker compose down
mv rotation.conf.depths-backup rotation.conf
unset FAIL2PLAY_SCORE_VOLUME
```

The integration tests intentionally modify a disposable shared world. Run
them only against a fresh test service, not a production dungeon.

## Implementation checklist

- [x] Original seeded map, connected regions, key and gate.
- [x] Immediate movement, combat, hunger, supplies, equipment, permadeath,
  corpses, collectible loot, pet transfer/following and WHO.
- [x] Independent persistent transactional dungeon and score adapter.
- [x] Automated connectivity tests over 128 seeds and complete simulated
  expeditions over 128 seeds with detours, pet feeding, movement, combat,
  food and gate rules.
- [x] Rust transaction tests for concurrent moves, membership bounds,
  persistent floor, stale IDs, hunger death, gear transfer and pet ownership.
- [x] Compiled local four-player and single-key PTY validation, including
  menu-based eating and feeding, healing, and failed-action safety.
- [x] Compiled permadeath/loot and successful-exit fixtures, with independent
  score persistence and new character IDs.
- [ ] Real Docker/SSH tests and measured shared CPU/PID/memory limits.
- [ ] Human playtesting and balance assessment beyond the automated seeds.
- [ ] Multi-floor expansion, richer enemy variety and equipment choices.
- [ ] Merge into main and enable a rotation slot only after deployment validation.

Validation run: 81 Rust tests; local release build, all four PTY tests and
Depths local multiplayer/inventory tests passed. The existing SQLite
schema and stored world geometry are unchanged. Docker SSH tests were not
executed in this workspace.

No external game code, commercial levels or art assets were copied.
