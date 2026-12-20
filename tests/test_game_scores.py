"""Exercise the exact new per-game SQL and upgrade against Python SQLite."""
from pathlib import Path
import re
import sqlite3
import unittest

ROOT=Path(__file__).resolve().parents[1]
SRC=(ROOT/"src/score.rs").read_text()
UPSERT=re.search(r'const UPSERT: &str = "([^"]+)";',SRC).group(1)
PRUNE=re.search(r'const PRUNE: &str = "([^"]+)";',SRC).group(1)
SCHEMA=(ROOT/"schema.sql").read_text()

class TestGameScores(unittest.TestCase):
    def setUp(self):
        self.db=sqlite3.connect(":memory:")
        # Simulate an existing legacy volume before the new schema is installed.
        self.db.executescript(SCHEMA.split("-- New titles")[0])
        self.db.execute("INSERT INTO high_score VALUES(?,?,?,?)",("192.0.2.10",43,41,0))
        self.db.executescript(SCHEMA)
        self.db.executescript(SCHEMA)

    def record(self,game,ip,score,depth,seconds,outcome):
        self.db.execute(UPSERT,(game,ip,score,depth,seconds,outcome))
        self.db.execute(PRUNE,(game,))

    def test_upgrade_does_not_change_legacy_scores(self):
        self.assertEqual(self.db.execute("SELECT source_ip,score,duration_seconds FROM high_score").fetchall(),
                         [("192.0.2.10",43,41)])
        self.record("rogue-access","192.0.2.10",500,4,60,"dead")
        self.assertEqual(self.db.execute("SELECT score FROM high_score").fetchone(),(43,))

    def test_best_runs_keep_matching_depth_duration_and_outcome(self):
        self.record("rogue-access","192.0.2.10",100,2,20,"quit")
        self.record("rogue-access","192.0.2.10",150,2,10,"playing")
        self.record("rogue-access","192.0.2.10",140,4,99,"dead")
        self.record("rogue-access","192.0.2.10",150,3,15,"dead")
        self.record("rogue-access","192.0.2.10",150,3,20,"playing")
        self.record("rogue-access","192.0.2.10",150,3,20,"quit")
        self.assertEqual(self.db.execute("SELECT score,depth,duration_seconds,outcome FROM game_high_score").fetchone(),
                         (150,3,20,"quit"))

    def test_per_game_retention_independent(self):
        self.db.executemany("INSERT INTO game_high_score VALUES(?,?,?,?,?,?,?)",
            [("rogue-access",f"2001:db8::{i:x}",i,1,1,"quit",0) for i in range(10000)])
        self.record("the-counter","192.0.2.11",1,0,8,"quit")
        self.record("rogue-access","192.0.2.10",10001,5,120,"cleared")
        self.assertEqual(self.db.execute("SELECT game_id,count(*) FROM game_high_score GROUP BY game_id").fetchall(),
                         [("rogue-access",10000),("the-counter",1)])
        self.assertEqual(self.db.execute("SELECT MIN(score) FROM game_high_score WHERE game_id='rogue-access'").fetchone(),(1,))

if __name__=="__main__":
    unittest.main()
