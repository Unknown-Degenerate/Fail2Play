# Port Invaders — v0.16.3 preview

Original Rust terminal formation shooter for Fail2Play. No imported
game levels, graphics, music or proprietary artwork. The escalating
enemy abilities and repair opportunities are inspired by a discussion
of retro formation shooters in
[CyberTacoX's retrogaming comment](https://www.reddit.com/r/retrogaming/comments/d4male/what_is_the_best_port_of_space_invaders/);
the campaign geometry, enemy patterns, sprites, repair amounts and bosses
are original.

## Campaign

Clear 30 waves across three regions. Formations sweep, descend and
accelerate as ships are destroyed. New abilities arrive progressively:

| Wave | New pressure |
|---|---|
| 1–2 | Scouts and repair supply couriers |
| 3–4 | Blast bombers and armored guards |
| 5–6 | First mothership, paired relay fire |
| 7–8 | Veiled enemies alternate bright and ghost silhouettes |
| 9–10 | Homing projectiles, first command center |
| 11–20 | Some couriers dive, larger mixed formations, heavier bosses |
| 21–30 | Combined enemy abilities, final capital ships |

Six distinct campaign encounters have wide collision-accurate sprites,
increasing HP and escorts. Motherships occupy five logical columns;
command centers occupy seven. Boss attack patterns progress from spread
fire to explosive and tracking volleys.

| Wave | Capital ship |
|---:|---|
| 5 | Mothership I |
| 10 | Command & Control I |
| 15 | Mothership II |
| 20 | Command & Control II |
| 25 | Mothership III |
| 30 | Command & Control III |

Bunker damage persists between waves. Normal bolts chip a cell; blast
projectiles also damage neighboring cells. Both friendly and hostile
fire can damage bunkers. Shooting a passing repair courier restores up
to 12 durability points to the weakest bunker; a defeated capital ship
awards up to 19 repair points. Command centers also grant one life up
to the three-life cap. Some later couriers dive toward the player and
can crush bunker cells. Couriers are optional targets and never block
wave completion.

## Controls and scoring

| Key | Action |
|---|---|
| A/H/4/Left | Move left |
| D/L/6/Right | Move right |
| Hold Space | Auto-fire |
| F/W/8 | Individual fire request |
| E | Limited defensive pulse |
| Q/Ctrl-C | Quit |

The terminal HUD shows lives, score, shots, shield durability, laser
readiness, and boss HP. All inputs use individual keypresses. The model
runs at 100 ms per tick, with a 600 ms laser cooldown and at most two
friendly lasers in flight. Standard SSH PTYs report Space repeat bytes,
not release events; a 250 ms hold lease makes firing stop after repeats
cease. All enemy projectiles and courier counts remain bounded.

Enemy kills award 50–200 points, supply couriers 175, motherships 1,000,
command centers 1,500. Completing a wave awards 200 × wave number.
The pulse clears projectiles within four columns. A breach loses a
life without restoring enemy HP or duplicating kill points. Zero lives
or completing all 30 waves closes the isolated session, not real access.
Sessions remain capped at 30 minutes, or five minutes without input.
Per-game scores continue to use the existing SQLite table.

## Validation

```sh
cargo build --release --locked
cargo test --locked games::port_invaders:: -- --skip legal_bots_clear_campaign
python3 tests/test_port_invaders_pty.py
target/release/fail2play --game port-invaders
```

The 16 focused Port Invaders mechanic/renderer tests passed. The expanded
campaign bot test is available explicitly and has **not** been run in
this revision; human balance and a complete 30-wave campaign remain
unverified.

```sh
cargo test --release --locked legal_bots_clear_campaign -- --ignored --nocapture
```

Production Docker SSH input and collective CPU/resource verification
also remain release gates. Previous 18-wave campaign results do not
establish balance of this new campaign.
