"""Host-side local terminal smoke test (Linux/Unix, Python 3)."""
import os
import pty
import select
import subprocess
import sys
import termios
import time

master, slave = pty.openpty()
original = termios.tcgetattr(slave)
proc = subprocess.Popen([sys.argv[1], "--game", "packet-paddle"],
                        stdin=slave, stdout=slave, stderr=slave)
data = bytearray()

def expect(needle):
    deadline = time.monotonic() + 5
    while needle not in data:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise AssertionError(f"missing {needle!r}")
        if select.select([master], [], [], remaining)[0]:
            chunk = os.read(master, 8192)
            if not chunk:
                raise AssertionError("premature EOF")
            data.extend(chunk)

try:
    expect(b"PADDLE ROW 8")
    assert not termios.tcgetattr(slave)[3] & termios.ICANON
    os.write(master, b"w")  # no newline
    expect(b"PADDLE ROW 6")
    os.write(master, b"q")  # no newline
    expect(b"ACCESS DENIED - SESSION CLOSED")
    assert proc.wait(timeout=5) == 0
    assert termios.tcgetattr(slave) == original
    print("PTY smoke: immediate movement, quit and restoration passed")
finally:
    if proc.poll() is None:
        proc.kill()
        proc.wait()
    os.close(master)
    os.close(slave)
