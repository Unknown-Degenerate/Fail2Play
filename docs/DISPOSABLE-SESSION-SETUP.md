# Disposable session setup

Test one game without changing the normal UTC rotation or using production
scores and shared worlds. Run these commands from a committed checkout on a
local Linux test machine with Git, Rust/Cargo and Docker Compose installed.

## Game arguments

Use one of the following IDs with `--game ID` for a direct local launch, or
as the sole entry in `rotation.conf` for an isolated SSH service.

| Game | ID |
|---|---|
| [Block-Tarpit](../src/games/block_tarpit/README.md) | `block-tarpit` |
| [Rogue Access](../src/games/rogue_access/README.md) | `rogue-access` |
| [The Counter](../src/games/the_counter/README.md) | `the-counter` |
| [The Depths](../src/games/the_depths/README.md) | `the-depths` |
| [NetHack](../src/games/nethack/README.md) | `nethack` |
| [Packet Paddle](../src/games/packet_paddle/README.md) | `packet-paddle` |
| [Brogue CE](../src/games/brogue_ce/README.md) | `brogue-ce` |
| [Packet Crossing](../src/games/packet_crossing/README.md) | `packet-crossing` |
| [Port Invaders](../src/games/port_invaders/README.md) | `port-invaders` |
| [Brute Force Bricks](../src/games/brute_force_bricks/README.md) | `brute-force-bricks` |
| [Angband](../src/games/angband/README.md) | `angband` |

## Create a temporary checkout

In a dedicated Bash terminal, from the repository root:

```sh
repo="$PWD"
lab="$(mktemp -d)"
git worktree add --detach "$lab/checkout" HEAD && cd "$lab/checkout" || exit 1

game=block-tarpit
unset TARPIT_SCORE_DB TARPIT_MATCH_DB TARPIT_COUNTER_DB TARPIT_DEPTHS_DB TARPIT_PADDLE_DB
```

Replace the value of `game` with any ID above. Keep this terminal open for
the cleanup commands. The worktree uses the current committed source; commit
local changes first if they are part of the test.

## Local session

```sh
cargo build --release --locked
target/release/fail2play --game "$game"
```

NetHack, Brogue CE and Angband require their native engine builds for local
Rust launches; their linked game READMEs give the build instructions. The
Docker image builds all three engines.

Use `target/release/fail2play --today` to print the scheduled game without
launching it. With no arguments, Fail2Play uses the normal UTC roster.

## Isolated Docker SSH session

From the temporary checkout, in the same terminal:

```sh
export COMPOSE_PROJECT_NAME="fail2play-test-$(date +%s)-$$"
export COMPOSE_FILE="$PWD/compose.yaml"
export FAIL2PLAY_SCORE_VOLUME="${COMPOSE_PROJECT_NAME}-scores"
export TARPIT_BIND_ADDRESS=127.0.0.1
export TARPIT_HOST_PORT=2222

printf '%s\n' "$game" > rotation.conf
./start.sh
docker compose exec -T fail2play /usr/local/bin/fail2play --today
```

The printed ID must match `$game` before you connect. If port 2222 is in use,
set `TARPIT_HOST_PORT` to a free port before starting; do not stop an existing
service. The automated SSH tests below use port 2222.

```sh
ssh -tt -p "$TARPIT_HOST_PORT" -o UserKnownHostsFile="$lab/known_hosts" visitor@127.0.0.1
```

Open a second terminal for multiplayer if needed (use the same port).
SSH clients cannot pass `--game` to change the server's selection. To select
a different game, set `game` again, update the disposable roster and rebuild
with `./start.sh`.

To launch a game directly inside the running test container, independently of
the SSH roster:

```sh
docker compose exec -u visitor \
  -e TARPIT_SCORE_DB=/data/highscores.sqlite3 \
  -e TARPIT_MATCH_DB=/run/tarpit/matches.sqlite3 \
  -e TARPIT_COUNTER_DB=/data/counter.sqlite3 \
  -e TARPIT_DEPTHS_DB=/data/depths.sqlite3 \
  -e TARPIT_PADDLE_DB=/run/tarpit/paddle.sqlite3 \
  fail2play /usr/local/bin/fail2play --game "$game"
```

## Test and inspect

With the matching game selected on the isolated SSH service at port 2222:

```sh
# Any of the eight built-in games:
python3 tests/test_live_keypress.py --ssh "$game"

# Native adapters — run only the test matching the selected game:
python3 tests/test_nethack_pty.py --ssh
python3 tests/test_external_pty.py brogue-ce --ssh
python3 tests/test_external_pty.py angband --ssh

./highscores.sh "$game"
```

The automated local SSH tests intentionally do not verify host keys; use them
only against this disposable loopback service. For local-only testing, use
`cargo test --locked` and the tests in the game README.

## Cleanup

Remove only the temporary service and its test volume. If Docker was started,
run the following guard and stop if teardown fails:

```sh
if [[ "$PWD" == "$lab/checkout" &&
      "$COMPOSE_PROJECT_NAME" == fail2play-test-* &&
      "$COMPOSE_FILE" == "$PWD/compose.yaml" &&
      "$FAIL2PLAY_SCORE_VOLUME" == "${COMPOSE_PROJECT_NAME}-scores" ]]; then
    docker compose down --volumes
else
    echo "Not the disposable Compose project; stop and check your environment."
    false
fi
```

After successful teardown (or if no Docker session was started), remove the
checkout and temporary host-key file:

```sh
cd "$repo"
git worktree remove --force "$lab/checkout"
rm -f "$lab/known_hosts"
rmdir "$lab"
unset COMPOSE_PROJECT_NAME COMPOSE_FILE FAIL2PLAY_SCORE_VOLUME TARPIT_BIND_ADDRESS TARPIT_HOST_PORT
```

Keep the Compose project and volume variables set until teardown succeeds.
The original checkout and its rotation roster remain unchanged.
