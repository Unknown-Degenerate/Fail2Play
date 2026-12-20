# Rogue Access: Tactical Expedition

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

The run seed generates a distinct layout for each sector. Six variable rooms
are connected using a randomized spanning tree, with optional extra passages.
Entry and stairs vary across separated rooms; stairs are
not tied to a corner. A Warden seals the last sector's stairs until defeated.
Sectors are sequential, not revisitable branches, in the current campaign. Inventory,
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
drop and pickup actions do. Monsters act when a turn advances.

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

For SSH testing, follow the [disposable session setup](../../../docs/DISPOSABLE-SESSION-SETUP.md).
