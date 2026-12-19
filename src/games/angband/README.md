# Angband — adapter preview

Official Angband 4.2.5, revision
`69e24dbb001818d5f902215e7a474d122e12202c` from
<https://github.com/angband/angband>. Upstream offers GPLv2 or the Angband
license; use the GPLv2 distribution option. Preserve original notices and
provide the corresponding source, including the small relative-path patch
and build recipe distributed with the engine.

Explore a persistent-within-session dungeon, create a character, use
equipment, magic, consumables and tactical combat. The final objective is
defeating Morgoth. The game is single-player; every SSH session begins a new
character. Saves and scores are private to the session and are discarded
when it ends after importing any completed native score.

Use numeric keypad movement, arrows, vi keys if enabled by the native
keyset, i for inventory, >/< for stairs, ? for help. Text-entry and
confirmation prompts retain native behavior. Ctrl-C exits without a shell.
Minimum 80×24 real terminal, 120×40 recommended. No host authentication
change or release access. The independent board imports points and maximum
depth from the bounded 4.2.5 score record; unscored endings record zero.
A native winner is recorded only from the native winning score entry.

## Build and test

```sh
sudo apt-get install build-essential autoconf automake libtool pkg-config git ca-certificates libncurses-dev ncurses-base locales
scripts/build-angband.sh
cargo build --release --locked
target/release/fail2play --game angband
python3 tests/test_external_pty.py angband
python3 tests/test_external_sandbox.py angband
```

The static curses engine uses the same fail-closed external sandbox as
Brogue CE with immutable resource aliases, private writable lib/ directories,
bundled UTF-8 locale and a bounded private PTY. A real SSH test requires a
single-game build and `python3 tests/test_external_pty.py angband --ssh`.
Verify birth, movement, inventory, saves, deaths, score import, repeated
connects, disconnection and simultaneous sessions on the actual server.

## Status

- [x] Adapter, pinned build recipe, game registry, score parser fixtures.
- [ ] Verify upstream compilation and native movement on deployment host.
- [ ] Verify real native death/win score records and isolated state.
- [ ] Verify Docker resource bounds and both sandbox routes.
- [ ] Complete licensing/source availability review and campaign tests.

### Private directory startup fix

If the engine reports `Cannot create '/Angband'`, rebuild the Rust
adapter. It now passes explicit relative user, save, panic, score and
archive directories before character selection, inside the private session
root. No root directory creation or reduced sandbox confinement is needed.
The existing pinned native build can be reused. The static probe verifies
these arguments and a writable private score file; retest real character
birth and movement on the deployment host.
