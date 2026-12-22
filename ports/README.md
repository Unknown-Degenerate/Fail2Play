# Alternative OS ports (work in progress)

Base: Linux v1.0.0, commit b57c40303ed7722a16beb6b4a1e8f55713206027.
The `ports` branch is an experimental local-play port, separate from the
Linux release on `main`. Do not merge it into the release branch until
guest and isolation checks pass. It does not provide a deployable
alternative-OS SSH honeypot.

## Status

| Target | Implemented | Not yet implemented or verified |
|---|---|---|
| Linux | Existing eleven-game implementation | No new deployment verification |
| ReactOS i386 | Eight original games implemented in C; native-engine launch support | Guest regression testing; native engine installation/compatibility; persistence, SSH and isolation |
| LiberNT amd64 | Development paused; networking disabled | Revisit networking BSOD and game runtime after ReactOS and SerenityOS pass |
| SerenityOS x86_64 | Eight original games implemented in C; upstream port staging | Guest regression testing; upstream engine builds and launch; SQLite, multiplayer, SSH and isolation |

The C engine translates the existing game models, not new game designs. The shared runner is written in C. The terminal renderers avoid unsupported
UTF-8 glyphs. Block Tarpit uses solid colored cells with an ASCII fallback.
The local runner refuses
SSH_CONNECTION and does not save scores or matchmake. Paddle, Counter, Crossing and
Brute Force Bricks retain their 30-minute local session limit; Block Tarpit has no
fixed session deadline. Do not use this runner as a remote transport.

The Counter uses the existing 474-level catalog at build time, retaining the
campaign difficulty bands in deterministic order. Its C implementation is
local solo: no shared room, randomized ordering within bands, reset cooldown,
or persisted campaign. Packet Crossing preserves the x86-64 Rust simulation
(including 64-bit seeded lane generation even on 32-bit NT). Its Rust
benchmark planner is used on the host for comparison, not embedded in the C
human-play executable.

## Game selector and display

Run `fail2play` on SerenityOS or `c32.exe` on ReactOS without arguments.
The selector lists eleven games, marking missing external engines. Press
1–9, A or B, or use Up/Down and Enter. Q cancels the selector and exits a
game. Run the executable again to select another game. `--list` lists IDs,
`--game NAME` launches directly, and `--today` selects Packet Paddle.

The eight built-in C games update changed rows rather than clearing the
screen every frame. Use a terminal with at least 80 columns and 25 rows.
Block Tarpit displays all seven tetrominoes in color, with an ASCII fallback
for noninteractive output, `NO_COLOR` or `TERM=dumb`.

Third-party engines support local launch only, without the Linux session
wrappers, version pins, key patches, score parsers or confinement.

## Experimental Rust runner

The deferred Rust Windows build uses classic console input records for immediate input,
and maps the built-in games' ANSI controls onto native Win32 screen, cursor,
and color calls. Games on NT keep the existing built-in Rust models and
SQLite code. There is an eight-game rotation on NT until safe adapters
exist for NetHack, Brogue CE and Angband. No attempt is made to run them
without confinement. The experimental NT executable refuses SSH_CONNECTION;
that guard by itself is not a sandbox.

## Host prerequisites

On Linux Mint / Ubuntu:

```sh
sudo apt update
sudo apt install qemu-system-x86 qemu-system-gui qemu-utils p7zip-full unzip curl xorriso \
    build-essential gcc-mingw-w64-i686 gcc-mingw-w64-x86-64 python3
```

On EndeavourOS / Arch:

```sh
sudo pacman -Syu --needed qemu-desktop qemu-system-x86 qemu-img 7zip unzip curl \
    libisoburn base-devel mingw-w64-gcc python
```

### ReactOS-only C executable

For ReactOS, use the C-only build and ISO. No new Rust
target or 64-bit binary is necessary. Shut down the guest before replacing
its tools ISO. These commands do not change the VM disk or your working
network configuration:

```sh
./ports/build-nt.sh c32-gnu
./ports/make-tools-iso.sh c32-gnu
./ports/vm.sh reactos
```

### Experimental Rust builds (deferred)

Use an installed Rust toolchain (the Linux baseline uses 1.85.0), and ensure
`rustup`, `cargo` and the cross-compilers are available. Use the GNU toolchain
by default:

```sh
rustup target add i686-pc-windows-gnu x86_64-pc-windows-gnu
./ports/build-nt.sh gnu
./ports/make-tools-iso.sh gnu
```

The same scripts accept `gnullvm` instead of `gnu` with the official
llvm-mingw MSVCRT toolchain on PATH and these installed Rust targets:

```sh
rustup target add i686-pc-windows-gnullvm x86_64-pc-windows-gnullvm
./ports/build-nt.sh gnullvm
./ports/make-tools-iso.sh gnullvm
```

## VM preparation

```sh
./ports/vm.sh prepare
./ports/vm.sh install-reactos
# Complete the installer in the VM. On subsequent boots:
./ports/vm.sh reactos
./ports/vm.sh libernt
```

These commands use one data directory, `$HOME/.local/share/fail2play-vms`
(or set FAIL2PLAY_VM_DIR), and never rewrite an existing guest disk on a
successful repeated preparation. They use KVM when accessible, otherwise
TCG. Both machines default to no network interface and no shared host
directories. The read-only tools ISO is attached only on normal boot;
if it has not been generated yet, it is omitted. Never boot an unverified
guest connected to an untrusted physical network.

The pinned ReactOS boot CD is the x86 GCC debug development image
0.4.17-dev-1481-g93a28d6, from the official
https://reactos.org/getbuilds/. The LiberNT image is the published AMD64
debug pre-release nt10.0-043-2555-g8e478a22a1e, from
https://github.com/LiberNT/LiberNT/releases; the latter is a pre-installed
image and needs no installer. The script saves hashes of downloaded artifacts
for reproducibility; these are locally recorded, not independently published
checksums. If an image has a boot regression, pin a different verified build
rather than deleting the existing guest disk. Preserve existing guest disks
and local CPU/NIC configuration when rebuilding the tools ISO.

## Local C tests and SerenityOS

```sh
make -C ports/serenity test
make -C ports/serenity parity
python3 ports/serenity/tests/pty_test.py ports/serenity/build/fail2play
```

For SerenityOS, follow the host prerequisites in the upstream build guide:
https://github.com/SerenityOS/serenity/blob/master/Documentation/BuildInstructions.md.
Use the GNU x86_64 toolchain. From Fail2Play's root,
assuming the Serenity repository is an existing sibling named `serenity`:

```sh
(cd ../serenity && MAKEJOBS=8 Meta/serenity.sh install x86_64 GNU)
./ports/build-serenity.sh ../serenity
(cd ../serenity && MAKEJOBS=8 Meta/serenity.sh run x86_64 GNU)
```

If the checkout does not exist yet, clone the upstream repository into that
sibling location. The install step builds the OS and its cross-toolchain.
The staging script checks the compiler target and sysroot, compiles the C
games, and installs the ELF binary into the existing
`Build/x86_64/Root/usr/local/bin` staging tree. The next image build should
include it.

## Guest smoke tests

ReactOS: from the tools CD in Command Prompt (for example `D:`):

```bat
c32.exe --list
c32.exe --game packet-paddle
c32.exe --game the-counter
c32.exe --game packet-crossing
c32.exe --game block-tarpit
c32.exe --game brute-force-bricks
c32.exe --game port-invaders
c32.exe --game rogue-access
c32.exe --game the-depths
```

SerenityOS: open Terminal after starting the newly built image:

```sh
/usr/local/bin/fail2play --list
/usr/local/bin/fail2play --game packet-paddle
/usr/local/bin/fail2play --game the-counter
/usr/local/bin/fail2play --game packet-crossing
/usr/local/bin/fail2play --game block-tarpit
/usr/local/bin/fail2play --game brute-force-bricks
/usr/local/bin/fail2play --game port-invaders
/usr/local/bin/fail2play --game rogue-access
/usr/local/bin/fail2play --game the-depths
```

In each game verify immediate movement without Enter, arrows, quit, Ctrl-C,
terminal restoration, redraw and multiple sequential sessions. Counter:
push a crate, reset, and complete the tutorial. Crossing: check movement
and a traffic collision, lives, and score; later stages include water.
Block Tarpit: check A/D movement, both rotations (W/Z), S step, X hard
drop, next piece, score and exit. Arrow keys and Space are also supported.
The labeled 2000-row milestone never ends the game. A sustained exceptional
clear/placement rate starts defensive waves after the newcomer grace period.
Brute Force Bricks: check A/D movement, Space serve, G glide, S stop,
P pause/resume, and C charge/F laser when obtained. Confirm colored bricks,
brick collisions, level transition and loss of a life.
Record OS build, complete error message and serial log for failures.
Do not resume LiberNT tests yet.

Release gates still required:

- All eleven titles available and behaving equivalently on each target.
- SerenityOS C persistence and multiplayer semantics, compared with Rust.
- Legacy NT runtime compatibility or equivalent C fallback for all games.
- Confined external native game processes, private per-session state and
  reliable child termination.
- Forced SSH command with separate administrative service and credentials.
- Host/guest resource limits, filesystem and network isolation, concurrent
  session tests and explicit denial of shell/forwarding/subsystems.
- Guest-level regression tests; no missing DLLs or unverified score writes.
- Linux suite and existing Docker build on every candidate.

## Third-party engines

### SerenityOS

Serenity's upstream Ports catalog contains `nethack`, `brogue` and
`angband`. Build these separately using the existing OS checkout:

```sh
./ports/build-serenity-engines.sh ../serenity
./ports/build-serenity.sh ../serenity
(cd ../serenity && MAKEJOBS=8 Meta/serenity.sh run x86_64 GNU)
```

The installer invokes each upstream package script (which can download
dependencies and sources) using the existing x86_64 GNU build tree.
Installed versions follow the local Serenity checkout and may differ
from the Linux release pins. The selector checks fixed paths under
`/usr/local/bin`, `/usr/local/games` and `/usr/games`. If an engine
installs elsewhere, set its corresponding environment variable
(`FAIL2PLAY_NETHACK`, `FAIL2PLAY_BROGUE` or `FAIL2PLAY_ANGBAND`) to
the absolute executable path before running Fail2Play. The upstream
frontend is used (which may be graphical). See
https://github.com/SerenityOS/serenity/blob/master/Ports/README.md.

### ReactOS

Use original upstream distributions or cross-built binaries compatible with
32-bit NT. Windows packages are candidates, not verified ReactOS ports.
Their full data directories must accompany the executables. Put each
distribution into a named subdirectory of the same host folder:

```text
nt-engines/
  nethack/nethack.exe
  brogue/brogue.exe
  angband/angband.exe
```

Each game is optional. Build the tools ISO with the explicitly supplied
engine directory:

```sh
./ports/build-nt.sh
FAIL2PLAY_NT_ENGINES_DIR="$HOME/Downloads/nt-engines" ./ports/make-tools-iso.sh
```

The staging script rejects non-i386 PE32 executables/DLLs and symlinks;
this check does not establish NT API compatibility. In the guest, copy
the read-only CD's `engines` directory to a writable local path, for
example (assuming D: is the tools CD):

```bat
xcopy D:\engines C:\Fail2Play\engines /E /I
D:\c32.exe
```

Use the default paths `C:\Fail2Play\engines\nethack\nethack.exe`,
`C:\Fail2Play\engines\brogue\brogue.exe`, and
`C:\Fail2Play\engines\angband\angband.exe`, or set the same
environment variables to absolute paths. The launch process uses the
engine directory as its working directory. Sources:
https://www.nethack.org/, https://github.com/BrogueCE/BrogueCE/releases,
https://github.com/angband/angband/releases. Some releases may be x64
or require newer Windows APIs. Do not claim compatibility without guest
tests, and never add these external distributions to the port branch.

### NetHack 5.0.0 and local engine configuration

The Serenity engine installer requires the upstream
`Ports/nethack/package.sh` to declare 5.0.0; it refuses an older recipe.
Update the OS checkout's recipe and its matching patches if necessary.
This does not change the version pinned by Fail2Play's Linux game wrapper.

For the 32-bit NT candidate, the official NetHack 5.0.0 Windows download
is not suitable as-is for the existing i386 VM. The source-build helper
downloads the upstream release and Lua 5.4.8 with pinned SHA256 sums,
uses MinGW i686 and Wine for the build-time PE32 utilities, disables
GUI/sound and optional curses, and substitutes the older CryptoAPI and
CSIDL folder APIs for newer Windows APIs. It leaves
gameplay, data files and the upstream license unchanged.

On a Debian/Ubuntu/Mint host with working 32-bit Wine and MinGW:

```sh
./ports/build-nethack-nt.sh "$HOME/Downloads/nt-engines"
./ports/build-nt.sh c32-gnu
FAIL2PLAY_NT_ENGINES_DIR="$HOME/Downloads/nt-engines" ./ports/make-tools-iso.sh c32-gnu
```

The script is a source-build candidate, not a verified ReactOS binary.
It preserves build logs when compilation fails. Check
`NetHack.exe --version` and start a new game in the guest, rather
than copying incompatible saves from a previous release. Do not
replace a previously working distribution until the new one is tested.

One optional, machine-local menu entry can be installed using a
three-line plain-text configuration (lower-case ID, printable title,
absolute executable path, each terminated by a newline). Its default
path is `/usr/local/etc/fail2play.local-game` on SerenityOS and
`C:\Fail2Play\engines\local-game.txt` on NT. The optional ISO staging
input may contain `local-game.txt` and a matching `local/` directory
with the full PE32 application distribution. The config path in the
third line must be under `C:\Fail2Play\engines\local\`. Copy the
complete engines directory into the guest as before. The local entry
appears as C in the selector; without configuration, the original
eleven entries are unchanged. Local configs and distributions must not be
committed.

The default NT build remains GNU MinGW. For an extracted LLVM-MinGW
toolchain use `export LLVM_MINGW=/path/to/extracted/llvm-mingw` and
select `c32-gnullvm` consistently for both build and ISO scripts.
