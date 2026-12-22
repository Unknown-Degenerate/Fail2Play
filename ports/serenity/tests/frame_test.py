"""Validate changed row rendering and stale-cell removal with real output."""
import subprocess
import sys
import re

first, second, third, leave = subprocess.check_output([sys.argv[1]]).split(b"\x1e")
assert first.count(b"\x1b[2J") == 1
assert b"unchanged" in first and b"AAAA" in first and b"removed row" in first
assert b"\x1b[2J" not in second and b"unchanged" not in second
assert b"\x1b[2;1H\x1b[48;5;45mB\x1b[0m" in second
# Former row two length = 11; new content only one cell; old row three = 11.
plain = re.sub(rb"\x1b\[[0-9;]*[Hm]", b"", second)
assert plain == b"B" + b" " * 21, plain
assert third == b"", third
assert b"\x1b[?25h" in leave
print("Buffered frame: single clear, only changed rows, color reset, shorter/removed cells erased, identical frame emits nothing")
