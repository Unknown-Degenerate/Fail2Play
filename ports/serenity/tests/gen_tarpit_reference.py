"""Build a standalone oracle from unchanged Rust models, not a rewritten reference."""
import json
from pathlib import Path
import sys

root = Path(sys.argv[1]).resolve()
core = (root / "mod.rs").read_text()
defense = (root / "defense.rs").read_text()
bot = (root / "bot.rs").read_text()
pieces = [
    '#![allow(dead_code)]',
    f'#[path = {json.dumps(str(root / "cascade.rs"))}] mod cascade;',
    f'#[path = {json.dumps(str(root / "garbage.rs"))}] mod garbage;',
    'use std::io::{self, Write}; use std::time::Duration;',
    'use garbage::{Attack, AttackCycle, FORMATIONS, FULL_ROW};',
    'struct Snapshot { board:Vec<u8>, score:u64, lines:u64 }',
    core[core.index("const WIDTH:"):core.index("    fn render(")] + '}',
    'mod bot { use super::{Game, HEIGHT, SHAPES, VANISH_ROWS, WIDTH};'
    + bot[bot.index("type Board ="):bot.index("pub struct Bot {")] + '}',
    'mod defense { use super::{Game, Piece, WIDTH, HEIGHT}; use std::collections::VecDeque;'
    + defense[defense.index("pub(super) fn place_for_tier_legacy"):defense.index("#[cfg(test)]")] + '}',
    Path(sys.argv[2]).read_text(),
]
Path(sys.argv[3]).write_text("\n".join(pieces))
