# Angband — native adapter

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

## Controls

| Key | Action |
|---|---|
| Numeric keypad / arrows | Move |
| Vi movement keys | Move when enabled by the native keyset |
| `i` | Inventory |
| `>` / `<` | Descend / ascend stairs |
| ? | Help |
| Ctrl-C | Exit without a shell |

Text-entry and confirmation prompts retain native behavior.
Minimum 80×24 real terminal, 120×40 recommended. No host authentication
change or release access. The scoreboard imports points and maximum
depth from the size-limited 4.2.5 score record; unscored endings record zero.
A native winning score entry is required to record a winner.

See the [third-party notices](../../../NOTICE) for source and distribution details.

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
bundled UTF-8 locale and a private PTY with size-limited I/O. For SSH testing, follow the [disposable session setup](../../../docs/DISPOSABLE-SESSION-SETUP.md).
Verify birth, movement, inventory, saves, deaths, score import, repeated
connects, disconnection and simultaneous sessions on the actual server.

## Troubleshooting private directory startup

If the engine reports `Cannot create '/Angband'`, rebuild the Rust
adapter. It passes explicit relative user, save, panic, score and
archive directories before character selection, inside the private session
root. No root directory creation or reduced sandbox confinement is needed.
The existing pinned native build can be reused. The static probe verifies
these arguments and a writable private score file; retest real character
birth and movement on the deployment host.
