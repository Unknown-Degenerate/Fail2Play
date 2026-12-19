# Rogue Access: Tactical Expedition (v0.7.2 preview)

Original terminal roguelike; no external game engine, copied maps or artwork.
The goal is to recover a fictional archive. Completion ends the decoy session.

## Dungeon progression

| Depth | Sectors | Final sector |
| --- | ---: | --- |
| 1 | 2 | Warden |
| 2 | 2 | Warden |
| 3 | 3 | Warden |
| 4 | 3 | Warden |
| 5 | 3 | Final Warden, then archive |

Each sector is independently generated from the run seed. Six variable rooms
are connected using a randomized spanning tree, with optional extra passages.
Entry and stairs are independently varied across separated rooms; stairs are
not tied to a corner. A Warden seals the last sector's stairs until defeated.
Sectors are sequential, not revisitable branches, in this preview. Inventory,
equipment, blessings, health and food persist between sectors; a transition
restores a little health and food but does not refill the pack.

Walls block exploration visibility. Scouts move quickly; guards have extra
defense and lower speed, and ranged sentinels strike within a short clear
line of sight. Wardens mark a tile before their powerful strike. Dodge the
marked tile on the following turn. A narrow corridor can be used to avoid
fighting multiple opponents at once.

## Inventory and equipment

Press **G** on loot to pick it up; data tokens are collected automatically.
**I** opens the nine-slot pack. Choose an item to use it or equip it. **X** in
the pack toggles dropping items; **I** or Escape closes. Equipping an item
swaps the old equipment into that slot. Inspecting the menu, selecting an
empty slot, or a rejected action does not cost a turn; successful use, equip,
drop and pickup actions do. Monsters act only on advancing turns.

| Gear | Trade-off |
| --- | --- |
| Field knife | 3 base attack, no extra attack food cost |
| Glass sabre | 5 base attack, no extra attack food cost |
| Iron maul | 7 base attack, two extra food per strike |
| Travel clothes | 0 defense, no food penalty |
| Padded vest | 1 defense, no food penalty |
| Iron plate | 2 defense, one extra food per advancing turn |

Attacks add a small random damage bonus; guards reduce incoming damage.
Restorative tonics restore 12 HP, rations restore 65 food. Pack space is
limited, so carrying offerings competes with supplies and spare gear.

## Altars

Defeated enemies leave remains (&). Collect them using G. Stand on an active
altar (A) and press **V** to offer one set of remains. Each altar has two
offerings available. Select renewal (+14 HP, +35 food), tempering (+1 attack
up to +3 for the run), or a ward (up to four hits, each reduced by three).
A choice already at its cap does not consume an offering. A spent altar
is marked 'a'. Boss remains can be used like other remains.

## Scoring

Tokens 10; defeated enemies 20; each traversed sector 35; each Warden 100;
each offering 15; archive completion 500. Scores are derived from events.
The existing record schema is preserved (the depth column records depth,
not sector). Historical Rogue Access scores from v0.7.0 are retained but
the scoring rules changed, so they are not directly comparable.

## Play and test locally

From the Fail2Play repository root:

```sh
cargo run --release -- --game rogue-access
```

The game starts immediately. Keys act on press, without Enter. Use H/J/K/L
or W/A/S/D to move, Y/U/B/N for diagonals, . to wait, > to descend,
G to pick up loot, I for inventory and V for an offering. Q or Ctrl-C quits.
You can also run it in the existing Linux container:

```sh
docker compose exec -u visitor fail2play /usr/local/bin/fail2play --game rogue-access
```

This is an operator-only direct test, independent of the daily schedule.
For normal SSH play, connect with `ssh -tt -p 2222 visitor@127.0.0.1` when
Rogue Access is the scheduled game. The client cannot override the schedule
using SSH arguments. See the [shared keypress contract](../../../README.md#mandatory-immediate-keypress-input).

## Implemented in the preview

- [x] Procedural rooms and passages; varied starting positions and stairs.
- [x] Five depths, 13 sequential sectors and five Warden encounters.
- [x] Turn-based combat, fog of war, enemy roles, marked boss attacks.
- [x] Inventory, equipment swaps, consumables, food, corpse drops and altars.
- [x] Cardinal/diagonal movement and keypad aliases, with the extra aliases
  intentionally omitted from the in-game control prompt.
- [x] Shared immediate keypress input; quit handling and bounded I/O.
- [x] Event-based scoring in the per-game leaderboard; preserved legacy records.

These features exist in the source. They are not all verified by live play.

## Tests passed

- [x] Offline source-contract and database checks.
- [x] Rust compilation and unit tests, including the existing seeded
  connectivity, quadrant variation, spawn uniqueness, sector progression,
  boss seals, attack telegraphs, inventory, offerings and keypad-alias tests
  (operator report, 2026-12-18).
- [x] Live SSH immediate keypress tests (operator report, 2026-12-18).

## Still to test

Start with the automated checks from the repository root:

```sh
cargo test
python3 tests/test_rogue_access_contract.py
cargo build --release
python3 tests/test_live_keypress.py
# On a running isolated test service scheduled for Rogue Access:
python3 tests/test_live_keypress.py --ssh rogue-access
```

- [ ] Play several seeded runs: check that stairs vary, all sectors are
  reachable, and the final sector of each depth requires defeating its Warden.
- [ ] Finish a complete 13-sector run and verify archive completion, score
  calculation, and clean session exit. Check deaths at different depths.
- [ ] Verify inventory pickup, full pack, drop, equip swaps, ration and tonic
  use, hunger, and state retention across sector changes.
- [ ] Test altar consumption, spent altars, renewal, tempering cap, ward
  damage reduction and rejected offerings.
- [ ] Check ranged combat and Warden attacks, tactical movement and resource
  balance across multiple runs.
- [ ] Run the compiled direct-terminal PTY regression (not separately
  reported). Exercise diagonals (including keypad with Num Lock), menus,
  and quit across different direct and SSH terminals.
- [ ] Test independent concurrent Rogue Access sessions, disconnection,
  output backpressure, score checkpoints, and the persisted result.
- [ ] Verify that completion never grants an OS shell.

The operator reported successful Rust and live SSH keypress tests.
Detailed logs have not been supplied; direct-terminal PTY results and
full end-to-end gameplay remain to be validated.

## Still to implement / refine

- [ ] Fix any failed release-gate tests before merging to main.
- [ ] Tune enemy difficulty, equipment trade-offs, food availability and
  altar rewards once multiple recorded playthroughs are available.
- [ ] Optional: record sector as well as depth in the leaderboard and distinguish
  score rulesets so older runs are not compared directly with newer ones.
- [ ] Optional: expand original enemy, encounter and equipment variety after
  balancing the current five-depth campaign.

Rogue Access currently has no persistent campaign save/resume or shared
multiplayer dungeon. Sequential sectors and independent per-session runs are
intentional; shared dungeon mechanics belong to the planned **The Depths**
game. See [the project roadmap](../../../docs/ROADMAP.md).
