# Local bot load testing

The CLI can launch user-selected numbers of locally controlled game sessions
for each of the six built-in, non-roguelike games: Block-Tarpit, The Counter,
Packet Paddle, Brute Force Bricks, Packet Crossing and Port Invaders. Rogue Access, The Depths and the three upstream engines are excluded. No SSH client can invoke this mode: the SSH
wrapper passes no arguments, and the benchmark rejects SSH_CONNECTION.

## Commands

```sh
cargo build --release --locked
target/release/fail2play --benchmark all --bots 8 --seconds 60
target/release/fail2play --benchmark block-tarpit --bots 16 --seconds 120
```

`all` runs the six games in sequence, never concurrently. Counts from
1 to 256 and durations from 1 to 3600 seconds are supported; the OS/container
may admit fewer threads. Use at least 5 seconds (prefer 60–120) to avoid
measuring the matchmaking introduction alone. For local shell testing over an already-authorized administrative SSH login,
run the command with `env -u SSH_CONNECTION` (never expose the CLI to game
clients). The command returns an error
if any requested worker could not start, never reached input activity,
or reported a session error; the JSON report still records partial results.

For example, on the isolated Docker server after rebuilding:

```sh
./start.sh
docker compose exec -T fail2play /usr/local/bin/fail2play \
  --benchmark all --bots 16 --seconds 60 --report-dir /data/benchmarks
docker compose exec -T fail2play ls -l /data/benchmarks
```

The existing service-level CPU quota applies collectively to live sessions
and these bot threads. Use an idle test deployment rather than burdening
live users; high counts may hit the 64-PID container or memory limit. A
separate test deployment can use its own volume. Never remove the existing
score volume to run the test.

## What is exercised?

Each worker runs the actual game adapter, with paced legal inputs or
equivalent game actions and the real renderer writing into a counting sink.
It restarts a finished session until the common deadline. The bots are
load-generators, not guaranteed perfect puzzle solvers.

- Block-Tarpit: legal rotation, horizontal and hard-drop plans; matchmaking,
  attacks and local defensive bots use the ordinary session code.
- The Counter: legal movements and heuristic crate pushes in shared rooms
  of up to eight bots. Extra bots use another isolated test room.
- Packet Paddle: bot versus bot duels, up to 16 arenas per test database;
  a final unpaired bot plays the normal solo AI.
- Brute Force Bricks: steering, serving, charge and laser activation under
  the real physics and frame pacing.
- Packet Crossing: time-expanded route planning with a search limit and legal steps through
  the live traffic model, using the normal renderer and 100 ms frame pacing.
- Port Invaders: legal movement, lasers and defensive pulses with the
  actual projectile/formation simulation and terminal rendering.

All test databases are private temporary files, removed at the end of each
game. Score recording is disabled. Test users do not enter the production
matchmaking registry or alter any existing room, ranking or configuration.

## Interpreting the report

One unique JSON file per game/count is written into `benchmarks/` by
default or the explicit `--report-dir`. The path should be writable by the
local test account. In the Docker example the files persist in the data volume.

- `requested_bots`, `started_bots`, `active_bots`, `spawn_failed` and
  `worker_errors`: requested versus actually exercised sessions.
- `cpu_seconds`: Linux process CPU time (user and kernel, every thread),
  including bot planning, game logic, SQLite and rendering. No remote SSH
  encryption, network transport, PTY writer, score storage or sshd CPU is
  included.
- `wall_seconds`: full measured run, including worker shutdown.
- `cpu_percent_one_core`: 100 × CPU seconds / wall seconds, where 100%
  represents one fully utilized logical core. Can exceed 100% on a host.
- `cpu_percent_host`: the preceding figure divided by the host-online
  logical core count (the same basis used by start.sh).
- `cgroup_quota_cores` and `cpu_percent_quota`: visible cgroup v2 CPU quota
  and percentage consumed, if available.
- `cpu_seconds_per_started_bot`: collective CPU time divided by started
  worker count, not individual thread profiling.
- `sessions`, `actions`, `rendered_frames`, `rendered_bytes`: workload
  counters. Actions count attempted decisions, not guaranteed successful
  movements.

Raw host testing is not capped by Docker's 10% policy. Use the Docker
command to observe behavior under the service quota. A separate
whole-container measurement is needed to verify the complete SSH service's
aggregate CPU and memory use; this in-process test is not that measurement.

## RC3 measurements — 2026-12-19

The verified Docker CPU quota was 10% (2.2 logical CPUs on the
22-CPU test host). Each game had 32 requested, started and active bots;
zero errors in all six runs. Games ran one at a time, not concurrently.

| Game | Wall s | CPU s | One core | Host CPU |
|---|---:|---:|---:|---:|
| Block-Tarpit | 60.179 | 2.976 | 4.95% | 0.225% |
| The Counter | 60.057 | 4.130 | 6.88% | 0.313% |
| Packet Paddle | 60.503 | 4.082 | 6.75% | 0.307% |
| Brute Force Bricks | 60.005 | 4.668 | 7.78% | 0.354% |
| Packet Crossing | 60.004 | 1.723 | 2.87% | 0.131% |
| Port Invaders | 60.004 | 1.703 | 2.84% | 0.129% |

These figures come from the reported process CPU clock, not a cgroup
usage sampling interval. The cgroup setting itself was verified.
Native roguelikes, live SSH encryption/transport, production score writes,
and overall host performance are not measured by these results.

Historical v0.14.0 (28 runs without worker errors on the same 22-logical-CPU
host; 32 bots each): Block-Tarpit 0.31%, The Counter 0.37%,
Packet Paddle 0.37%, Brute Force Bricks 0.19% host CPU.


Separate Packet Crossing smoke test: 32 bots ran for 15 seconds, using
0.253 CPU seconds (1.68% of one logical CPU, 0.187% of the test host).
All workers were active with no worker errors. This short run did not
cover a full campaign or SSH.

## Rootless CPU comparison — 2026-12-19


The earlier v1.0 measurements and rootless measurements both report game
benchmark process CPU, normalized by 22 online logical CPUs. Each is a
single 60-second run with 32 bots per game. These do not measure whole-host
or complete daemon/slice overhead, memory pressure, or latency; they do not
establish a statistically significant performance difference.

| Game | Earlier rootful host CPU | Rootless CPU seconds / elapsed seconds | Rootless reported host CPU | Errors |
|---|---:|---:|---:|---:|
| Block-Tarpit | 0.225% | 3.055 / 60.202 | 0.231% | 0 |
| The Counter | 0.313% | 3.758 / 60.058 | 0.284% | 0 |
| Packet Paddle | 0.307% | 3.111 / 60.503 | 0.234% | 0 |
| Brute Force Bricks | 0.354% | 2.648 / 60.002 | 0.201% | 0 |
| Packet Crossing | 0.131% | 1.471 / 60.005 | 0.111% | 0 |
| Port Invaders | 0.129% | 1.176 / 60.003 | 0.089% | 0 |

Repeat measurements on the actual target server before drawing a conclusion
about host performance. Raw benchmark reports and database/host-key
identifiers remain private; no source IPs, database dumps or keys are
published here.

## Whole-account resource measurement — rootless runc


A separate test run sampled the dedicated user slice, including its
runtime helpers. All six games ran sequentially with 32 internal bots each,
not 192 concurrent bots or 32 SSH connections. The cgroup CPU quota was
2.2 logical CPUs (10% of the 22-CPU test host).

| Game | Sample wall s | Slice CPU s | Host CPU | CPU-throttled periods |
|---|---:|---:|---:|---:|
| Block-Tarpit | 61.027 | 3.064 | 0.228% | 0 |
| The Counter | 61.026 | 3.485 | 0.260% | 0 |
| Packet Paddle | 61.027 | 3.102 | 0.231% | 0 |
| Brute Force Bricks | 61.031 | 3.022 | 0.225% | 0 |
| Packet Crossing | 61.038 | 1.618 | 0.120% | 0 |
| Port Invaders | 61.038 | 1.457 | 0.109% | 0 |

Totals: 15.748 CPU-seconds over 366.186 wall-seconds, or 0.195% of host
CPU capacity averaged over the full run. Highest workload-average CPU was
0.260% of host (2.60% of the allowed CPU capacity). All 192 requested bot
slots were active, with zero reported errors. This scope includes the
dedicated slice's descendants, not external SSH client work or all kernel
and unrelated host overhead.

The [rootless deployment report](ROOTLESS-DEPLOYMENT.md#whole-account-resource-measurement)
records memory, task counts and remaining resource gates. For Block-Tarpit
defense-specific CPU projections and duel calibration, refer to the
[bot lab](BLOCK-TARPIT-BOT-LAB.md#calibration-and-validation-v100-rc2).
