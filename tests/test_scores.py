"""Exercise the exact SQL used by the Rust recorder against SQLite."""
import pathlib
import re
import sqlite3
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
SOURCE = (ROOT / "src/games/block_tarpit/mod.rs").read_text()
SQL = re.search(r'"(BEGIN IMMEDIATE; INSERT INTO high_score.*?COMMIT;)"', SOURCE).group(1)

class RegistryTest(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.executescript((ROOT / "schema.sql").read_text())

    def record(self, ip, score, seconds):
        self.db.executescript(SQL.format(ip, score, seconds))

    def test_highest_score_and_matching_duration(self):
        self.record("192.0.2.1", 50, 60)
        self.record("192.0.2.1", 75, 42)
        self.record("192.0.2.1", 40, 200)
        self.assertEqual(self.db.execute("SELECT score,duration_seconds FROM high_score").fetchone(), (75, 42))
        self.record("192.0.2.1", 75, 51)
        self.assertEqual(self.db.execute("SELECT score,duration_seconds FROM high_score").fetchone(), (75, 51))

    def test_ip_separation(self):
        self.record("192.0.2.1", 75, 42)
        self.record("2001:db8::1", 26, 11)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM high_score").fetchone()[0], 2)

    def test_rank_limit(self):
        self.db.executemany("INSERT INTO high_score VALUES(?,?,?,?)", [(f"2001:db8::{i:x}", i, 1, 0) for i in range(10000)])
        self.db.commit()
        self.record("192.0.2.1", 10001, 100)
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM high_score").fetchone()[0], 10000)
        self.assertIsNone(self.db.execute("SELECT score FROM high_score WHERE score=0").fetchone())
        self.assertEqual(self.db.execute("SELECT MAX(score) FROM high_score").fetchone()[0], 10001)

if __name__ == "__main__":
    unittest.main()
