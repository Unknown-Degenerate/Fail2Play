"""Exercise the Rust match registry's SQL transitions using Python's SQLite."""
import pathlib
import re
import sqlite3
import unittest

ROOT=pathlib.Path(__file__).resolve().parents[1]
SOURCE=(ROOT/"src/games/block_tarpit/multiplayer.rs").read_text()

def sql_start(prefix):
    return next(statement for statement in re.findall(r'"([^"]*)"',SOURCE)
                if statement.startswith(prefix))

PAIR=sql_start("UPDATE match_player SET partner=CASE")
SEND=sql_start("UPDATE match_player SET incoming=MIN")
RESET=sql_start("UPDATE match_player SET incoming=0")
UNPAIR=sql_start("UPDATE match_player SET partner=NULL, pause_until_ms=0")
REMOVE_STALE=sql_start("DELETE FROM match_player WHERE heartbeat_ms")

class MatchSqlTest(unittest.TestCase):
    def setUp(self):
        self.db=sqlite3.connect(":memory:")
        self.db.executescript((ROOT/"match_schema.sql").read_text())
        for i in range(4):
            self.db.execute("INSERT INTO match_player(heartbeat_ms,board,score,lines) VALUES(?,?,?,?)",
                            (1000,bytes(200),0,0))

    def test_snapshot_width_matches_new_well(self):
        for size in (144,160,199,201):
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("INSERT INTO match_player(heartbeat_ms,board,score,lines) VALUES(?,?,?,?)",
                                (1000,bytes(size),0,0))
        self.assertEqual(self.db.execute("SELECT DISTINCT length(board) FROM match_player").fetchall(),[(200,)])

    def test_pair_and_garbage_isolated(self):
        self.db.execute(PAIR,(1,2,3000))
        self.db.execute(PAIR,(3,4,3000))
        self.assertEqual(self.db.execute("SELECT partner FROM match_player ORDER BY id").fetchall(),
                         [(2,),(1,),(4,),(3,)])
        self.db.execute(SEND,(2,1,5,2,1))
        self.assertEqual(self.db.execute("SELECT incoming,incoming_patterns,incoming_cascades FROM match_player ORDER BY id").fetchall(),
                         [(0,0,0),(2,1,5),(0,0,0),(0,0,0)])
        # A nonreciprocal or wrong opponent cannot receive the attack.
        self.db.execute(SEND,(10,2,6,4,1))
        self.assertEqual(self.db.execute("SELECT incoming,incoming_patterns,incoming_cascades FROM match_player WHERE id=4").fetchone(),(0,0,0))
        self.db.execute(RESET,(2,))
        self.assertEqual(self.db.execute("SELECT incoming,incoming_patterns,incoming_cascades FROM match_player WHERE id=2").fetchone(),(0,0,0))

    def test_garbage_bounded(self):
        self.db.execute(PAIR,(1,2,3000))
        self.db.execute(SEND,(32,4,20,2,1))
        self.db.execute(SEND,(32,4,20,2,1))
        self.assertEqual(self.db.execute("SELECT incoming,incoming_patterns,incoming_cascades FROM match_player WHERE id=2").fetchone(),(32,4,20))

    def test_stale_cleanup_releases_partner(self):
        self.db.execute(PAIR,(1,2,3000))
        self.db.execute(SEND,(3,1,8,1,2))
        self.db.execute("UPDATE match_player SET heartbeat_ms=20000 WHERE id IN (1,3,4)")
        self.db.execute(REMOVE_STALE,(5000,))
        self.db.execute(UNPAIR)
        self.assertEqual(self.db.execute("SELECT partner,pause_until_ms,incoming,incoming_patterns,incoming_cascades FROM match_player WHERE id=1").fetchone(),
                         (None,0,0,0,0))
        self.assertFalse(self.db.execute("SELECT 1 FROM match_player WHERE id=2").fetchall())

if __name__=="__main__":
    unittest.main()
