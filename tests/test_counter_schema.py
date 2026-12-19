"""Independent offline replay of original maps, exact SQL and v1 migration."""
import hashlib
import re
import sqlite3
import tempfile
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
SRC=ROOT/"src/games/the_counter"
SCHEMA=(SRC/"schema.sql").read_text()
STORE=(SRC/"store.rs").read_text()
LAYOUTS=[b.splitlines() for b in (SRC/"levels.txt").read_text().strip().split("\n\n")]
SOLUTIONS=(SRC/"levels.solutions").read_text().splitlines()
COUNT=474
INITIAL=[y*13+x for y,row in enumerate(LAYOUTS[0]) for x,c in enumerate(row) if c=="$"]


class CounterSchemaTest(unittest.TestCase):
    def setUp(self):
        self.db=sqlite3.connect(":memory:")
        self.db.executescript(SCHEMA)
        self.db.execute("INSERT INTO counter_room VALUES(1,3,0,0)")
        self.db.executemany("INSERT INTO counter_crates VALUES(?)",[(p,) for p in INITIAL])

    def tearDown(self): self.db.close()

    def test_all_distinct_original_layouts_have_legal_solutions(self):
        self.assertEqual(len(LAYOUTS),COUNT)
        self.assertEqual(len(SOLUTIONS),COUNT)
        def canonical(layout):
            # Independent coordinate transform, no generator import.
            grids=[]
            for swap in (False,True):
                for flip_x in (False,True):
                    for flip_y in (False,True):
                        grid=[list(row.replace("@",".").replace("+","o")) for row in layout]
                        if swap: grid=list(map(list,zip(*grid)))
                        if flip_x: grid=[row[::-1] for row in grid]
                        if flip_y: grid=grid[::-1]
                        grids.append(tuple("".join(row) for row in grid))
            return min(grids)
        self.assertEqual(len({canonical(layout) for layout in LAYOUTS}),COUNT)
        for number,(layout,solution) in enumerate(zip(LAYOUTS,SOLUTIONS),1):
            with self.subTest(level=number):
                w,h=len(layout[0]),len(layout)
                self.assertTrue(3<=w<=24 and 3<=h<=16)
                self.assertTrue(all(len(row)==w for row in layout))
                self.assertTrue(all(c=="#" for c in layout[0]+layout[-1]))
                self.assertTrue(all(row[0]==row[-1]=="#" for row in layout))
                floor={(x,y) for y,row in enumerate(layout) for x,c in enumerate(row) if c!="#"}
                crates={(x,y) for y,row in enumerate(layout) for x,c in enumerate(row) if c in "$*"}
                goals={(x,y) for y,row in enumerate(layout) for x,c in enumerate(row) if c in "o*+"}
                starts=[(x,y) for y,row in enumerate(layout) for x,c in enumerate(row) if c in "@+"]
                self.assertEqual(len(starts),1)
                self.assertEqual(len(crates),len(goals))
                self.assertGreaterEqual(len(floor)-len(crates),8)
                self.assertNotEqual(crates,goals)
                p=starts[0]
                for i,key in enumerate(solution):
                    dx,dy=dict(w=(0,-1),a=(-1,0),s=(0,1),d=(1,0))[key]
                    q=(p[0]+dx,p[1]+dy)
                    self.assertIn(q,floor)
                    if q in crates:
                        r=(q[0]+dx,q[1]+dy)
                        self.assertIn(r,floor)
                        self.assertNotIn(r,crates)
                        crates.remove(q);crates.add(r)
                    p=q
                    if crates==goals:self.assertEqual(i,len(solution)-1)
                self.assertEqual(crates,goals)

    def test_legacy_catalog_keeps_original_layout_ids_and_solutions(self):
        layouts="\n\n".join("\n".join(x) for x in LAYOUTS[:254])+"\n"
        solutions="\n".join(SOLUTIONS[:254])+"\n"
        self.assertEqual(hashlib.sha256(layouts.encode()).hexdigest(),
            "ccd29b8948ffd3fb9025e97487b179041023359285ee200f6043c26c3807f515")
        self.assertEqual(hashlib.sha256(solutions.encode()).hexdigest(),
            "3e9c5085945b4aef0f3f742964ea9ad3ac86776e24214eb0dc9788be256d270a")

    def test_campaign_order_schema_and_v2_migration(self):
        db=sqlite3.connect(":memory:")
        db.executescript((SRC/"schema_v2.sql").read_text())
        db.execute("INSERT INTO counter_room VALUES(1,2,17,25)")
        db.execute("INSERT INTO counter_crates VALUES(130)")
        db.execute("INSERT INTO counter_players(id,position,seen) VALUES(25,14,100)")
        db.execute("INSERT INTO counter_reset_log VALUES(14,25,100)")
        db.commit()
        db.executescript("BEGIN IMMEDIATE;\n"+(SRC/"migration_v2_before.sql").read_text()+SCHEMA+
            (SRC/"migration_v2_after.sql").read_text()+"PRAGMA user_version=3;\nCOMMIT;")
        self.assertEqual(db.execute("SELECT layout_version,revision,level_index FROM counter_room").fetchone(),(3,18,25))
        self.assertEqual(db.execute("SELECT position FROM counter_crates").fetchone(),(130,))
        self.assertEqual(db.execute("SELECT count(*) FROM counter_players").fetchone(),(0,))
        self.assertGreater(db.execute("INSERT INTO counter_players(position,seen) VALUES(14,101)").lastrowid,25)
        self.assertEqual(db.execute("SELECT player_id FROM counter_reset_log").fetchone(),(25,))
        db.execute("INSERT INTO counter_order VALUES(0,0)")
        for step,level in [(0,1),(1,0),(474,1),(1,474)]:
            with self.assertRaises(sqlite3.IntegrityError):
                db.execute("INSERT INTO counter_order VALUES(?,?)",(step,level))
        db.close()

    def test_schema_rejects_duplicate_and_out_of_range_positions(self):
        self.db.execute("INSERT INTO counter_players(position,seen) VALUES(14,100)")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO counter_players(position,seen) VALUES(14,100)")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO counter_crates(position) VALUES(384)")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO counter_room VALUES(2,3,0,0)")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE counter_room SET level_index=474")

    def test_player_ids_are_not_reused_after_removal(self):
        first=self.db.execute("INSERT INTO counter_players(position,seen) VALUES(14,100)").lastrowid
        self.db.execute("DELETE FROM counter_players WHERE id=?",(first,))
        second=self.db.execute("INSERT INTO counter_players(position,seen) VALUES(14,101)").lastrowid
        self.assertGreater(second,first)

    def test_room_and_level_are_persistent(self):
        with tempfile.TemporaryDirectory() as directory:
            path=str(Path(directory)/"counter.sqlite3")
            db=sqlite3.connect(path)
            db.executescript(SCHEMA)
            db.execute("INSERT INTO counter_room VALUES(1,3,6,25)")
            db.execute("INSERT INTO counter_crates VALUES(130)")
            db.commit();db.close()
            db=sqlite3.connect(path)
            db.executescript(SCHEMA)
            self.assertEqual(db.execute("SELECT revision,level_index FROM counter_room").fetchone(),(6,25))
            self.assertEqual(db.execute("SELECT position FROM counter_crates").fetchall(),[(130,)])
            db.close()

    def test_rollback_and_bounded_reset_history(self):
        self.db.commit()
        self.db.execute("BEGIN IMMEDIATE")
        self.db.execute("UPDATE counter_crates SET position=30 WHERE position=?",(INITIAL[0],))
        self.db.rollback()
        self.assertEqual([r[0] for r in self.db.execute("SELECT position FROM counter_crates ORDER BY position")],INITIAL)
        self.db.executemany("INSERT INTO counter_reset_log VALUES(?,1,100)",[(i,) for i in range(25)])
        prune=re.search(r'"(DELETE FROM counter_reset_log WHERE revision NOT IN [^"]+)"',STORE).group(1)
        limit=int(re.search(r'const HISTORY_LIMIT: i64 = (\d+)',STORE).group(1))
        self.db.execute(prune,(limit,))
        self.assertEqual(self.db.execute("SELECT count(*),min(revision) FROM counter_reset_log").fetchone(),(16,9))

    def test_v1_migration_preserves_positions_revision_history_and_id_sequence(self):
        db=sqlite3.connect(":memory:")
        db.executescript((SRC/"schema_v1.sql").read_text())
        db.execute("INSERT INTO counter_room VALUES(1,1,47)")
        crates=list(INITIAL);crates[0]+=1
        db.executemany("INSERT INTO counter_crates VALUES(?)",[(p,) for p in crates])
        db.execute("INSERT INTO counter_players(id,position,seen) VALUES(25,14,100)")
        db.execute("INSERT INTO counter_reset_log VALUES(14,25,100)")
        db.commit()
        db.executescript("BEGIN IMMEDIATE;\n"+(SRC/"migration_before.sql").read_text()+(SRC/"schema_v2.sql").read_text()+
                         (SRC/"migration_after.sql").read_text()+"PRAGMA user_version=2;\nCOMMIT;")
        self.assertEqual(db.execute("SELECT layout_version,revision,level_index FROM counter_room").fetchone(),(2,48,0))
        self.assertEqual(db.execute("SELECT position FROM counter_crates ORDER BY position").fetchall(),[(p,) for p in crates])
        self.assertEqual(db.execute("SELECT count(*) FROM counter_players").fetchone(),(0,))
        self.assertEqual(db.execute("SELECT player_id FROM counter_reset_log").fetchone(),(25,))
        self.assertGreater(db.execute("INSERT INTO counter_players(position,seen) VALUES(14,101)").lastrowid,25)
        db.close()


if __name__=="__main__":
    unittest.main()
