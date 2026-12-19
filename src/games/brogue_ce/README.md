# Brogue CE — adapter preview

Official Brogue Community Edition v1.14.1, pinned revision
`516bf818c6d9a624d2774fbd5f4ba74ddb1045a1` from
<https://github.com/BrogueCE/BrogueCE>. AGPL-3.0 upstream (see the supplied
LICENSE.txt and original corresponding source archive). No graphical frontend
or source asset recreation. Before remote deployment, provide players with a
public source link for the exact engine and build recipe and preserve notices.

## Mechanics and controls

Single-player procedural dungeon exploration, inventory, traps, consumables,
stealth, allies and monsters. Seek the Amulet of Yendor and escape.
Use vi movement (h/j/k/l/y/u/b/n), arrows, inventory i, descending > and
the native help/menu commands. Confirmations and text-entry prompts remain
native; ordinary actions must not require Enter. Ctrl-C disconnects the
session. Minimum actual terminal 100 columns × 34 rows (grow to 120×40).
No multiplayer, cross-session saves or host access. The adapter starts a new
run, forwards raw key bytes, and removes the temporary run directory on exit.

Native completed-run high scores are read from the private Brogue score file;
the shared scoreboard records point/depth/elapsed/outcome under brogue-ce.
An interrupted or unscored run records zero, not a fabricated game score.

## Test on Linux

```sh
sudo apt-get install build-essential git ca-certificates libncurses-dev ncurses-base
scripts/build-brogue-ce.sh
cargo build --release --locked
target/release/fail2play --game brogue-ce
python3 tests/test_external_pty.py brogue-ce
python3 tests/test_external_sandbox.py brogue-ce
```

Use the same single-game roster for Docker testing and run the PTY smoke test
with --ssh; manually verify movement, inventory, death, victory score format,
Ctrl-C and abrupt disconnect. The shared adapter uses private state and a
fail-closed Landlock+seccomp policy or Bubblewrap+seccomp fallback. Verify on
the actual deployment kernel; no unrestricted native fallback.

## Status

- [x] Separate game ID, adapter, build recipe, scoreboard parser, README.
- [x] Unit-test fixtures for native score parsing.
- [ ] Build pinned upstream static binary in the target Docker image.
- [ ] Live native movement, complete campaign, native score persistence.
- [ ] Concurrent isolation, CPU quota and public deployment review.
