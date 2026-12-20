# Private rootless runc validation

These local administrative checks supplement, rather than replace, the normal
hardened deployment. Run them on the intended host from your normal
administrator account, **not** root or the dedicated fail2play user. The
rootless service must already be healthy on 127.0.0.1:2222; its netguard and
dedicated user-slice CPU quota must already be installed. Never expose this
profile or weaken the guard, limits, runtime or native sandbox for a test.

No downloads, external servers, rootful daemon or public port are required.
Run only one test at a time and schedule a maintenance window. The SSH
matrix temporarily stops the original service and will disconnect existing
players. The resource run assumes an otherwise idle dedicated account.

## 1. Actual SSH sessions (all 11 carousel slots)

From the administrator checkout, with all players disconnected:

```sh
sudo -v
python3 tests/test_rootless_profile.py
python3 tests/test_rootless_validation.py
python3 scripts/validate-rootless.py ssh --idle-confirmed
```

The harness verifies the existing profile, records private database logical
dump hashes and the public host key, stops the existing container, and creates
a uniquely named disposable Compose project with fresh volumes. It copies
a narrowly modified forced-command wrapper into an **unused stopped**
container based on the exact installed image and commits a temporary image.
No registry access or rebuild of the Rust/native binaries is needed. Only
the root-owned selector in the disposable container's /run changes. SSH
arguments are never accepted as game selection. Its runtime, caps, limits,
private project network, mounts and loopback port are checked before tests.

The actual eight built-in games use their existing raw single-key PTY tests.
NetHack exercises character creation and real numeric-keypad displacement;
Brogue CE and Angband get native startup and Ctrl-C/PTY-restoration smoke
tests, not full campaigns or verified movement. A randomized NetHack start
without a visible open adjacent tile can require another run. The temporary
SSH host key is pinned from the local container's public key; the production
known_hosts file is never changed. After success the fixture project and
its own volumes/image are removed, the original service starts, and
database logical dumps and key are checked again. The production volume
names are never used by the fixture.

If a test fails, the original service stays stopped. Inspect the error;
do not loosen isolation or start a second container. On interruption, inspect
the dedicated daemon for uniquely named `fail2play-validation-*` resources
before restarting. Never use a global Docker prune or remove production
volumes. The normal launcher is the only supported restart path:

```sh
sudo -H -u fail2play -- python3 /home/fail2play/Fail2Play/scripts/rootless-deploy.py start
```

## 2. Network and SSH confinement

Use addresses assigned to the host (not a gateway or another person's address).
Example, replace the example IPv4 with your actual LAN IPv4:

```sh
ip -4 -br addr
ip -6 -br addr
sudo -v
python3 scripts/validate-rootless.py network --canary 192.168.1.9
```

If the host has an assigned non-link-local IPv6 address, add
`--canary YOUR_IPV6` to the same invocation. Multiple --canary flags
are supported; use an assigned address on each relevant interface. This
opens short-lived private host listeners and checks both a successful
normal-account connection and a denied connection from the visitor user.
The slirp4netns host-loopback alias defaults to 10.0.2.2; for a deliberately
custom CIDR pass its actual alias with --loopback-alias. An IPv6 route
may be unavailable; denial of a known reachable canary should not be
described as proof that the firewall rather than routing blocked it.
The nftables guard is printed before and after so the reject counters can
be compared, and the launcher's own dual-stack guard probe is repeated.
Remote commands must launch the actual daily game instead of executing
the requested marker. The normal game session may update session metadata;
its scores/rooms are not intentionally reset. Direct/remote TCP
forwarding requests must be rejected at the SSH layer; agent/X11/tunnel
settings are checked, not exercised with live credentials.

For an authorized second machine, start a disposable TCP listener on an
unused port on that machine only. Example (Python, IPv4):

```sh
PEER_BIND=192.168.1.123 # replace with second machine's actual LAN IP
python3 -u - "$PEER_BIND" <<'PYCODE'
import ipaddress, socket, sys
addr = ipaddress.ip_address(sys.argv[1])
with socket.socket(socket.AF_INET if addr.version == 4 else socket.AF_INET6) as s:
    s.bind((str(addr), 18080))
    s.listen()
    print("ready", s.getsockname())
    while True:
        c, a = s.accept()
        print("accepted", a)
        c.close()
PYCODE
```

For IPv6 set PEER_BIND to the second machine's actual authorized IPv6 address.
On the Fail2Play host add
`--peer OWNED_PEER_IP,18080` for each family and confirm the peer
logs only the positive control, never a container connection. Stop the
peer listener with Ctrl-C. Use a trusted LAN/VPN and applicable local
firewall rules; do not make a listener public or test third parties.

Also from the second machine use `nc -4 -zvw3 HOST_LAN_IPV4 2222` and,
if routed IPv6 is available, `nc -6 -zvw3 HOST_IPV6 2222`. Both must fail.
Establish the second machine can reach an authorized host service first
so a disconnected route is not mistaken for ingress isolation. The script
does not automatically verify peer logs or remote ingress. Skip and
document any unavailable address family.

## 3. Whole dedicated account resource measurements

```sh
sudo -v
python3 scripts/validate-rootless.py resources --idle-confirmed --bots 32 --seconds 60 \
  --report "$HOME/rootless-slice-32bots.json"
```

This runs the six non-roguelike local workloads **one by one** (about six
minutes) while sampling the parent user.slice CPU usage, memory and task
count. The file is private, new and never overwrites an existing report.
Actual CPU quota must be no greater than 10% of online logical host CPUs.
Host rootlesskit, slirp4netns, dockerd and containerd must be observed in
the slice. The report includes sampled maximum memory and tasks,
throttling and per-game whole-slice CPU; the existing per-game JSON files
remain under /data/benchmarks. Whole-slice CPU is CPU time divided by
elapsed wall time and logical CPU count. It includes the account's
descendant cgroups (including idle helpers), not just game threads.
The memory/task values are sampled peaks, not configured slice limits.
These internal bots do not simulate 32 concurrent SSH handshakes or
all host/kernel overhead. Real concurrent SSH load and other host workload performance
under load on the target server remain separate tests. Do not share raw
SSH transcripts, host-key material or database contents publicly.

## Evidence status

The scripts have offline contract tests. Record real Docker/SSH/nftables/cgroup
results from the target installation. Do not mark skipped/address-family
checks or untested native movement as passed. gVisor remains optional and
blocked by the existing upstream rootless systemd compatibility problem;
there is no insecure fallback.
