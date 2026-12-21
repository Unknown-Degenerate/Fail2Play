"""Embed the original catalog directly from the Rust game's source, at build time."""
import json
import pathlib
import sys

levels = pathlib.Path(sys.argv[1]).read_text(encoding="ascii").strip().split("\n\n")
assert len(levels) == 474
with pathlib.Path(sys.argv[2]).open("w", encoding="ascii") as out:
    out.write("/* Generated from the_counter/levels.txt. */\n")
    out.write("static const char *const counter_levels[COUNTER_LEVELS] = {\n")
    for level in levels:
        out.write("    " + json.dumps(level + "\n") + ",\n")
    out.write("};\n")
