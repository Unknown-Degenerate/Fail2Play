"""Offline tests of backup validation using real SQLite files, not Docker."""
import importlib.util
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("persistence", ROOT / "scripts/verify-persistence.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class PersistenceTest(unittest.TestCase):
    def test_legacy_scores_and_wal_backup(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            live = sqlite3.connect(folder / "live.sqlite3")
            live.execute("PRAGMA journal_mode=WAL")
            live.execute("CREATE TABLE high_score(source_ip TEXT PRIMARY KEY,score INTEGER NOT NULL CHECK(score>=0),duration_seconds INTEGER NOT NULL CHECK(duration_seconds>=0),updated_at INTEGER NOT NULL)")
            live.execute("INSERT INTO high_score VALUES('192.0.2.1',123,45,0)")
            live.commit()
            live.executescript((ROOT / "schema.sql").read_text())
            live.execute("INSERT INTO game_high_score VALUES('the-counter','192.0.2.2',5,1,9,'quit',0)")
            live.commit()
            before = folder / "before.sqlite3"
            after = folder / "after.sqlite3"
            for path in (before, after):
                with sqlite3.connect(path) as copy:
                    live.backup(copy)
            required = module.DATABASES["highscores.sqlite3"]
            a = module.inspect(before, required)
            b = module.inspect(after, required)
            self.assertEqual(a,b)
            self.assertEqual(a[1], {"game_high_score":1, "high_score":1})
            live.execute("UPDATE high_score SET score=456")
            live.commit()
            with sqlite3.connect(after) as copy:
                live.backup(copy)
            self.assertNotEqual(a, module.inspect(after, required))
            live.close()

    def test_missing_tables_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "empty.sqlite3"
            with sqlite3.connect(path) as db:
                db.execute("CREATE TABLE other(name TEXT)")
            with self.assertRaisesRegex(RuntimeError, "Missing expected tables"):
                module.inspect(path, {"high_score"})

    def test_missing_database_does_not_create_backup(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "counter.sqlite3"
            with patch.object(module, "compose") as run:
                run.return_value.returncode = 44
                self.assertIsNone(module.snapshot("counter.sqlite3", path))
                self.assertFalse(path.exists())

    def test_failed_backup_is_not_accepted(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "highscores.sqlite3"
            with patch.object(module, "compose") as run:
                run.return_value.returncode = 5
                with self.assertRaisesRegex(RuntimeError, "Backup failed"):
                    module.snapshot("highscores.sqlite3", path)


if __name__ == "__main__":
    unittest.main()
