"""Generate the C catalog from Fail2Play's original Rust source."""
import pathlib
import re
import sys

source = pathlib.Path(sys.argv[1]).read_text()
levels = source.split("const LEVELS:", 1)[1].split("const TITLES:", 1)[0]
rows = re.findall(r'b"([.#23X]{12})"', levels)
titles = re.findall(r'"([^"]+)"', source.split("const TITLES:", 1)[1].split("=", 1)[1].split(";", 1)[0])
assert len(rows) == 24 * 6 and len(titles) == 24
lines = ["/* Generated from brute_force_bricks/model.rs; do not edit. */",
         "static const char levels[24][6][13] = {"]
for n in range(24):
    lines.append("    {" + ", ".join(f'"{r}"' for r in rows[n*6:n*6+6]) + "},")
lines += ["};", "static const char *const titles[24] = {"]
lines.extend(f'    "{title}",' for title in titles)
lines += ["};", ""]
pathlib.Path(sys.argv[2]).write_text("\n".join(lines))
