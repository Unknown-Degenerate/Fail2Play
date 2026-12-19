# Optional rootless deployment — v1.0 development preview

**Private testing only.** This is an independent Compose project; the stable
Compose file, game rules, carousel, SSH configuration and volume remain
unchanged. No VM is required, but rootless containers still share the host
kernel. For a public decoy alongside an important Minecraft world, a separate
VM remains the preferred boundary. Do not add public IPv4/IPv6 port mappings
or redirect real SSH to this profile.

## What the profile does

- Dedicated unprivileged host account and local rootless daemon; never use
  the host's rootful Docker socket or give the account administrator access.
- Read-only root filesystem; bounded noexec/nosuid/nodev temporary mounts;
  only the capabilities required for sshd and initialization; default seccomp
  plus no-new-privileges. Native-game restrictions are unchanged.
- Fresh per-runtime score and private SSH host-key volumes. No Minecraft,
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
groups. Do not use it for Minecraft, real SSH administration, secrets, or
other workloads. Keep a separate administrator-owned checkout of this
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
delegation instructions rather than disabling enforcement. RootlessKit's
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
resources than gameplay. Schedule it away from Minecraft's busy periods.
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
credentials. If the port is occupied, stop the conflicting service or abort.
The launcher cannot change a running stable stack. Host-side test clients
must run under a different account because the guard also blocks the
dedicated fail2play account's own outgoing IP connections.

## 4. Verify isolation and compatibility

These are **pending live validation** checks, not results:

- Administrator: confirm `sudo ss -ltnp` shows just 127.0.0.1:2222 for the
  new service, not 0.0.0.0, :: or the Minecraft address. From an authorized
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
  check Minecraft MSPT/TPS under load; verify memory/PID behavior and storage
  limits. Guard recheck after every firewall or networking change.
- If any check fails, stop the service; do not add capabilities, disable the
  native sandbox, loosen firewall policy, or expose the port to work around it.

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
