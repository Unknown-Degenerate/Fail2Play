# Fail2Play — arcade rotation roadmap

Fail2Play is a bounded, isolated SSH arcade decoy. Real SSH authentication is
separate; completing a game never provides an operating-system shell.
Games are playable, voluntary sessions: no client-side executables, network
attacks, or forced persistence. Use only on an authorized network.

## Branch policy

- `main`: the integrated dispatcher, registry, stable games and operational docs.
- `block-tarpit`: the preserved pre-rebrand v0.5.0 history. Keep it intact.
- `games/block-tarpit`: ongoing falling-block work against the new core.
- Each additional game has its own `games/<id>` development branch, cut from
  main, with its own adapter, tests, source/license notes, and pull request.
- Merge one reviewed game at a time. Rebase other game branches on the
  updated main before implementation/integration. A branch name is not a
  playable game; never register an unfinished adapter in rotation.conf.
- No copied commercial game levels, artwork, music, names or proprietary
  source. Use original puzzle/arcade designs, public-domain assets or
  legitimately redistributable open-source game distributions with their
  required notices/source obligations. Audit the exact upstream revision.

## Milestone 0 — daily dispatcher (v0.6.0)

- A compiled allowlist of game adapters. Select exactly once for each session.
- `rotation.conf` lists installed IDs in UTC-day round-robin order.
  All new connections on a date receive the same selected game; an existing
  game is not interrupted at midnight. Restarts on that date select the same
  game. No runtime download or arbitrary command dispatch.
- Initially only Block-Tarpit is enabled. Unit tests exercise a synthetic
  three-slot rotation independently of the production roster.
- Preserve the existing falling-block score database and matchmaking; use the
  [ten garbage masks](../src/games/block_tarpit/README.md#quad-clear-garbage-formations). Formation 10 requires one or two occupied
  settled rows. Multiplayer garbage attacks are called **ADH-D-DoS**,
  "a denial of service aimed at the other well." This name refers only to an
  in-game attack; it never generates network traffic or attacks resources.
- Keep the existing global 10% CPU quota, memory, process, input/output limits,
  explicit disconnects and separate real SSH endpoint.

## Planned catalogue and branches

| Order | Game | Dedicated branch | Design/source |
| --- | --- | --- | --- |
| 0 | Block-Tarpit | games/block-tarpit | Existing original 10×20 stored / 16 visible falling-block puzzle + duels |
| 1 | Rogue Access | games/rogue-access | Original procedural dungeon engine; no imported source |
| 2 | The Counter | games/the-counter | Original shared crate-pushing room, original levels |
| 3 | The Depths | games/the-depths | Original compact shared roguelike with an independent engine |
| 4 | NetHack | games/nethack | Official licensed upstream, isolated terminal adapter |
| 5 | Packet Paddle | games/packet-paddle | Original two-paddle terminal game with independent physics and presentation |
| 6 | Brute Force Bricks | games/brute-force-bricks | Original brick-clearing paddle game |
| 7 | Packet Crossing | games/packet-crossing | Original traffic-avoidance/crossing puzzle |
| 8 | Port Invaders | games/port-invaders | Original terminal formation shooter |
| 9 | Brogue CE | games/brogue-ce | Licensed upstream; verify terminal backend and license obligations |
| 10 | Angband | games/angband | Licensed upstream; verify terminal backend and license obligations |

Names are working titles; any third-party game is included by its licensed
upstream distribution, not represented as our own engine. No commercial
game binaries or assets are shipped.

## Milestone 1 — Rogue Access and score adapter (v0.7.2 preview)

- Implemented on the first independent game branch as an original Rust
  procedural roguelike rather than importing Rogue. Five depths, 13 sectors,
  randomized room connectivity and stairs, fog, inventory, equipment, enemy
  roles, Wardens and corpse offerings. See [expedition rules and test checklist](../src/games/rogue_access/README.md).
- Rogue Access keeps each run in memory, with no persistent campaign save.
  Shared input/output limits and per-game score records are implemented.
  For future upstream games, isolate any required per-session save directories,
  disable shell escapes, debug commands, editor invocation and unsupported
  process-launch features. Deny access to other sessions, sensitive files,
  host resources and the network with least-privilege sandboxing.
- Add the common game session record (game ID, score/metric, elapsed duration,
  outcome) with a game-specific scoreboard. Leave legacy falling-block scores
  intact and provide a tested database migration. Compare scores only within
  the same game. Pseudonyms may be public within a game; source IP records
  remain operator-only, with bounded retention.
- Added to the two-title preview schedule. Offline schema/registry regression
  checks pass. On 2026-12-18, the operator reported passing Rust compilation,
  unit tests and live SSH keypress tests for both titles. Direct-terminal
  PTY results, full gameplay, concurrency and resource/isolation checks
  remain release gates before merging this preview into stable main.
  CI contains per-title SSH jobs.

## Milestone 1a — Block-Tarpit duel update (v0.7.3 preview)

- Widen the well to ten columns, retaining sixteen rows, and migrate the
  ephemeral matchmaking snapshot size from 144 to 160 cells by recreating
  the container. Leave the persistent score database intact.
- Install the user-supplied ten-bit garbage masks. Every fourth quad clear
  per player per duel sends a special formation instead of three ordinary
  rows. The recipient excludes its previous special layout and enforces
  the one-or-two-occupied-rows rule for formation 10.
- Run the new Rust regressions and repeat the live SSH validation before
  merging; v0.7.3 Rust unit tests have since been reported passing by the
  operator. Live tests remain pending for that version.

## Milestone 1b — Vanish zone (v0.7.4 preview)

- Use a 20-row internal board with four hidden rows and 16 visible rows.
  Render only the bottom 16 rows in both wells; preserve hidden blocks for
  collisions, garbage and row clearing. Expand transient snapshots to 200
  cells, leaving scores untouched.
- Temporarily pin the schedule to Block-Tarpit for its live playtest.
  Restore the two registered titles after the playtest.
- Repeat Rust, direct-terminal PTY and live SSH release gates.

- Keep the Block-Tarpit session title consistent as `ACCESS VERIFICATION`
  in solo and multiplayer frames. Validate the startup transcript and
  solo/duel transitions without changing game or authentication mechanics.

## Milestone 2 — The Counter (v0.9.1 preview)

An original persistent shared crate-pushing puzzle. A level can be left partly
solved or partly rearranged by previous players. Implemented on
`games/the-counter`, pending deployment release validation:

- One active level shared among its players. Players can push
  crates and cooperate; legal moves can also undo earlier progress.
- Server validates each move against the current board revision, in one
  transaction. Never accept client-supplied board state.
- Allow reset to the original room. Announce it to nearby players and retain
  a bounded reset history; use a short cooldown to prevent reset spam.
- Readable ANSI and plain-text frames, clear objective, visible player IDs,
  independent controls, a quit option, and practical disconnect handling.
- The 474 independently generated original layouts include the introductory
  room, three showcase puzzles, 250 legacy levels, and 220 new levels
  (50 Compact, 100 Warehouse, 70 Challenge). All original IDs remain stable. The eight-player
  cap, 30-second leases, 45-second reset cooldown and 16-event log remain.
  Transactional v1/v2 migrations preserve room progress and ID allocation.
  A persisted campaign permutation interleaves collections in ten-level bands.
- All intermediate completions advance participants in one transaction; the
  final level closes sessions and restarts the campaign on the next login.
- Offline SQL migration, independent replay and Rust concurrency checks passed.
  All 474 levels completed through the transactional model in one automated campaign.
  The release binary passed local four-player, final-completion, high-score
  depth 474 and single-key PTY tests. Deployment SSH and collective CPU validation remain open.
  See [The Counter README](../src/games/the_counter/README.md).
- Keep the configured rotation unchanged and do not start The Depths until
  the Counter adapter passes its release gates.

## Milestone 3 — The Depths

v0.10.1 preview on `games/the-depths`. An original persistent shared roguelike,
separate from the Counter and Rogue Access.

- Implemented one 29 × 15 procedurally generated floor with eight-player
  capacity, hunger, combat, permadeath, a locked gate and discoverable key.
- A pet follows the last player who fed it; ownership clears on death or
  disconnect. Dead characters leave loot and bounded corpses, and other
  players can pick them up.
- Transactional SQLite world state, persistent seed, 30-second leases,
  bounded enemies/items/corpses and independent high-score tracking.
- Immediate controls and pseudonymous WHO display; no host, SSH credential
  or source-address exposure in gameplay.
- Automatic checks for 128 seeded maps, 128 complete model expeditions,
  concurrency, persistence, death, gear and pet transfer. Four concurrent
  local sessions and single-key PTY tests passed.
- v0.10.1 adds an explicit inventory with ration and pet actions, gentler
  hunger and combat pacing, safe replenishing food caches and free failed
  actions. Existing dungeon geometry and databases remain compatible.
- Pending: Docker SSH and measured collective resource caps, human
  difficulty balancing, and eventual multi-floor expansion. No rotation
  change or stable merge before deployment validation.

See [The Depths README](../src/games/the_depths/README.md).

## Milestone 4 — NetHack

v0.11.3 preview on `games/nethack`: official NetHack 3.6.7 tty engine
built from checksum-pinned source. Dedicated external adapter uses private
session files, Landlock ABI 3+ or Bubblewrap mount/PID isolation, a syscall
allowlist, bounded PTY bridging, and native score/depth tracking. The
upstream source and modified source accompany the Docker engine. The branch’s default roster is pinned to NetHack for plain SSH logins; UTC
rotation remains available for multi-game rosters. Shared CPU/memory/PID
settings remain unchanged. Local genuine engine, two concurrent sessions, sandbox probe and
PTY tests passed; actual container confinement, SSH,
measured resource ceilings, native multi-select dialogs and extended play
remain release gates. The movement hotfix skips the initial story prompt
and supports numeric keypad, vi and CSI/SS3 arrows simultaneously. Keypad
5 waits; 0 preserves explicit repeat counts. Fresh sessions use native
character naming and role/race/gender/alignment selection rather than a
preselected Valkyrie. The login screen displays the fictional Wizard of
Yendor challenge before character creation; it does not change real access. See [NetHack README](../src/games/nethack/README.md).


- `games/nethack`: use the official upstream under its
  [NetHack General Public License](https://nethack.org/common/license.html),
  pin a revision, preserve notices, comply with source obligations.
  Disable shell escape/suspend and any external command support as documented
  in the [Guidebook](https://nethack.org/v367/Guidebook.html); verify in a
  session-restricted sandbox. No shared filesystem with other players or
  management service. Track depth and score separately.
## Milestone 5 — Packet Paddle (v0.12.0 preview)

Original deterministic terminal paddle arena on `games/packet-paddle`.
First to seven points, directional returns, solo AI or transactional
two-player duels, independent scores, bounded transient rooms and
single-key menus/movement. The branch pins Packet Paddle for SSH testing.
101 Rust tests and genuine local PTY solo/four-player matchmaking tests
passed; real Docker SSH, measured resource ceilings and human balance
remain release gates. See [Packet Paddle README](../src/games/packet_paddle/README.md).

## Milestone 6 — Brute Force Bricks (v0.13.1 preview)

Original terminal brick-breaking game on `games/brute-force-bricks`.
The new model adds ~30 Hz substep physics, glide/stop, steel, combos,
multiball, timed power-ups and endless cycling original layouts. Existing
scores remain, but the balance and scoring have changed.
Revalidate the campaign, live SSH, human balance and collective resource
ceilings before stable integration.
See [Brute Force Bricks README](../src/games/brute_force_bricks/README.md).

## Block-Tarpit defensive opponents (v0.13.2 preview)

Five escalating session-local bot waves, then a master, with sustained
exceptional-play heuristic, centered warnings, 30 seconds of solo cooldown,
atomic real-duel precedence and bounded legal placement search. Current
thresholds and difficulty require live SSH and human balance testing.
See [Block-Tarpit README](../src/games/block_tarpit/README.md).

## Block-Tarpit v0.13.3 — cascade preview

Direct clears of four or more rows trigger recursive fragment gravity.
Additional rows score normally, and the chain sends one qualifying attack
without changing the ten special formation rules. Human and bot duels
share the same simulation. Live SSH cascade balance remains pending.

## Block-Tarpit v0.13.4 — cascade attacks and master test

Only exact quads advance the four-quad cycle. Clears of five or more
rows always send an exact-height special. Updated bot placement plans,
counterclockwise rotation, and a private real-time master pilot to
exercise the detector without forced warnings. Human balance and live SSH
testing remain pending.

## Block-Tarpit v0.13.5 — continuous play

The displayed 2000-row milestone is no longer an exit condition. Rows
continue to count after 2000, including during solo, multiplayer and
master-pilot play. Headers and sidebar use “rows”; game over and voluntary
disconnect are unchanged.

## Block-Tarpit v0.13.6 — endurance pilot and bot lab

Separate survival-first pilot, original aggressive master still available,
and all 11 configurations in a private, virtual-clock round-robin and solo
evaluation. Reports measure virtual survival, caps, pieces, rows, score
and attacks. Operator evaluation is pending; no tournament/survival runs
were executed locally.

## Next milestones

- `games/packet-crossing` (next),
  `games/port-invaders`: implement one original
  terminal title per branch, prioritizing deterministic time steps,
  accessible controls, original designs and bounded game state.
- `games/brogue-ce` and `games/angband`: audit upstream licenses and
  isolation, integrate only after the adapter and CI pattern is proven.

## Release gates for every new game

1. **Non-negotiable input gate:** test actual single-byte actions without Enter
   for every installed game, both directly and through a real SSH PTY. Reuse
   the shared terminal::run_with_io layer (external games bridge a private PTY); never use a line-input loop.
   Test success, death, quit, abrupt disconnect, Ctrl-C and input floods.
   `tests/test_live_keypress.py` is the common live regression check.
2. Verify fixed daily dispatch, same-date stability, UTC midnight rollover,
   and no mid-session game switching. An unsupported or missing game fails
   closed rather than opening a shell.
3. Verify shell-command attempts never execute on the host, session data
   isolation, restricted networking, CPU/memory/PID ceilings, and private
   source-IP logging. No new game may grant host access.
4. Exercise concurrent sessions and matchmaking/persistence where relevant.
5. Pin licenses and dependencies, record screenshots from real tests, and
   document what could not be tested. Merge after the gates pass.

## Planned rotation

The eventual roster rotates every UTC day in its configured list order,
not necessarily a fixed week. With eleven merged games the cycle is eleven
days. Schedule changes are intentionally explicit builds, not live
downloads. Stable main should receive each independently validated game. The current
preview is pinned to Block-Tarpit; restore seven-game UTC rotation only
after the release gates have been verified.

### v0.13.7 — Survivor adaptive pacing

- Slower solo test, faster defensive duel input. Operator tournament baseline analyzed; new results pending. No production tier changes.

### Block-Tarpit v0.13.8

Seer-derived three-ply Survivor and Divine Smite; initial 5% random legal
placements for Smite and Seer, with historical baselines in the bot lab.
Focused strategy tests passed in integration; new tournament pending.

### Block-Tarpit v0.13.9

15-second newcomer grace; focused Divine Smite calibration with CPU measurements. Live validation pending.

### Block-Tarpit v0.13.10

Calibrated Divine Smite: 60 ms, 0% dilution, baseline victory reward. 40/40 wins on eight seeds; projected processing CPU 1.99% of one core. Preserve historical 180 ms legacy profile. Live release validation pending.
