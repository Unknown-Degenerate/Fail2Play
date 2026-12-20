"""Offline contracts for the supplied ten-column formation masks and docs."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
GARBAGE = (ROOT / "src/games/block_tarpit/garbage.rs").read_text()
GAME = (ROOT / "src/games/block_tarpit/mod.rs").read_text()

def masks():
    const=GARBAGE.split("pub const FORMATIONS:",1)[1].split("= [",1)[1].split("];",1)[0]
    return [re.findall(r"0b([01]+)",f)
            for f in re.findall(r"&\[([^\]]+)\]",const) if "0b" in f]

class FormationsTest(unittest.TestCase):
    def test_ten_distinct_valid_masks(self):
        rows = masks()
        self.assertIn("const WIDTH: usize = 10;", GAME)
        self.assertEqual(len(rows), 10)
        self.assertEqual(len({tuple(f) for f in rows}), 10)
        self.assertEqual([len(f) for f in rows],[2,3,3,4,3,4,3,3,3,8])
        for formation in rows:
            for row in formation:
                self.assertEqual(len(row), 10)
                self.assertIn("0", row)
                self.assertIn("1", row)

    def test_hidden_buffer_geometry_and_visible_render_are_separate(self):
        self.assertIn("const VISIBLE_HEIGHT: usize = 16;",GAME)
        self.assertIn("const VANISH_ROWS: usize = 4;",GAME)
        self.assertIn("const HEIGHT: usize = VISIBLE_HEIGHT + VANISH_ROWS;",GAME)
        self.assertIn("for y in 0..VISIBLE_HEIGHT {",GAME)
        self.assertIn("let board_y = VANISH_ROWS + y;",GAME)
        self.assertIn("self.cell_at(x,board_y)",GAME)
        self.assertIn("duel.snapshot.board.get(board_y*WIDTH+x)",GAME)
        self.assertIn("Vec::with_capacity(WIDTH*HEIGHT)",GAME)
        self.assertIn("board BLOB NOT NULL CHECK(length(board) = 200)",
                      (ROOT/"match_schema.sql").read_text())

    def test_documentation_matches_all_masks(self):
        expected=["\n".join(r.translate(str.maketrans("01",".#")) for r in f)
                  for f in masks()]
        content = (ROOT / "docs/GARBAGE-FORMATIONS.md").read_text()
        self.assertEqual(re.findall(r"```text\n([.#\n]+?)\n```", content), expected)
        readme = (ROOT / "src/games/block_tarpit/README.md").read_text()
        self.assertIn("../../../docs/GARBAGE-FORMATIONS.md", readme)
        self.assertEqual(re.findall(r"```text\n([.#\n]+?)\n```", readme), [],
                         "Formation diagrams belong in the canonical document")

    def test_receiver_selection_and_cadence_are_wired_into_game(self):
        self.assertIn("(1..=2).contains(&occupied)", GARBAGE)
        self.assertIn("last.filter(|&index| index < eligible)", GARBAGE)
        self.assertIn("if self.quads == 4", GARBAGE)
        self.assertIn("5..=20 => Attack::cascade(cleared as u8)", GARBAGE)
        self.assertIn("garbage::sized_formation(index,rows)", GAME)
        self.assertIn("if !self.versus { return Attack::default(); }", GAME)
        self.assertIn("self.attack_cycle.attack(cleared)", GAME)
        self.assertIn("let occupied=self.occupied_rows();", GAME)
        self.assertIn("garbage::select(occupied,self.last_formation,entropy)", GAME)
        self.assertIn("self.last_formation=Some(index);", GAME)
        self.assertIn("if changed { game.reset_attack_cycle(); }", GAME)
        self.assertIn("self.board.iter().filter", GAME)

if __name__ == "__main__":
    unittest.main()
