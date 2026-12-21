# Alternative OS ports (work in progress)

Base: Linux v1.0.0, commit b57c40303ed7722a16beb6b4a1e8f55713206027.
Keep the implementation on the local `ports` branch until all guest and
isolation checks pass. Do not merge or push partial changes. This branch
does not provide a deployable alternative-OS SSH honeypot.

## Status

| Target | Implemented | Not yet implemented or verified |
|---|---|---|
| Linux | Existing eleven-game implementation | No new deployment verification |
| ReactOS i386 | Classic Win32 C Packet Paddle candidate; Rust candidate compiles | VM boot/launch, Rust NT API compatibility, other C games, native engines, SSH and isolation |
| LiberNT amd64 | Rust NT console and eight-game carousel candidate; C Packet Paddle fallback | Guest execution, persistent/multiplayer state, native engines, SSH and isolation |
| SerenityOS x86_64 | C11 Packet Paddle solo logic, immediate input, local runner | Serenity cross-build and execution; remaining games; SQLite and multiplayer; native engine adapters; SSH and isolation |

The C engine is a translation of the existing solo simulation, not a new
game design. No C++ is necessary for this milestone. Its terminal renderer
uses ASCII where the Rust console uses UTF-8 glyphs. Its local runner refuses
SSH_CONNECTION, has a 30-minute session limit, and does not save scores or
matchmake. Do not use this runner as a remote transport.

The Windows build uses classic console input records for immediate input,
and maps the built-in games' ANSI controls onto native Win32 screen, cursor,
and color calls. Games on NT keep the existing built-in Rust models and
SQLite code. There is an eight-game rotation on NT until safe adapters
exist for NetHack, Brogue CE and Angband. No attempt is made to run them
without confinement. The experimental NT executable refuses SSH_CONNECTION;
that guard by itself is not a sandbox.

Standard Rust 1.85 Windows targets import newer APIs including WaitOnAddress,
WakeByAddressAll, GetSystemTimePreciseAsFileTime and bcryptprimitives.dll.
These imports can block startup on ReactOS. Building a PE executable is not
proof of OS compatibility. The C fallback targets a classic console with
NT 5.2 PE subsystem metadata and a much smaller Win32 API surface.

## Host prerequisites

On Linux Mint / Ubuntu:

```sh
sudo apt update
sudo apt install qemu-system-x86 qemu-system-gui qemu-utils p7zip-full unzip curl xorriso \
    build-essential gcc-mingw-w64-i686 gcc-mingw-w64-x86-64
```

On EndeavourOS / Arch:

```sh
sudo pacman -Syu --needed qemu-desktop qemu-system-x86 qemu-img 7zip unzip curl \
    libisoburn base-devel mingw-w64-gcc
```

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
rather than deleting the existing guest disk. Neither boot configuration has
been exercised in this development environment.

## Local C tests and SerenityOS

```sh
make -C ports/serenity test
make -C ports/serenity parity
python3 ports/serenity/tests/pty_test.py ports/serenity/build/fail2play
```

For SerenityOS, build the OS and cross-toolchain following
https://github.com/SerenityOS/serenity/blob/master/Documentation/BuildInstructions.md.
Then select the actual Serenity C cross-compiler path in your checkout:

```sh
make -C ports/serenity BUILD=build/serenity CC=/absolute/path/to/serenity-cross-cc
```

Install the resulting executable into the Serenity build's Root/usr/local/bin
using its normal image sync/build procedure. The exact compiler path and
toolchain combination must be checked in the Serenity checkout; no Serenity
SDK was available for this milestone.

## Guest smoke tests

From each guest's console, navigate to the Fail2Play tools CD. Try the C
fallback first on ReactOS (c32.exe) and the Rust candidate first on LiberNT
(rust64.exe). For example:

```bat
c32.exe --today
c32.exe --game packet-paddle
rust64.exe --today
rust64.exe --game block-tarpit
```

Verify immediate movement with no Enter key, arrows, quit, Ctrl-C,
terminal restoration, screen redraw, absence of loader errors, and two or
more sequential sessions. Record the OS build, complete error message and
serial log for every failure. On LiberNT, also run all eight built-in Rust
games. Copy the binary into a guest-owned writable folder before testing
features that create SQLite files. Do not store persistent databases on
the read-only tools CD.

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

Only after the gates pass should the owner push the final branch.

## Validation recorded for this checkpoint

- Linux `cargo test --locked`: 175 passed, 0 failed, 5 existing ignored.
- C11 host compile: strict warnings; 5 model tests, CLI smoke and immediate
  keypress/terminal restoration via a PTY passed.
- C host undefined-behavior sanitizer: model and CLI checks passed.
- Rust/C solo parity: identical state for all 7,739 tested transitions in 24
  seeded key traces.
- Rust 1.85 LLVM-MinGW MSVCRT `i686-pc-windows-gnullvm` and
  `x86_64-pc-windows-gnullvm`: linked release executables with static compiler
  runtime; game/database logic has not been executed on a guest.
- C MSVCRT Win32 PE32 and PE32+ candidates linked with the same toolchain.
  The C binaries import only KERNEL32.dll and msvcrt.dll. Their import lists
  contain none of the newer Rust synchronization APIs noted above.
- GNU Rust targets were type-checked on both architectures with LLVM-MinGW
  for SQLite; full GNU-target linking requires the GCC-MinGW runtime
  libraries and was not completed with the LLVM compiler.
- QEMU, native Serenity SDK, Docker, and an NT test VM were unavailable.
  Shell scripts have syntax checks, but the installer, guest boots and ISO
  creation have not been exercised here.
