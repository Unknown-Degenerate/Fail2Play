# Packet Paddle

An original Rust adapter for a terminal paddle arcade. No
third-party game code, levels, images, sound or other assets are imported.

## Gameplay

- The arena is 36 columns by 14 rows, with a five-cell paddle on each side.
- Begin immediately against a deliberately imperfect AI. After 30 seconds,
  each visitor becomes eligible for automatic multiplayer. Solo gameplay
  continues while waiting; completed practice rounds restart after one second.
- A packet moves one horizontal cell and up to one vertical cell per tick
  (nominal 100 ms). It reflects from the upper/lower arena walls.
- Paddle displacement is two cells per accepted movement action, clamped
  to the arena. A center hit redirects the packet straight; upper/lower
  hits steer it toward that edge. Missing a packet awards the other player
  a point and starts an eight-tick serve countdown.
- First to seven wins. The next serve travels toward the conceding player.
  Human duels end on victory, defeat or disconnection; AI practice repeats
  until matchmaking, quit or session timeout. No game grants real SSH access.
- The AI moves one cell every third tick toward the predicted impact with limited
  periodic aiming errors, or returns toward center while the packet travels away.
  An idle player loses; anticipating rebounds can beat the AI.

## Controls

| Key | Function |
| --- | --- |
| W / K / 8 / up arrow | Move up during a match |
| S / J / 2 / down arrow | Move down during a match |
| Q or Ctrl-C | Exit from any screen |

The controls accept individual keypresses. Both common arrow escape formats
(CSI and SS3) are decoded. Direction input is coalesced to one movement per
step; Enter is not needed. The shared terminal layer restores the PTY on exit.

## Multiplayer and scoring

Each eligible queue entrant has an internal room ID and a left/right side, not a
public IP address. The oldest live waiting player receives the next
entrant. Two players share one authoritative game; four form two isolated
pairs. The transactional SQLite state is stored in
`/run/tarpit/paddle.sqlite3` in the deployed container (local fallback
`paddle.sqlite3`, configuration override `TARPIT_PADDLE_DB`).

Both players read the same ball, paddles, points and rally. A single
transaction updates a move and advances at most one simulation tick per
deadline, regardless of which player polls. Slow sessions do not catch up
with unbounded tick bursts. Rows are validated, room IDs are not reused,
and stale players expire after 15 seconds. A departed or completed duel
cannot be re-paired, and its final state is retained until the remaining
player leaves. Up to 16 rooms can exist at once. The queue is polled at a
limited rate while practice continues; a new authoritative duel begins at
0–0. A 30-minute practice or duel timeout bounds sessions. Unfinished matches
cannot be resumed after disconnect or container restart. There is one AI
difficulty and no human-duel rematch or spectator mode.

Points are 100 per goal, 5 per successful return, and a 250-point win bonus.
Scores are stored under `packet-paddle` in the existing `game_high_score`
table; solo and duel scores use the same formula and scoreboard. The best score
reached in the session is retained across practice rounds and transition;
the outcome records how the session ended. Human duel losses use
the existing `dead` outcome label, wins `cleared`, and ordinary departures
`quit` or `disconnect`. No database migration or legacy score reset is
required. Game depth is zero.

```sh
./highscores.sh packet-paddle
```

## Validation

Local Linux:

```sh
cargo test --locked
cargo build --release --locked
target/release/fail2play --today
python3 tests/test_packet_paddle_pty.py --complete
python3 tests/test_live_keypress.py
python3 tests/test_rotation.py
python3 tests/test_game_scores.py
sh tests/test_cpu_quota.sh
```

For SSH testing, follow the [disposable session setup](../../../docs/DISPOSABLE-SESSION-SETUP.md), then run
`python3 tests/test_packet_paddle_pty.py --ssh`.

## CPU load test

```sh
target/release/fail2play --benchmark packet-paddle --bots 8 --seconds 60
```

See [local bot benchmarking](../../../docs/BOT-BENCHMARK.md) for private test rooms,
per-game CPU reports and Docker resource limits.
