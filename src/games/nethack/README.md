# NetHack — native adapter

See the [third-party notices](../../../NOTICE) for source and distribution details.

## Upstream, mechanics and controls

This adapter runs the official [NetHack 3.6.7](https://www.nethack.org/v367/downloads.html)
tty engine. Its original procedural floors, monsters, equipment,
identification, hunger, combat, traps, pets, quests, shops and scoring are
retained. It is a single-player game in this integration. Each connection
starts a fresh run with a private dungeon. The login challenge is
**Kill the Wizard of Yendor to gain access**. Press Space to begin native
character creation, or Q/Ctrl-C to disconnect. Defeating the Wizard does
not grant real authentication or change the upstream quest.
Enter your name at the “Who are you?” prompt and press Return. Press `n`
to choose role, race, gender and alignment (the engine skips choices forced
by earlier selections), `y` for random choices with confirmation, `a` for
random choices without confirmation, or `q` to quit. Select the letters
shown by each creation menu, without Return. The introductory story screen
is disabled so the dungeon accepts movement immediately after creation.

Use arrows, numeric keypad (12346789), or native vi movement (hjkl/yubn),
comma to pick up, i for inventory, e to eat, 5 or . to wait, >/< to change levels, and ? for help. Space dismisses More
prompts; letter choices are single-key. Ctrl-C immediately disconnects,
while typing #quit then Return and confirming y lets the engine finalize a
native score. NetHack's free-text prompts and some native multi-select
dialogs retain their upstream Return semantics. These are an explicit
remaining exception to Fail2Play's all-menus single-key goal.

The 3.6.7 Unix tty engine reads single bytes rather than keypad events. The
adapter translates CSI and SS3 arrow sequences to the corresponding keypad
digits, including split sequences over SSH, and decodes SS3 application
keypad digits. A small upstream source patch maps digits 1–9 to movement or
wait only in gameplay command and direction prompts in the default vi mode.
Number-row digits are indistinguishable from Num Lock keypad digits in a
terminal, so both move. To repeat a command, type 0 followed by the count
and command (e.g. `05.` waits five turns). Menu choices and free-text entry
retain ordinary digits. Standalone Escape cancels menus after a 150 ms
disambiguation delay. WASD remains wield, apply, search and drop. Keep the
default native number_pad mode off to use both numeric and vi movement.

## Build and licensing

On Linux Mint, Ubuntu or Debian run:

```sh
sudo apt install build-essential bison flex patch libncurses-dev ncurses-base curl ca-certificates bubblewrap
./scripts/build-nethack.sh
cargo build --release --locked
cargo run --release --locked -- --game nethack
```

The upstream release tarball is verified against the publisher's SHA-256
`98cf67df6debf9668a61745aa84c09bcab362e5d33f5b944ec5155d44d2aacb2`.
The pinned 3.6 series is selected for the first external adapter rather
than adopting the newer 5.0 series before the confinement design is tested.
The build applies `scripts/nethack-keypad.patch` and compiles the tty engine
statically with no-shell, no-mail and
secure settings, removes job suspension and external compression, and
retains internal save compression. No setuid bit is installed.

Source: https://www.nethack.org/download/3.6.7/nethack-367-src.tgz
License: https://www.nethack.org/common/license.html

The NetHack General Public License requires source availability and original
notices. The build preserves those notices and installs both the exact
upstream archive and the modified source archive alongside the separate
executable, with the build script in the Docker image. The build modifications
are under the upstream license. For redistributed binaries, also preserve the
Debian glibc/ncurses notices and provide their applicable corresponding
source and relinking materials; the static executable is built locally from
source and no precompiled engine is committed here.

## Isolation and resource bounds

- The SSH entry point selects a compile-time allowlisted game, never a
  user-supplied command. The deployed engine is installed read-only at
  `/opt/fail2play/nethack/nethack`. A local explicit `--game nethack`
  invocation can use the ignored `.nethack` developer installation.
- The adapter creates a mode-0700 temporary directory with its own saves,
  locks, configuration and native score files. The immutable engine data
  is shared read-only. The engine receives a minimal fixed environment, not
  player IP addresses, database paths, upstream connection details or secrets.
- Landlock ABI 3 or newer allows only the engine/data tree, session files and
  minimal random/null devices. It denies execution outside the trusted
  engine. If Landlock is unavailable, Bubblewrap provides a private mount
  and PID namespace, a read-only root, and a separate session.
- A second syscall allowlist blocks sockets, new processes, ptrace,
  cross-process signals and unneeded device ioctls in both modes. Shell
  escape, suspension, wizard/explore access and mail are disabled. No host
  network or management tools are deliberately exposed to the child.
  Filesystem metadata lookups are not fully hidden under Landlock; it is
  a file-access boundary, not a virtual machine. The sandbox fails closed
  if setup fails; never grant additional capabilities or disable Docker
  security profiles just to make it launch.
- A private PTY carries native terminal bytes. Input is paced to 40
  decoded keys/sec; terminal output is queued with a memory limit. Per-file writes
  are capped at 2 MiB, open descriptors at 64, core dumps disabled.
  Sessions expire after four hours or 30 minutes without engine output.
  Clean exit/disconnect removes session files and reaps the process.
  Abrupt service termination may leave files until the tmpfs is cleared.
- The container's existing collective CPU budget, memory, PID ceiling,
  read-only root, tmpfs and no-new-privileges settings are unchanged.
  Actual Docker runtime and measured shared resource limits still need testing.

## Scores and persistence

At normal completion, the adapter reads the private native `xlogfile`
(3.6.7, size-limited, numeric score/depth fields). It records points and
maximum level reached in the existing per-game `game_high_score` table
under `nethack`. A disconnect without a completed native record does not
invent a score; it records zero and cannot replace a better score.
Private save files, levels and bones do not persist or transfer between
sessions. No database migration is necessary.

```sh
./highscores.sh nethack
```

## Validation

```sh
cargo test --locked
cargo build --release --locked
python3 tests/test_nethack_sandbox.py
python3 tests/test_nethack_pty.py
python3 tests/test_live_keypress.py
```

For SSH testing, follow the [disposable session setup](../../../docs/DISPOSABLE-SESSION-SETUP.md).
