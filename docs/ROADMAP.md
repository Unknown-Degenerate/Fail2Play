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

Superhuman-play protection, five escalating session-local bot waves, a
master opponent and real-duel precedence. Live SSH and human balance
testing remain release gates. Operator bot exhibitions are available.
See [Block-Tarpit README](../src/games/block_tarpit/README.md).

## v0.14.0 — local load-test tooling and Brute Force Bricks expansion

Four non-roguelike adapters support isolated operator-only bot benchmarks,
sequential per-game CPU reports and configurable bot counts.
Brute Force Bricks has 24 original layouts and a charge/laser Sentinel boss.
Validate the benchmark under the actual Docker quota and complete a real
human campaign/boss before stable integration.
See [bot benchmark guide](BOT-BENCHMARK.md).

## Milestone 7 — Packet Crossing (v0.15.0 preview)

Original 12-stage traffic avoidance campaign on `games/packet-crossing`.
Three lives, progressively faster lanes, relay checkpoints, destination gates,
independent scores, immediate controls and bounded local bot route planning.
The branch pins Packet Crossing for testing and extends the sequential CPU
benchmark to five non-roguelikes. 132 Rust tests and the local release build,
all seven native-adapter PTY checks, eight legal bot campaigns and five
three-bot benchmark runs passed. Docker SSH, resource ceilings and human
balance remain pending. See [Packet Crossing README](../src/games/packet_crossing/README.md).

## v0.15.1 — Packet Crossing campaign expansion

36 original stages in six chapters with traffic convoys, moving rafts,
currents, pulsed lanes, dividers with narrowing openings and a narrower
final gate. Bounded planning uses the same transitions as the player.
Existing score rows and SQLite schema remain unchanged. Verified locally:
135 passing Rust tests, 512 complete seeded campaigns, release build,
local PTY tests and bot benchmark smoke. Human balance, live SSH
and collective resource validation remain release gates.

[Block-Tarpit multiplayer netcode assessment](BLOCK-TARPIT-NETCODE.md)
recommends measuring and improving authoritative event delivery before
considering rollback. No multiplayer architecture change in v0.15.1.

## Milestone 8 — Port Invaders (v0.16.0 preview)

An original 18-wave terminal formation shooter with three core encounters,
armored and relay enemies, bounded projectiles, defensive pulses, immediate
controls and independent scores. The six non-roguelikes support local bot
load testing. Eight complete model campaigns, 149 Rust tests, release build
and local PTY and benchmark regressions passed. Pending human balance and
real Docker SSH/resource validation.
See [Port Invaders README](../src/games/port_invaders/README.md).

Block-Tarpit adds quad-triggered recursive fragment gravity, with full
cascade scoring and a single qualifying attack per lock. Ordinary clears,
human-duel precedence and defensive bots remain.

### v0.16.1 — arcade refinements
- Exact four-row clears alone advance the quad cycle; larger cascades
  send an exact-height special. Transactional queues preserve requested heights.
- Counterclockwise rotation and updated bot planning, private live master test.
- Port Invaders: original animated terminal sprites, destructible bunkers,
  600 ms laser recharge with two in-flight shots, progressive fleet acceleration.
- 156 Rust tests passed, eight automated Port Invaders campaigns completed.
  Docker SSH validation and human difficulty tuning remain outstanding.

### v0.16.2 — continuous Block-Tarpit and held-space firing

- Block-Tarpit: display “2000 rows for release” and ROWS counters. Crossing
  the milestone does not end play or reset the counters; independent
  duels and defensive opponents continue normally.
- Port Invaders: hold Space for repeat-driven auto-fire without changing
  the 600 ms recharge or two-projectile cap. F, W and 8 still fire
  individual requests. PTYs lack physical key-up events; the repeat
  lease expires after 250 ms of silence.

### v0.16.3 — expanded Port Invaders and private bot lab

- 30 waves, three motherships and three command centers; progressive enemy
  abilities, diving supply couriers and persistent destructible bunkers.
- Separate endurance pilot. Divine Smite and the real defense system remain
  unchanged. Operator-only round-robin and solo [bot lab](BLOCK-TARPIT-BOT-LAB.md)
  reports virtual survival, time-censoring, scoring and attacks.
- 16 focused Port Invaders tests passed. No round-robin, survival or complete
  expanded campaign evaluations were run locally; collect operator reports.

## Next milestones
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
downloads. Stable main should receive each independently validated game. The integration candidate lists all eleven IDs; dedicated development
branches pin the game under test. Promote only after release gates pass.

### v0.17.0 — Brogue CE adapter preview

- Pinned v1.14.1 terminal build, private PTY and state, native score parser.
- Upstream build and SSH gameplay gates are pending; do not deploy publicly yet.
- Test roster pins brogue-ce. Angband follows in its own branch.

### v0.18.0 — Angband adapter preview

- Pinned 4.2.5 curses build, private resource aliases and score parsing; both external games retain separate adapters and README files.
- Native engine build, complete campaign, SSH movement, isolation and score import remain release gates.
- Test roster pins angband.

### Eleven-game integration candidate

The full UTC schedule is implemented in the integration branch. The
readiness audit is in [RELEASE-REVIEW.md](RELEASE-REVIEW.md). Do not merge to
main until the listed gates pass. The original per-game documentation is retained.

### v0.18.1 integration follow-up

- Survivor: Seer-derived three-ply strategy, existing adaptive pacing.
- Divine Smite: victory-focused three-ply strategy; Seer and Smite start
  at 5% random legal placements, with local comparison baselines.
- Carousel: exchange slots 7 (Brogue CE) and 10 (Brute Force Bricks).
- Angband: explicit private directories to avoid the upstream home lookup.
- Operator confirmed Brogue CE and rotation work; repeat native Angband
  startup and run the new bot tournament before promoting to main.

### v1.0.0-rc.1

Packet Paddle begins with AI and registers eligible sessions at 30 seconds;
Block-Tarpit waits 15 seconds before allowing human or defensive pairing.
The Smite sweep measures CPU cost and duel strength before final balancing.
Operator confirmed all eleven games launch and the carousel works, but
the new timings and full deployment still require release validation.
See [release review](RELEASE-REVIEW.md).

### v1.0.0-rc.2

- Select Divine Smite at 60 ms, 0% noise, baseline victory weighting:
  40/40 wins (960 total calibration and independent-validation duels).
- Retain legacy cadence for comparison and align lab stage six with live
  whole-piece timing. Projected Smite processing: 1.99% of one CPU.
- RC1 GitHub Actions passed Rust, NetHack and all eight built-in SSH
  jobs; Brogue CE and Angband confinement probes failed. Do not tag stable
  until both native probes, full matrix and deployment gates pass.

### v1.0.0-rc.3

- Operator RC2 release build and both native confinement probes passed.
- RC2 GitHub Actions run 50544314807 failed both native probes at
  tcgetattr on Ubuntu 26.04. Support the four Linux termios2 requests
  used by glibc 2.42 and newer while retaining the legacy requests.
- Explicitly test all four termios2 requests and denial of TIOCSTI and
  TIOCLINUX. Keep filesystem, network, process and other syscall restrictions.
- RC3 CI passed all 12 jobs (50544909584), including all eleven game containers.
- Operator confirmed the 10% cgroup setting and six 32-bot workloads, all
  active and zero errors; maximum measured adapter load 0.354% host CPU.
- Existing database backup/restart verification and deployment-specific gates
  remain before stable promotion. No further games or bot calibration planned
  for v1.0.

### v1.0.0 — release promotion

All eleven games, independent adapters, daily UTC carousel, dedicated READMEs
and development branches are retained. RC3 passed all twelve CI jobs. Six
32-bot Docker benchmarks completed with zero errors; the operator verified the
10% cgroup quota and all three SQLite databases across restart. Full
public deployment, historical-world migrations where applicable and
long-duration/campaign balancing remain distinct verification tasks. No
additional games are required for v1.0. Tag after green CI on the exact
main release commit.

### Optional deployment research (post-v1.0)

- [x] Standalone rootless Compose profile, guarded launcher, and offline contracts.
- [x] Document gVisor compatibility requirements and prepare native runtime probes.
- [x] Operator verified runc service startup, three native isolation probes,
  loopback listener and matching host fingerprint.
- [x] Verified container quota (2.20 logical CPUs), memory and PID limits,
  and configured dedicated user-slice CPU quota on 22 logical CPUs.
- [x] Six sequential rootless 32-bot runs with zero reported errors;
  maximum reported game CPU load 0.284% of the host.
- [x] Verified all 11 UTC slots twice, all three existing database contents
  and SSH host key across service removal/recreation.
- [x] Verified denial to one controlled IPv4 host listener with positive control.
- [x] Rootless runc SSH matrix: all eleven started and exited cleanly;
  single-key actions for eight built-ins and native NetHack character creation
  and keypad displacement. The original host key and database dumps were unchanged.
- [ ] Brogue CE and Angband native movement/complete campaigns (startup/exit only tested).
- [x] Remote command denial, direct/remote TCP forwarding rejection, effective
  forwarding policy and controlled IPv4 egress/loopback-alias isolation.
- [x] Whole dedicated user-slice resource measurement: six sequential 32-bot
  workloads, 0.195% average host CPU, highest workload average 0.260%, zero
  errors/throttling. Post-run memory largely file cache; parent memory/task
  hardening remains distinct from the verified container limits.
- [ ] Non-loopback IPv6 and second-device LAN ingress (skipped), additional
  controlled peer egress, concurrent SSH load, parent-slice memory/task
  pressure, host performance and storage gates.
- [ ] gVisor native confinement, SSH, all games and performance without
  relaxing policy. Blocked at OCI startup by the upstream systemd-cgroup
  authentication error.
- [ ] Evaluate private VM deployment separately before any public exposure.

See [rootless deployment](ROOTLESS-DEPLOYMENT.md) and [gVisor compatibility](GVISOR-COMPATIBILITY.md).
