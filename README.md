# Fail2Play — Block-Tarpit

**v0.13.10 preview · Block-Tarpit defensive opponents**

An original falling-block terminal game on an isolated SSH honeypot.
The 10-column, 20-row well displays its bottom 16 rows, retaining the four
hidden rows for collision, line clears and multiplayer garbage. The terminal
header is always **ACCESS VERIFICATION**. The displayed **2000 rows for release**
milestone never ends play or grants real access. The row count increases
beyond the milestone; normal top-out and disconnect behavior remain.

## Play and test

```sh
cargo build --release --locked
target/release/fail2play --game block-tarpit
```

| Key | Action |
| --- | --- |
| A / D | Move |
| W | Rotate clockwise |
| Z | Rotate counterclockwise |
| S | Soft drop |
| X | Hard drop |
| Q / Ctrl-C | Quit |

The game supports automatic two-player duels, in-game ADH-D-DoS garbage,
special formations every fourth exact quad, and double scoring during a duel.
Superhuman-play protection can summon progressively stronger local bot
opponents, culminating in a master challenge. Human duels are not
interrupted. These are gameplay mechanics, never an authentication
decision or a real network attack.

## Quad-triggered cascades

Clearing at least four rows activates recursive gravity. Supported
fragments retain their original piece connections; unsupported fragments
fall and can clear additional rows. All chain rows count toward score and
the release challenge. One-to-three-line clears behave as before.
Any five-or-more-row clear always sends an exact-height special formation;
only exact four-row clears advance the four-quad cycle.

## Watch bot battles

```sh
cargo build --release --locked
FAIL2PLAY_BOT_DUEL="hunter seer" BOT_KEY_MS=45 target/release/fail2play --game block-tarpit
```

Available styles: steady, hunter and seer. Ctrl-C stops the local exhibition.

To let the master pilot play privately through the live detector:

```sh
FAIL2PLAY_MASTER_TEST=1 target/release/fail2play --game block-tarpit
```

This operator test does not join matchmaking or write scores.

For a more cautious endurance pilot, use:

```sh
BOT_SEED=17 FAIL2PLAY_SURVIVOR_TEST=1 target/release/fail2play --game block-tarpit
```

The [operator bot lab](docs/BLOCK-TARPIT-BOT-LAB.md) compares all 11
configurations in paired duels and solo survival and writes a CSV report.
The production Divine Smite opponent is unchanged.

## Deployment

```sh
./start.sh
docker compose exec -T fail2play /usr/local/bin/fail2play --today
ssh -tt -p 2222 visitor@127.0.0.1
```

This branch is pinned to Block-Tarpit for validation. Enable the validated
game IDs in `rotation.conf` to restore daily UTC rotation. Keep the existing
score volume. Rebuilding disconnects active sessions.

## Validation and scores

```sh
cargo test --locked
cargo build --release --locked
python3 tests/test_live_keypress.py
python3 tests/test_match_db.py
python3 tests/test_garbage_formations.py
./highscores.sh block-tarpit
# After starting the isolated SSH service:
python3 tests/test_live_keypress.py --ssh block-tarpit
python3 tests/test_duel_ssh.py
```

See the [Block-Tarpit README](src/games/block_tarpit/README.md) for the
game mechanics, defensive opponents, formations and remaining validation.

## Other implemented games

- [Rogue Access](src/games/rogue_access/README.md)
- [The Counter](src/games/the_counter/README.md)
- [The Depths](src/games/the_depths/README.md)
- [NetHack](src/games/nethack/README.md)
- [Packet Paddle](src/games/packet_paddle/README.md)
- [Brute Force Bricks](src/games/brute_force_bricks/README.md)
- [Roadmap and release gates](docs/ROADMAP.md)

Survivor and Divine Smite now use a Seer-derived three-ply strategy. The
operator bot lab compares configurable random-placement rates and historical baselines.

New visitors play solo for 15 seconds before automatic duels or defenses.
The [Smite calibration lab](docs/BLOCK-TARPIT-BOT-LAB.md) measures duel efficiency and actual CPU time; Divine Smite won all 40 calibration and validation duels at 60 ms, 0% dilution and baseline victory weighting. Projected processing CPU was 1.99% of one core; live aggregate testing remains pending.
