"""Verify canonical colored cells and preview geometry in the actual ANSI renderer."""
import os
import re
import subprocess
import sys

shapes = (
    ((0, 0), (1, 0), (2, 0), (3, 0)),  # I
    ((0, 0), (0, 1), (1, 1), (2, 1)),  # J
    ((2, 0), (0, 1), (1, 1), (2, 1)),  # L
    ((0, 0), (1, 0), (0, 1), (1, 1)),  # O
    ((1, 0), (2, 0), (0, 1), (1, 1)),  # S
    ((1, 0), (0, 1), (1, 1), (2, 1)),  # T
    ((0, 0), (1, 0), (1, 1), (2, 1)),  # Z
)
palette = (45, 69, 215, 222, 77, 141, 203)
sgr = re.compile(r"\x1b\[(?:48;5;(\d+)|0)m")
env = dict(os.environ, TERM="xterm-256color")
env.pop("NO_COLOR", None)

def decode(line):
    """Decode only the known SGR background and reset commands."""
    chars, colors = [], []
    color = None
    offset = 0
    for m in sgr.finditer(line):
        chunk = line[offset:m.start()]
        chars.extend(chunk)
        colors.extend([color] * len(chunk))
        color = int(m.group(1)) if m.group(1) is not None else None
        offset = m.end()
    chars.extend(line[offset:])
    colors.extend([color] * len(line[offset:]))
    assert color is None, "colour leaked beyond the row"
    return "".join(chars), colors

for kind, shape in enumerate(shapes):
    raw = subprocess.check_output([sys.argv[1], str(kind)], env=env, text=True)
    rows = [decode(row) for row in raw.splitlines() if row.startswith("|")]
    assert len(rows) == 16
    for y, (text, colors) in enumerate(rows):
        assert len(text) == len(colors) == 77, (kind, y, text)
        assert all(text[x] == "|" and colors[x] is None for x in (0, 21, 25, 51, 55, 76))
        for x in range(10):
            expected = palette[kind] if (x - 1, y) in shape or (x - 5, y - 5) in shape else 245 if (x, y) == (0, 15) else None
            for start in (1, 56):
                pos = start + x * 2
                assert text[pos:pos+2] == "  "
                assert colors[pos:pos+2] == [expected, expected], (kind, x, y, colors)
        if 1 <= y <= 4:
            for x in range(4):
                pos = 34 + x * 2
                expected = palette[kind] if (x, y - 1) in shape else None
                assert text[pos:pos+2] == "  "
                assert colors[pos:pos+2] == [expected, expected]
        else:
            assert all(c is None for c in colors[26:51])
    assert f"NEXT PIECE: {'IJLOSTZ'[kind]}" in raw
    plain = subprocess.check_output([sys.argv[1], str(kind)], env=dict(env, NO_COLOR="1"), text=True)
    assert not sgr.search(plain)
    plain_rows = [row for row in plain.splitlines() if row.startswith("|")]
    for y, row in enumerate(plain_rows):
        assert len(row) == 77
        for x in range(10):
            expected = "@" if (x - 1, y) in shape else "IJLOSTZ"[kind] if (x - 5, y - 5) in shape else "#" if (x, y) == (0, 15) else " "
            assert row[1+2*x:3+2*x] == expected*2
print("All seven canonical tetrominoes: exact active/settled/preview/rival geometry and color; gray garbage; no color leaks; ASCII fallback passed")
