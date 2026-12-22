"""Host-side local terminal smoke test (Linux/Unix, Python 3)."""
import os
import pty
import select
import subprocess
import sys
import termios
import time


def verify(game, steps, ending=b"ACCESS DENIED - SESSION CLOSED", clears=1):
    master, slave = pty.openpty()
    original = termios.tcgetattr(slave)
    proc = subprocess.Popen([sys.argv[1]] + (["--game", game] if game is not None else []),
                            stdin=slave, stdout=slave, stderr=slave)
    data = bytearray()
    transcript = bytearray()

    def expect(needle):
        deadline = time.monotonic() + 5
        while needle not in data:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise AssertionError(f"{game}: missing {needle!r}")
            if select.select([master], [], [], remaining)[0]:
                chunk = os.read(master, 8192)
                if not chunk:
                    raise AssertionError("premature EOF")
                data.extend(chunk)
                transcript.extend(chunk)
        data.clear()

    try:
        for key, needle in steps:
            if key:
                os.write(master, key)  # no newline
            expect(needle)
            assert not termios.tcgetattr(slave)[3] & termios.ICANON
        os.write(master, b"q")
        expect(ending)
        assert proc.wait(timeout=5) == 0
        assert termios.tcgetattr(slave) == original
        assert transcript.count(b"\x1b[2J") == clears, f"{game}: full-screen clear count {transcript.count(bytes([27])+b'[2J')}"
        print(f"{game}: immediate movement, quit and restoration passed")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


verify("packet-paddle", [(None, b"PADDLE ROW 8"), (b"w", b"PADDLE ROW 6"),
                        (b"\x1b[B", b"PADDLE ROW 8")])
verify("the-counter", [(None, b"MOVES 0"), (b"d", b"MOVES 1"),
                       (b"\x1b[D", b"MOVES 2"), (b"r", b"Room reset.")])
verify("packet-crossing", [(None, b"ROW 15 | COL 17"), (b"d", b"ROW 15 | COL 18"),
                           (b"\x1b[D", b"ROW 15 | COL 17")])

verify("block-tarpit", [(None, b"SCORE: 0"), (b"x", b"SCORE: 5"),
                         (b"x", b"SCORE: 10")], ending=b"Rows cleared: 0 | Pieces placed: 2")

verify("brute-force-bricks", [(None, b"PADDLE COL 31"), (b"d", b"PADDLE COL 34"),
                             (b" ", b"BALL ACTIVE"),
                             (b"p", b"PAUSED: P TO RESUME"), (b"p", b"BALL ACTIVE")])

verify("brute-force-bricks", [(None, b"PADDLE COL 31"), (b"\x1b[D", b"PADDLE COL 28")])

verify("port-invaders", [(None, b"SHIP COL 20"), (b"d", b"SHIP COL 21"),
                         (b"f", b"SHOTS 1"), (b"e", b"PULSES 0")])
verify("rogue-access", [(None, b"TURNS 0"), (b"i", b"INVENTORY"), (b"i", b"HJKL/WASD MOVE"),
                         (b".", b"TURNS 1")])
verify("the-depths", [(None, b"TURNS 0"), (b"i", b"INVENTORY"), (b"i", b"WASD/HJKL MOVE"),
                       (b".", b"TURNS 1")])
verify(None, [(None, b"FAIL2PLAY | LOCAL GAMES"), (b"\x1b[B", b"> 2. The Counter"),
              (b"\r", b"THE COUNTER | SOLO"), (b"d", b"MOVES 1")], clears=2)
verify(None, [(None, b"FAIL2PLAY | LOCAL GAMES"), (b"7", b"ROGUE ACCESS"),
              (b".", b"TURNS 1")], clears=2)
