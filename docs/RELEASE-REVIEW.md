# Release review — eleven-game integration preview (2026-12-19)

Do not deploy publicly until the release checklist is completed. The remote main
was v0.7.0 at eec20991bfeddd42fcd7a0896edeec897a574e68, two registered games.
The remote Port Invaders v0.16.3 tree was the latest cumulative nine-game
implementation. This preview adds two explicitly licensed native engines and
the complete daily roster without merging main or changing published branches.

## Branch reconciliation

Comparisons against remote main (ahead/behind commit counts, not unique game
features; inspected via GitHub):

| Branch | Ahead | Behind | Notes |
|---|---:|---:|---|
| games/rogue-access | 8 | 4 | Included in cumulative port preview |
| games/the-counter | 12 | 4 | Included; branch-only README changes |
| games/the-depths | 12 | 4 | Included; branch-only README changes |
| games/nethack | 13 | 4 | Included; branch-only README changes |
| games/packet-paddle | 0 | 5 | Remote stale, implementation exists in cumulative branch |
| games/brute-force-bricks | 16 | 4 | Included; branch README differences |
| games/block-tarpit | 21 | 4 | Parallel branch; compare source blobs |
| games/local-bot-loadtest | 18 | 4 | Included; branch README differences |
| games/packet-crossing | 20 | 4 | Included; branch-only README changes |
| games/port-invaders | 23 | 4 | Latest cumulative preview |
| games/brogue-ce | 0 | 5 | Initially placeholder; apply adapter patch |
| games/angband | 0 | 5 | Initially placeholder; apply adapter patch |

Main's four divergent commits touched only the root README; retain its measured
CPU results. A direct main fast-forward is impossible. The separate Block-Tarpit
branch differed in Cargo version, roadmap/root README and the Block-Tarpit
module/README, but matching blobs were confirmed for match schema, bot, cascade,
defense, garbage, multiplayer, garbage docs and related tests. The module diff
was the cumulative branch's load benchmark hook; preserve it. The older
packet-paddle branch needs reconciliation with any local unpublished commits;
do not reset it. Use git log --left-right and git diff before updating.

Promote in a reviewed integration branch, not by force-pushing every old
branch. Individual games already share cumulative history; use per-game
validation gates and review the existing ancestry, rather than merging old
snapshots over newer implementations. Keep each game README at
src/games/<game>/README.md, retain docs/ directory, and resolve the root README
conflict deliberately. Keep the remote branches as development histories.
If enforcing separate historical merges, create reviewed staged PRs from the
cumulative commits in chronological order; avoid duplicate cherry-picks.
Do not make main the production branch until CI and live gates pass.

## Game release matrix

| Game | What still needs real verification |
|---|---|
| Block-Tarpit | 2–4 real SSH players, vanish zone and cascades, disconnect/rejoin, exact-height garbage, both rotations, endless post-2000 play, adaptive pilot and defensive rounds; rollback netcode remains design-only |
| Rogue Access | Full campaign, equipment and resource balance, score persistence |
| The Counter | Transactional shared movement, all 474 original level solutions, level advance/reset/cooldown, migration from older databases |
| The Depths | Multiplayer combat and loot, inventory/feeding, pet ownership, hunger balance, death and long world persistence |
| NetHack | Native engine install/character creation and keypad/vi input, real complete score, private save state, sandbox |
| Packet Paddle | Both local/remote modes, matchmaking/detach, scoring and input |
| Brute Force Bricks | Full campaign/boss powers, charge/laser interactions, endless behavior |
| Packet Crossing | Complete 36-stage traffic/water campaign, difficulty curve, held/repeat input |
| Port Invaders | All 30 waves, six boss encounters, collision/shield repair, hold Space/recharge, final score |
| Brogue CE | Actual pinned upstream build, minimum screen, single-key movement, score import, end-to-end native sandbox |
| Angband | Actual pinned upstream build, UTF-8 and character birth, single-key movement, score import, end-to-end native sandbox |

## Integration gates

- [ ] Actual upstream NetHack, Brogue CE, Angband builds and licensing source
  availability. Rust compilation and static probe tests are not native gameplay.
- [ ] All single-game SSH matrix jobs (including native launch, gameplay action,
  Ctrl-C, remote-command rejection and abrupt disconnect). Test as visitor, not root.
- [ ] Persistent schema migrations with copies of actual old databases; backup
  before start; never run docker compose down -v. Check every scoreboard.
- [ ] Verify every game over real UTC boundary; new login picks next game while
  existing sessions continue. Unit/CLI tests simulate timestamps without set-date.
- [ ] Check 2/3/4+ simultaneous players; bounded /tmp (8 MiB shared), /run,
  memory (128 MiB shared), PID cap (64), DB disk growth, output queues, native
  file size limits. Increase bounded capacity only if measured, not by removing caps.
- [ ] Validate aggregate cgroup CPU <= 10% of host, including SSH transport,
  native games and score persistence. Existing bot measurements are not proof
  of all eleven on this release. Measure Minecraft TPS/MSPT during concurrent load.
- [ ] Confinement audit: both sandbox routes, no host file/credentials, no network,
  no shell, no cross-session state, no unsafe control sequences or escape handling.
  Native upstream engines are not yet confirmed usable under the exact seccomp
  allowlist. Fail closed; never grant privileged mode or disable the sandbox.
- [ ] Source IP privacy/retention, storage exhaustion, connection floods and
  security update process. Prefer dedicated VM or separate physical host.
- [ ] Validate IPv4/IPv6 binding and verify the real management service is isolated.
- [ ] Verify host keys across restart/recreation; decoy host key currently
  generated under /run, so recreation changes the key.
- [ ] Preserve notices/source for linked static dependencies and GPL/AGPL
  upstream binaries, publish source offer where applicable.
- [ ] Check CI on the exact integration commit; review merge conflict diff, then PR
  into main, tag a stable version only after all gates pass.

## UTC carousel

The full roster is in rotation.conf. One game per UTC date, index
`(UnixSeconds / 86400) % 11`. No cron or daily container restart. Select once
at login. Existing sessions remain on their original game.

```sh
cargo test --locked rotation::
cargo build --release --locked
python3 tests/test_carousel.py
target/release/fail2play --today
for i in $(seq 0 10); do
  target/release/fail2play --today-at "$((i * 86400))"
done
```

The test checks two full cycles, boundaries, timezone independence and actual
current day. This does not prove live SSH across midnight. To test one game,
on its development branch set rotation.conf to one registered ID and rebuild;
do not modify host time. Restore the full eleven-line roster on integration.
The local --today-at command is diagnostic only and never launches a game.

## Checks performed for this candidate

- Rust dispatcher and both external adapter modules compile in release mode
  with the locked dependency set.
- Four native score parser fixture tests passed.
- Each static external confinement probe passed: private file write, actual
  single-byte read without newline, host file/outside write rejection, network
  socket, fork and inherited secret rejection. This exercises the adapter
  with a benign stand-in binary, not actual upstream gameplay. The exact
  production kernel/container fallback route is still unverified.
- All five rotation tests passed; CLI test visited all eleven slots over two
  cycles, checked midnight boundaries and non-UTC TZ selection.
- The provided bot reports were analyzed; no new round-robin/survival campaign
  was run here. Re-run locally to evaluate the adaptive pacing.
- Native upstream downloads were unavailable and Docker is not installed in
  the development execution environment. No native engine build or live
  Docker SSH test is claimed.
- Bounded offline suite: 163 Rust tests passed, one ignored, seven long
  bot/campaign tests filtered out. All eight built-in direct PTY gameplay
  tests passed (single-byte action and restored terminal). The pre-existing
  structural rotation test initially caught an extra selector call in the
  diagnostic path; fixed to share one dispatch call, then all three structural
  tests passed.

## v0.18.1 follow-up

The operator confirmed Brogue CE starts and plays and daily rotation works.
Angband failed at native startup with `Cannot create '/Angband'`; explicit
private paths now avoid home lookup. Real Angband startup needs retesting.

- Three focused bot strategy/legality tests passed.
- Five rotation tests, three structural rotation tests, and the two-cycle
  eleven-slot carousel CLI test passed after the slot 7/10 exchange.
- The Angband static sandbox probe passed with the explicit directory
  arguments and a private score write. This is not a native campaign test.
- New tournament and aggregate CPU measurements remain pending.

## v1.0.0-rc.1 release preparation

- Operator confirmed Brogue CE, Angband private-directory startup and UTC rotation.
- Remote integration fcccb452; remote main eec20991 diverged by four commits.
  Merge into main only by reviewed PR; preserve all eleven game READMEs,
  measured historical CPU notes and documentation. Do not force-push.
- Audited all 15 remote branches: every root README exists. Packet Paddle
  was still a preimplementation placeholder at 4cc4003. Its original
  implementation 5ae3415 is a descendant and contains its dedicated README;
  fast-forward that branch to the historical implementation, then apply
  the RC paddle backport and test. Preserve archived block-tarpit.
- RC changes: 30-second Packet Paddle practice; 15-second Block-Tarpit
  solo grace, then the usual two-second human intro.
- [ ] Compile/test exact RC; real PTY automatic pairing and early-quit tests.
- [x] Run Smite parameter/CPU sweep and independent-seed validation (960 duels).
- [ ] Test calibrated live defensive opponents and cgroup CPU quota.
- [ ] Complete remaining integration gates above; confirm each game in the
  Docker SSH matrix, licensing, database backup/migration and rollback.
- [ ] Historical RC1 gate: promote reviewed code after release validation,
  check exact merge commit CI, then tag; public deployment is a separate gate.

## v1.0.0-rc.2 follow-up

The remote RC1 commit cfa292297cc6e5a0cba24a431a3ba010f0ef2e8d matches the
development tree; Packet Paddle and Block-Tarpit dedicated branches are
also updated. Main remains eec20991 and must be merged through review.

- Operator CSV reports: 40/40 wins for 60 ms, 0% dilution, standard victory
  reward; 25/25 on five independent validation seeds. See
  [Smite calibration details](BLOCK-TARPIT-BOT-LAB.md).
- [x] RC1 GitHub Actions Rust job, eight built-in game container jobs,
  and NetHack job succeeded.
- [ ] CI run 50538602391 failed the local confinement probes in the Brogue
  CE and Angband jobs before their container SSH steps. Both probes now
  include failure-stage messages; investigate the exact failure without
  weakening confinement. Native launch on the operator host is not proof
  of sandbox compatibility across CI hosts.
- [ ] RC2 exact compile, regression test and full CI run; live aggregate
  resource, persistence, licensing and deployment validation still pending.
- [ ] Merge into main and tag v1.0.0 only after these gates pass.

## v1.0.0-rc.3 follow-up

- [x] Operator RC2 release compilation and Brogue CE and Angband
  confinement probes passed (operator report, 2026-12-19).
- [ ] RC2 CI run 50544314807 failed both native confinement probes at
  stage 18 (tcgetattr); Ubuntu 26.04 uses the newer glibc termios interface.
  glibc 2.42 changed tcgetattr/tcsetattr to use TCGETS2 and TCSETS2 variants.
  RC3 narrowly permits these four terminal-attribute requests alongside the
  legacy requests. No socket, process, filesystem or arbitrary ioctl allowance
  was added. See the upstream change:
  https://sourceware.org/pipermail/glibc-cvs/2025q2/088702.html
- [x] RC3 exact commit ba5dfa6a82a5ec03b8449d1e7f6eee778d35f904:
  [CI run 50544909584](https://github.com/Unknown-Degenerate/Fail2Play/actions/runs/50544909584)
  completed successfully, 12/12 jobs (Rust, eight built-in container SSH games,
  and three native engine jobs). Both native confinement probes passed after
  the termios2 correction.
- [x] Operator confirmed the 2.20-core hard cgroup quota on 22 logical CPUs
  and completed six 32-bot, 60-second in-container runs with zero errors.
  Peak measured game-adapter CPU was 0.354% of host. All 192 requested bots
  were active across the sequential workloads. See [benchmark results](BOT-BENCHMARK.md).
- [ ] Whole-service CPU/SSH and Minecraft impact on the target deployment;
  a game-adapter benchmark is not whole-container usage sampling.
- [x] Operator verified actual SQLite data and persistence on the idle
  service, including all three databases after initializing both shared worlds.
  Offline schema migration fixtures passed in RC3 CI.

## Backups and final promotion

Run from the repository, against the existing idle test service:

```sh
python3 tests/test_verify_persistence.py
python3 scripts/verify-persistence.py --restart
```

The script checks actual SQLite online backups, including committed WAL data,
in a private directory under ~/Fail2Play-backups. It checks schema, counts,
integrity, and logical equality across an optional service restart. It
does not export IP-linked rows to the terminal, modify source databases, or
delete named volumes. A world database that does not exist is explicitly
skipped; open the corresponding game once if that state must be validated.
Do not restart while visitors are connected. Ephemeral matchmaking is
intentionally not backed up. Backup files contain private player data.
The restart comparison does not prove migration of an actual older world;
retain pre-upgrade backups and test old schema copies separately.

Main is still eec20991, four README-only commits ahead of the common ancestor,
30 commits behind the RC3 integration branch (checked at RC3). The new root
README keeps main's historical measurements in BOT-BENCHMARK.md. Review
the intentional README resolution when merging; retain all game branches.

The v1.0 source release scope is a controlled local/private installation,
not approval for public network exposure. Public deployment, real SSH
separation, stable decoy host keys, redistribution licensing/source obligations,
Minecraft performance and other site-specific security gates must be verified
independently. Do not publish binary images before resolving distribution
obligations. Green CI and adapter benchmarks do not certify those gates.

## v1.0.0 promotion evidence (2026-12-19)

- [x] RC3 exact source and all 12 GitHub Actions jobs:
  https://github.com/Unknown-Degenerate/Fail2Play/actions/runs/50544909584
- [x] Operator ran all six 32-bot Docker workloads with zero worker errors;
  confirmed the 2.20-core cgroup cap (10% of 22 logical CPUs).
- [x] Integration commit e5a876459ddaf41d1a6fdc4845d6d67cf4f6efe9 also
  completed all 12 jobs: https://github.com/Unknown-Degenerate/Fail2Play/actions/runs/50547690152
- [x] Operator ran four backup-tool tests and backed up and checked all three
  SQLite databases before and after restart. All logical contents matched.
  High scores: one legacy record, three per-game records. Counter schema v3:
  one room, two crates, complete 474-entry order, one reset record. Depths
  schema v1: one world, five enemies, seven item rows. Both shared worlds
  were freshly initialized for the test, not upgraded historical worlds.
- [x] All eleven game READMEs and the UTC roster are retained.
- [ ] Verify the exact v1.0.0 merge/release commit in CI before tagging.
- [ ] Separate public deployment checks and historical-world upgrade
  verification where such databases exist. Full campaign balance, long-running
  service load and public-site security are not claimed as exhaustively tested.

No game logic, DB schema, CPU limits or dependency versions were changed for
this promotion. The package and lockfile version changed to 1.0.0.
