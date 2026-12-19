# Fail2Play — Packet Paddle

**v0.12.1 preview · games/packet-paddle**

Original terminal paddle arcade. Immediate play against AI; after 30 seconds,
two eligible sessions automatically start a shared human duel. AI practice
rounds restart until pairing or session exit. No game grants SSH access.

See [gameplay, controls, scoring, multiplayer and validation](src/games/packet_paddle/README.md).

```sh
cargo build --release --locked
target/release/fail2play --game packet-paddle
python3 tests/test_packet_paddle_pty.py --complete
```

Automatic matchmaking and real SSH validation are pending. See
[the integration branch](https://github.com/Unknown-Degenerate/Fail2Play/tree/games/integration-carousel)
for the full eleven-game carousel. Existing development documentation and
earlier games remain in this branch.
