"""Offline checks of the exact production SQL for The Depths."""
from pathlib import Path
import sqlite3
import unittest
import tempfile

ROOT=Path(__file__).resolve().parents[1]
SCHEMA=(ROOT/"src/games/the_depths/schema.sql").read_text()

class DepthsSchema(unittest.TestCase):
    def setUp(self):
        self.db=sqlite3.connect(":memory:")
        self.db.executescript(SCHEMA)
        self.db.execute("INSERT INTO depths_world VALUES(1,123,0,0,3,0,63,NULL)")
        self.db.execute("INSERT INTO depths_players VALUES(1,30,12,40,3,0,0,0,0,100)")
    def tearDown(self):self.db.close()
    def test_conflicting_positions_and_invalid_stats_fail(self):
        for values in [(2,30,12,40,3,0,0,0,0,100),(2,435,12,40,3,0,0,0,0,100),
                       (2,31,0,40,3,0,0,0,0,100),(2,31,12,41,3,0,0,0,0,100),
                       (2,31,12,40,9,0,0,0,0,100),(2,31,12,40,3,2,0,0,0,100)]:
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("INSERT INTO depths_players VALUES(?,?,?,?,?,?,?,?,?,?)",values)
    def test_item_stack_and_enemy_bounds(self):
        self.db.execute("INSERT INTO depths_items VALUES(30,0,8)")
        for values in [(30,0,1),(31,1,2),(31,3,1),(435,0,1)]:
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("INSERT INTO depths_items VALUES(?,?,?)",values)
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO depths_enemies VALUES(6,50,3)")
    def test_transaction_rollback_keeps_inventory_and_position(self):
        self.db.commit()
        self.db.execute("BEGIN IMMEDIATE")
        self.db.execute("UPDATE depths_players SET position=31,food=2 WHERE id=1")
        self.db.execute("INSERT INTO depths_items VALUES(30,0,1)")
        self.db.rollback()
        self.assertEqual(self.db.execute("SELECT position,food FROM depths_players").fetchone(),(30,3))
        self.assertEqual(self.db.execute("SELECT count(*) FROM depths_items").fetchone(),(0,))
    def test_persistence_reopen(self):
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/"world.sqlite3"
            with sqlite3.connect(path) as db:
                db.executescript(SCHEMA)
                db.execute("INSERT INTO depths_world VALUES(1,123,8,4,3,1,63,NULL)")
                db.execute("INSERT INTO depths_corpses VALUES(2,30,4)")
            with sqlite3.connect(path) as db:
                self.assertEqual(db.execute("SELECT seed,unlocked,tick FROM depths_world").fetchone(),(123,1,4))
                self.assertEqual(db.execute("SELECT player_id FROM depths_corpses").fetchone(),(2,))
if __name__=="__main__":unittest.main()
