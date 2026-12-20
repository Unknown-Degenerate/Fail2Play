# Fail2Play

**v1.0.0 — Eleven-game SSH arcade suite**

Fail2Play is an SSH decoy that presents terminal arcade games instead of an
administrative login. It selects one game per UTC day. Visitors can disconnect
at any time; scores and game outcomes do not authorize access to the host.

The v1.0.0 baseline is intended for controlled local or private testing.
Validate the deployment on the intended host before considering public exposure.

## Prerequisites

| Component | Recommended baseline |
|---|---|
| Host OS | 64-bit Linux; Debian 12 or Ubuntu 24.04 LTS are sensible starting points |
| Rust | 1.85 or newer, matching the pinned Docker build toolchain |
| Docker | Supported Docker Engine release (28 or newer recommended), Compose v2 plugin |
| Local development | Git, Cargo, C compiler/build tools, Python 3 and an OpenSSH client |
| Native engine tests | Linux with user namespaces and bubblewrap; additional build tools are installed by the Dockerfile |
| Rootless profile | cgroup v2, systemd user services, rootless Docker, uidmap, slirp4netns and nftables |

The Docker image uses Debian 12 (Bookworm) and builds Rust with 1.85.
The suggested host and Docker versions are deployment targets, not a certified
minimum-version compatibility matrix. Use a maintained, security-patched host.

## Architecture

```text
Administrator ── private management network ── real sshd (host)
                                                   |
                                            host administration

Visitor ── decoy SSH endpoint ── container sshd (visitor)
                                       |
                                  forced session
                                       |
                            UTC game dispatcher (Rust)
                              /                    \
                   built-in games          native-engine adapters
                              \                    /
                           per-game SQLite state / scores
```

The real `sshd` is a separate service with its own authentication, host keys
and listener. Fail2Play defaults to a decoy bound to `127.0.0.1:2222`.
The visitor account belongs to the container; its shell is the session
wrapper, and the SSH configuration forces that command and disables
forwarding. Do not share credentials, sockets or host directories between
the two services. Native engines run as separate restricted processes with
private session directories. A container shares the host kernel; prefer a
dedicated VM for a deployment facing untrusted networks.

The carousel selects a game on login using the UTC date and the roster
compiled from [rotation.conf](rotation.conf).
Running sessions retain their selected game when the date changes.

## Games

| Game | Documentation |
|---|---|
| Block-Tarpit | [Falling-block puzzle, multiplayer, cascades and defensive bots](src/games/block_tarpit/README.md) |
| Rogue Access | [Procedural roguelike](src/games/rogue_access/README.md) |
| The Counter | [Persistent shared crate puzzles](src/games/the_counter/README.md) |
| The Depths | [Shared dungeon, pets and inventory](src/games/the_depths/README.md) |
| NetHack | [Native terminal adapter](src/games/nethack/README.md) |
| Packet Paddle | [Solo and multiplayer paddle game](src/games/packet_paddle/README.md) |
| Brogue CE | [Native terminal adapter](src/games/brogue_ce/README.md) |
| Packet Crossing | [36 traffic and water stages](src/games/packet_crossing/README.md) |
| Port Invaders | [30 waves and six bosses](src/games/port_invaders/README.md) |
| Brute Force Bricks | [Brick-breaker, abilities and bosses](src/games/brute_force_bricks/README.md) |
| Angband | [Native terminal adapter](src/games/angband/README.md) |

## Play and test

From the repository root:

```sh
cargo test --locked
cargo build --release --locked
target/release/fail2play --game block-tarpit
target/release/fail2play --today
python3 tests/test_carousel.py
./start.sh
ssh -tt -p 2222 visitor@127.0.0.1
./highscores.sh
```

See [disposable session setup](docs/DISPOSABLE-SESSION-SETUP.md) for all eleven
game arguments and isolated local or SSH testing.

## Resource limits and persistence

The standard service shares a hard CPU quota of 10% of online logical CPUs
when launched with `start.sh`; direct Compose starts default to 0.10 CPU.
The standard profile also limits memory to 128 MiB, processes/tasks to 64,
temporary files and container logs. Keep these limits service-wide; additional
replicas would need an aggregate budget.

See [benchmark scope and results](docs/BOT-BENCHMARK.md) for the six supported
headless workloads. They do not represent eleven-game or concurrent-SSH load.

Keep the named data volume and protect IP-linked scores. Use an idle test
service to verify online SQLite backups and persistence across restart:

```sh
python3 scripts/verify-persistence.py --restart
```

Do not delete volumes during an upgrade. Back up and test historical schema
migrations separately.

## Deployment status

The [optional rootless profile](docs/ROOTLESS-DEPLOYMENT.md) has private
validation for all eleven SSH startups and exits, confinement checks, host-key
persistence and controlled IPv4 egress tests. Native movement in Brogue CE
and Angband, wider IPv6/LAN checks and concurrent SSH resource testing remain
open. [gVisor](docs/GVISOR-COMPATIBILITY.md) is an experimental, blocked runtime.

## Documentation

- [Disposable session setup](docs/DISPOSABLE-SESSION-SETUP.md)
- [Release history](CHANGELOG.md)
- [Block-Tarpit formations](docs/GARBAGE-FORMATIONS.md)
- [Block-Tarpit bot lab](docs/BLOCK-TARPIT-BOT-LAB.md)
- [CPU benchmark results](docs/BOT-BENCHMARK.md)
- [Key-only administrative SSH](docs/SSH-KEYS-ONLY.md)
- [Three-failure IPv4 lab scenario](docs/SSH-THREE-FAILURES.md)

## License

Original Fail2Play code is licensed under GPL-3.0-or-later; see [LICENSE](LICENSE).
Separate upstream engines retain their own licenses and source obligations:
see [NOTICE](NOTICE).
