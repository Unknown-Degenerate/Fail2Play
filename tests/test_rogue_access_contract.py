"""Static checks of the Rust expedition rules; gameplay executes in cargo test."""
import re
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
ENGINE=(ROOT/"src/games/rogue_access/dungeon.rs").read_text()
UI=(ROOT/"src/games/rogue_access/mod.rs").read_text()
class RogueContracts(unittest.TestCase):
    def test_varied_entry_exit_and_boss_gate(self):
        self.assertIn("let entry=centers[rng.next(centers.len())]",ENGINE)
        self.assertIn("let exit=candidates[rng.next(candidates.len())]",ENGINE)
        self.assertRegex(ENGINE,r"if depth<=2\s*\{2\}\s*else\s*\{3\}")
        self.assertIn("if self.floor.boss_alive()",ENGINE)
        self.assertIn("self.sector+=1",ENGINE)

    def test_hidden_keyboard_aliases(self):
        for num,vi in [("7","y"),("9","u"),("1","b"),("3","n")]:
            self.assertIn(f"b'{vi}'|b'{num}'",ENGINE)
        draw=UI.split("fn draw(",1)[1].split("fn save(",1)[0].lower()
        self.assertNotIn("numpad",draw)
        self.assertNotIn("keypad",draw)
        self.assertIn("g pick up  i inventory  v offering",draw)

    def test_inventory_and_offerings_are_bounded(self):
        self.assertIn("pub const INVENTORY_CAP: usize = 9",ENGINE)
        self.assertIn("self.inventory.len()>=INVENTORY_CAP",ENGINE)
        self.assertIn("self.inventory.remove(i);self.floor.altar_uses-=1",ENGINE)
        self.assertIn("self.inventory[index]=ItemKind::Weapon(self.weapon)",ENGINE)
        self.assertIn("if self.player==mark",ENGINE)
        self.assertNotIn("Command::new",ENGINE)

if __name__=="__main__":
    unittest.main()
