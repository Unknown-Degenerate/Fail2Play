# Optional rootless deployment — v1.0 development preview

**Private testing only.** This is an independent Compose project; the stable
Compose file, game rules, carousel, SSH configuration and volume remain
unchanged. No VM is required, but rootless containers still share the host
kernel. For a public decoy on a host with important workloads, a separate
VM remains the preferred boundary. Do not add public IPv4/IPv6 port mappings
or redirect real SSH to this profile.

## What the profile does

- Dedicated unprivileged host account and local rootless daemon; never use
  the host's rootful Docker socket or give the account administrator access.
- Read-only root filesystem; bounded noexec/nosuid/nodev temporary mounts;
  only the capabilities required for sshd and initialization; default seccomp
  plus no-new-privileges. Native-game restrictions are unchanged.
- Fresh per-runtime score and private SSH host-key volumes. No unrelated data,
  real SSH keys, host directories, devices or Docker socket mounts.
- IPv4 loopback port 2222 only; SSH forwarding remains disabled.
- One running container, 10% of online logical host cores across all its
  sessions, 128 MiB RAM, no swap, 64 PIDs, bounded container logs.
- Host UID-based IPv4/IPv6 egress guard, with host-loopback access disabled
  by RootlessKit, and a launcher that checks the guard and container limits.
- No automatic restart: the administrator must restore and verify the
  firewall before starting after reboot. No implicit pull or build at start.

The container CPU cap does not independently cap all host-side Docker,
RootlessKit and slirp4netns helper work. Measure the dedicated account and its
systemd user slice as well; if needed set a host-side systemd CPUQuota for
the dedicated user slice (80% of one logical CPU on an eight-core host;
220% on a 22-core host). As the administrator, for the eight-core example:

```sh
sudo systemctl set-property "user-$(id -u fail2play).slice" CPUQuota=80%
sudo systemctl show "user-$(id -u fail2play).slice" -p CPUQuotaPerSecUSec
```

This applies only to the dedicated account; verify all daemon/network helpers
are in its slice and measure actual load. Do not assume the previous v1.0 game benchmarks
measure this profile. Disk usage of score volumes and image storage is not
hard-capped by this profile; use a dedicated bounded filesystem or VM.

## 1. Install prerequisites as administrator

Use a supported Linux system with cgroup v2, systemd user services,
unprivileged user namespaces and a recent Docker Engine/Compose.
Consult [Docker rootless installation](https://docs.docker.com/engine/security/rootless/)
and [rootless troubleshooting](https://docs.docker.com/engine/security/rootless/troubleshoot/).
Install rootless extras, uidmap/newuidmap/newgidmap, slirp4netns, nftables
and a compiler with static libc support for the probes.

On a fresh dedicated account only:

```sh
sudo useradd -m -s /bin/bash fail2play
id fail2play
grep '^fail2play:' /etc/subuid /etc/subgid
sudo loginctl enable-linger fail2play
```

Ensure each subordinate range includes at least 65536 non-overlapping IDs.
Do not add this account to docker, sudo, wheel, libvirt or other privileged
groups. Do not use it for real SSH administration, secrets, or other
workloads. Keep a separate administrator-owned checkout of this
revision for the firewall script. Use a genuine local login/session as
fail2play (for example via an administrator's `machinectl shell fail2play@`
if available); do NOT grant it SSH login on the real administration service.

## 2. Prepare the dedicated rootless daemon

Run the following **as fail2play**, in its own session with XDG_RUNTIME_DIR
set by the login manager:

```sh
dockerd-rootless-setuptool.sh install
systemctl --user edit docker.service
```

Add the following service drop-in (retain other existing settings):

```ini
[Service]
Environment=DOCKERD_ROOTLESS_ROOTLESSKIT_NET=slirp4netns
Environment=DOCKERD_ROOTLESS_ROOTLESSKIT_PORT_DRIVER=slirp4netns
Environment=DOCKERD_ROOTLESS_ROOTLESSKIT_DISABLE_HOST_LOOPBACK=true
```

```sh
systemctl --user daemon-reload
systemctl --user restart docker.service
docker --host "unix:///run/user/$(id -u)/docker.sock" info
```

Require rootless security options, cgroup v2 and systemd cgroup driver.
If resource controllers are missing, follow Docker/systemd's supported
[delegation instructions](https://docs.docker.com/engine/security/rootless/tips/#limiting-resources) rather than disabling enforcement.
If the rootful Docker daemon is already running, the official rootless
installer also supports `dockerd-rootless-setuptool.sh install --force`; this
leaves the original daemon in place. Do not share its socket. RootlessKit's
slirp4netns port driver supports source IP propagation for IPv4; actual
client address behavior must still be tested. This profile is loopback-only
and its egress guard must not be used as a claim of full network isolation.

Clone the verified deployment branch into this dedicated account. Build
while the daemon has network access, before installing the egress guard,
with **no other containers running**:

```sh
git clone --branch deployment/rootless https://github.com/Unknown-Degenerate/Fail2Play.git
cd Fail2Play
python3 tests/test_rootless_profile.py
python3 scripts/rootless-deploy.py build
```

The build uses the existing native-engine build steps; it can consume more
resources than gameplay. Schedule it away from other resource-intensive workloads.
Never run a build while the decoy is accepting sessions.

## 3. Install the guard and run live tests

From a DIFFERENT administrator account and the **administrator-owned**
checkout, review the script then run:

```sh
sudo sh scripts/rootless-netguard.sh install
sudo sh scripts/rootless-netguard.sh check
```

It adds one named nftables table. It denies new host IP socket connections
from the dedicated UID and permits established replies. It does not flush
the global firewall. Confirm it coexists with your firewall. Avoid firewall
reloads while active; the marker by itself is not continuous attestation.
The helper's UID-based rule does not cover a host kernel compromise,
alternate host users, non-IP local IPC, or a privileged/rootful helper.
The launcher checks the required RootlessKit arguments and local IPv4/IPv6
TCP denial, but the operator must verify the real container network too.

As fail2play:

```sh
python3 tests/test_rootless_runtime.py --runtime runc
python3 scripts/rootless-deploy.py start
python3 scripts/rootless-deploy.py check
```

The launcher prints a host-key fingerprint; check it in your normal
(non-decoy) account before accepting the SSH key:

```sh
ssh -tt -p 2222 visitor@127.0.0.1
```

Use only the regular empty-password visitor login; do not enter any real
credentials. If the port is occupied, stop only the identified conflicting
service or abort. A previous rootful Fail2Play listener on 2222 can prevent
RootlessKit's slirp4netns forwarding from being established; inspect the
listener with `sudo ss -ltnp 'sport = :2222'` rather than removing the firewall.
The launcher cannot change a running stable stack. Host-side test clients
must run under a different account because the guard also blocks the
dedicated fail2play account's own outgoing IP connections.

## 4. Verify isolation and compatibility

Use the following verification checklist on each intended deployment. The
operator results below apply to one private test installation only:

- Administrator: confirm `sudo ss -ltnp` shows just 127.0.0.1:2222 for the
  new service, not 0.0.0.0, :: or a non-loopback address. From an authorized
  second LAN machine confirm the port is unreachable directly.
- With the administrator's own harmless TCP test listener on a controlled
  private host/interface and port (also a controlled IPv6 listener if
  available), verify it is reachable from another normal account. From the
  fail2play session try the same destination inside the container:
  `timeout 5 docker --host "unix:///run/user/$(id -u)/docker.sock" compose -p fail2play-rootless -f compose.rootless.yaml exec -T -u visitor fail2play timeout 3 bash -c 'echo test >/dev/tcp/192.168.1.123/18080'`.
  Replace the example address and port with your own listener; repeat for
  IPv6 and host loopback. These attempts must fail, and the host guard
  counter should rise for requests reaching the host output hook. Confirm
  the actual listener received nothing. Do not send tests to third parties.
  An unreachable canary without a positive control is not proof.
- Confirm SSH input immediately responds without Enter, remote commands
  remain confined and forwarding fails. Exercise all eleven rotation games
  with the existing SSH tests. For a test-only one-game roster, edit rotation
  in a disposable checkout, rebuild before installing the guard, then restore
  the normal UTC roster. Built-ins: `python3 tests/test_live_keypress.py --ssh GAME_ID`.
  Native adapters: `python3 tests/test_nethack_pty.py --ssh`,
  `python3 tests/test_external_pty.py brogue-ce --ssh`, and
  `python3 tests/test_external_pty.py angband --ssh`. Run SSH tests
  from another account, against port 2222.
- Repeat multi-session, benchmark and persistence checks with fresh
  profile-specific volumes. Confirm restart retains the decoy key fingerprint,
  high scores and appropriate persistent game state.
- Measure actual cgroup values and the complete account/host CPU load;
  check target-host performance under load; verify memory/PID behavior and storage
  limits. Guard recheck after every firewall or networking change.
- If any check fails, stop the service; do not add capabilities, disable the
  native sandbox, loosen firewall policy, or expose the port to work around it.


## Operator validation report

Operator-reported results on 19 December 2026, using a 22-logical-CPU Linux
host, the dedicated rootless runc service, slirp4netns and the UID egress
guard. These are observed results, not a general security certification.

| Check | Observed result |
|---|---|
| Rootless daemon and restricted service startup | Passed launcher start/check; container CPU budget 2.20 logical cores, 128 MiB RAM, no swap and 64 PID limit. |
| Dedicated systemd user slice | Configured/confirmed 2.20 CPU-seconds per second; rootlesskit, slirp4netns, dockerd, containerd and containerd-shim observed inside the measured slice. |
| Native isolation probes | NetHack, Brogue CE, Angband all passed under runc. |
| Host SSH listener and fingerprint | Observed only 127.0.0.1:2222; SSH presented the expected decoy fingerprint. |
| IPv4 egress to a host-controlled LAN listener | Positive host control reached the listener; visitor container connection failed; nftables rejected packet counter increased from 6 to 8. |
| UTC selection | 66 checks: 22 simulated UTC days, three times per day, all eleven slots twice, non-UTC TZ; passed without changing host clock. |
| Persistent state | All three SQLite databases passed integrity and logical-dump comparison across service removal/recreation; decoy host-key fingerprint unchanged. Counter and Depths databases were initialized before the final check. |
| Load test | Six sequential 60-second workloads with 32 requested, started and active bots each (192 bot slots total); zero reported errors. |
| Real SSH | All eleven games started and exited; eight built-ins and NetHack verified single-key actions and PTY restoration. Brogue CE and Angband startup/exit only. |
| SSH confinement | Operator reported successful remote-command denial, direct and remote TCP forwarding rejection and effective forwarding-policy checks. |
| Host network | Loopback-only listener confirmed; controlled IPv4 host and loopback-alias TCP probes denied. Non-loopback IPv6 and second-device LAN ingress skipped. |
| Whole-account load | Six separate 32-bot runs, 0.195% average host CPU, maximum workload average 0.260%, zero CPU-throttled periods and zero bot errors. |
| gVisor | Blocked before any game starts: systemd authentication error during OCI runtime creation. |

### CPU comparison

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

### Whole-account resource measurement

A separate operator run sampled the dedicated user slice, including its
runtime helpers. All six games ran sequentially with 32 internal bots each,
not 192 concurrent bots or 32 SSH connections. The cgroup CPU quota was
2.20 logical cores (10% of 22 online logical CPUs).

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

Peak sampled slice memory was 4.18 GiB, and peak sampled task count was
141 (including threads and runtime helpers). A separate idle post-run
memory.stat snapshot reported 107.29 MiB anonymous memory, 3,903.35 MiB
filesystem-backed memory (3,880.94 MiB inactive file pages), and 232.18 MiB
kernel memory (222.31 MiB reclaimable slab; a subset of kernel memory).
These overlapping subcategories must not be added together. The high
memory.current value was predominantly file cache, not 4.18 GiB of
anonymous game memory. Inactive file pages and reclaimable slab are
potentially reclaimable, not guaranteed free memory. See the
[Linux cgroup v2 memory accounting documentation](https://docs.kernel.org/admin-guide/cgroup-v2.html#memory).

The slice's own memory.max was max (no explicit hard memory cap at that
level) and pids.max was 75,595 on the test host. The container's 128 MiB
memory/no-swap and 64-task limits remained separate. Do not interpret
those container limits as a bound on the entire account. Evaluate tighter
parent-slice limits during a maintenance window and validate peak load,
OOM/PID behavior, storage growth and host impact before external use.

### Remaining gates

- [x] Actual rootless SSH matrix: all eleven started, accepted Ctrl-C and
  restored the PTY. Eight built-in games verified single-byte actions;
  NetHack verified character creation and single-byte keypad displacement.
  Brogue CE and Angband verified startup and exit only. The disposable
  test service was removed and the original host key and all existing
  database logical dumps remained unchanged.
- [x] Remote-command denial, direct/remote TCP forwarding rejection and
  effective forwarding-policy checks. Agent/X11/tunnel policy only, not
  live credential or tunnel tests.
- [x] Loopback-only host binding and controlled IPv4 host/loopback-alias
  egress denial. This establishes denial only for the tested destinations.
- [x] Dedicated user-slice CPU, sampled memory/task peaks and post-run memory
  breakdown measured during/after six internal 32-bot workloads.
- [ ] Brogue CE and Angband native movement; full native campaigns.
- [ ] Non-loopback IPv6 egress, controlled peer egress and LAN non-ingress
  from another device on the actual host/network. IPv6 and LAN ingress
  were explicitly skipped; controlled peer egress has not been demonstrated.
- [ ] Concurrent SSH sessions and transport resource usage, target-host
  performance, storage growth, parent-slice memory/task limits and pressure
  behavior. Revalidate after firewall/daemon changes and reboots.
- [ ] Repeat the runtime and confinement checks once an upstream gVisor
  fix is available. Do not disable cgroup, device or seccomp enforcement.

The rootless profile is suitable for continued controlled private validation
only. Do not interpret these results as a public deployment approval.

## 5. Stop and update

As fail2play, `python3 scripts/rootless-deploy.py stop`, then
`systemctl --user stop docker.service` before removing the guard.
From the separate admin checkout, `sudo sh scripts/rootless-netguard.sh remove`.
Restart the dedicated daemon for trusted build/update only, then reinstall
the guard and test again before starting. Do not use `down -v`; the
profile-specific named volumes retain scores and host keys. Never back up
private keys or IP-bearing scores in the public repository.

See [gVisor compatibility investigation](GVISOR-COMPATIBILITY.md) for the
separate experimental runtime and validation procedure.
