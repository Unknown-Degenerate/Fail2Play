"""Compiled multi-session integration, optionally through a disposable local SSH lab."""
import argparse
import os
import re
import sqlite3
import tempfile
import time
from pathlib import Path
from test_counter_multiplayer import Sessions, SSH, ROOT

FRAME=re.compile(
    rb"(?m)^THE DEPTHS \| SHARED DUNGEON\r?\n"
    rb"PLAYER P(\d+) \| PLAYERS (\d+)/8 \| REVISION (\d+) \| TURNS (\d+)\r?\n"
    rb"HP (\d+)/12 \| HUNGER (\d+)/40 \| FOOD (\d+) \| KEY ([YN]) \| BLADE ([YN]) \| SCORE (\d+)\r?\n"
)

class DepthsSessions(Sessions):
    def latest(self,p):
        for m in reversed(list(FRAME.finditer(self.outputs[p]))):
            rows=self.outputs[p][m.end():].splitlines()
            if not rows or not rows[0].startswith(b"I INVENTORY"):continue
            rows=rows[3:]  # two control lines and the action message
            if len(rows)<17 or not rows[15].startswith(b"@ YOU") or not rows[16].startswith(b"Pet:"):
                continue
            if any(len(r)!=29 for r in rows[:15]):continue
            return dict(id=int(m[1]),players=int(m[2]),revision=int(m[3]),turns=int(m[4]),
                        hp=int(m[5]),hunger=int(m[6]),food=int(m[7]),key=m[8],blade=m[9],
                        score=int(m[10]),board=rows[:15],pet=rows[16])

    def wait_inventory(self,p,turns,food,message=None,timeout=10):
        deadline=time.monotonic()+timeout
        while time.monotonic()<deadline:
            for m in reversed(list(FRAME.finditer(self.outputs[p]))):
                rows=self.outputs[p][m.end():].splitlines()
                if len(rows)<9 or rows[0]!=b"INVENTORY":continue
                if int(m[4])==turns and int(m[7])==food and (message is None or message in rows[8]):
                    assert rows[1].startswith(f"RATIONS {food}/8".encode())
                    return rows
            for k,_ in self.selector.select(0.1):
                chunk=os.read(k.fileobj.fileno(),8192)
                if chunk:self.outputs[k.data].extend(chunk)
                else:self.selector.unregister(k.fileobj)
        raise AssertionError(bytes(self.outputs[p][-2000:]))

def verify(command,env):
    s=DepthsSessions(command,env)
    try:
        a,b,c,d=[s.connect() for _ in range(4)]
        players=[a,b,c,d]
        first=[s.wait(p,lambda f:f["players"]==4) for p in players]
        ids={f["id"] for f in first}
        assert len(ids)==4
        # The entry is always a safe 4x3 area, independent of map seed.
        s.send(a,b"sddd")
        moved=s.wait(a,lambda f:f["turns"]==4 and f["board"][2][4]==ord("@"))
        for peer in (b,c,d):
            s.wait(peer,lambda f:f["revision"]>=moved["revision"] and f["board"][2][4]==ord("A"))
        # The inventory lists the actual carried rations, lets us feed/eat
        # with one byte, and does not spend a turn opening or closing it.
        s.send(a,b"i")
        menu=s.wait_inventory(a,4,3)
        assert b"PET IN REACH: YES" in menu
        s.send(a,b"w2")  # movement is ignored while browsing the menu
        s.wait_inventory(a,5,2,b"The pet follows you.")
        s.send(a,b"1")
        s.wait_inventory(a,6,1,b"Ate a ration.")
        s.send(a,b"i")
        fed=s.wait(a,lambda f:f["turns"]==6 and f["pet"]==f"Pet: follows P{first[0]['id']}".encode())
        assert fed["food"]==1 and fed["hunger"]>=38
        s.send(a,b"a")
        followed=s.wait(a,lambda f:f["turns"]==7 and f["board"][2][4]==ord("p"))
        assert followed["board"][2][3]==ord("@")
        s.send(b,b"?")
        # WHO has no Enter requirement and only generated player identifiers.
        deadline=time.monotonic()+8
        while not (b"WHO | THE DEPTHS" in s.outputs[b] and
                   all(f"P{pid} |".encode() in s.outputs[b].split(b"WHO | THE DEPTHS")[-1] for pid in ids)):
            if time.monotonic()>deadline:raise AssertionError(bytes(s.outputs[b][-2000:]))
            for k,_ in s.selector.select(0.1):
                chunk=os.read(k.fileobj.fileno(),8192)
                if chunk:s.outputs[k.data].extend(chunk)
        for pid in ids:
            assert f"P{pid} |".encode() in s.outputs[b].split(b"WHO | THE DEPTHS")[-1],f"missing WHO player {pid}"
        original_walls=tuple(tuple(x for x,c in enumerate(row) if c==ord("#")) for row in followed["board"])
        for p in players:s.quit(p)
        fresh=s.connect()
        frame=s.wait(fresh,lambda f:f["players"]==1)
        assert frame["id"] not in ids and frame["pet"]==b"Pet: unclaimed"
        assert tuple(tuple(x for x,c in enumerate(row) if c==ord("#")) for row in frame["board"])==original_walls
        s.quit(fresh)
        print("PASS: four players, real-time shared movement, inventory eating and pet feeding/following, WHO, persistent floor and new IDs")
    finally:s.close()

def verify_inventory_healing(command,env,path):
    # Disposable fixture: prove the real inventory action restores both
    # health and hunger, and an empty pack does not spend another turn.
    s=DepthsSessions(command,env)
    try:
        a=s.connect();pid=s.latest(a)["id"]
        with sqlite3.connect(path) as db:
            db.execute("UPDATE depths_players SET hp=3,hunger=5,food=1 WHERE id=?",(pid,))
            db.execute("UPDATE depths_world SET revision=revision+1")
        s.wait(a,lambda f:f["hp"]==3 and f["hunger"]==5 and f["food"]==1)
        s.send(a,b"i")
        s.wait_inventory(a,0,1)
        s.send(a,b"1")
        s.wait_inventory(a,1,0,b"Ate a ration.")
        s.send(a,b"2")
        s.wait_inventory(a,1,0,b"No food.")
        s.send(a,b"i")
        healed=s.wait(a,lambda f:f["turns"]==1 and f["food"]==0)
        assert (healed["hp"],healed["hunger"])==(7,29),healed
        s.quit(a)
        print("PASS: inventory ration heals 4 HP and restores 24 hunger, failed feeding spends no turn")
    finally:s.close()

def verify_death_and_score(command,env,path):
    # Local-only fixture intentionally modifies disposable game state.
    score=Path(path).with_name("scores.sqlite3")
    with sqlite3.connect(score) as db:db.executescript((ROOT/"schema.sql").read_text())
    env=dict(env,TARPIT_SCORE_DB=str(score),SSH_CONNECTION="192.0.2.1 12345 192.0.2.2 2222")
    s=DepthsSessions(command,env)
    try:
        a=s.connect();first=s.latest(a);pid=first["id"]
        with sqlite3.connect(path) as db:
            db.execute("UPDATE depths_players SET hp=1,hunger=0,blade=1 WHERE id=?",(pid,))
        s.send(a,b".")
        assert a.wait(timeout=8)==0
        s.outputs[a].extend(a.stdout.read())
        assert b"YOU DIED" in s.outputs[a]
        with sqlite3.connect(path) as db:
            corpse=db.execute("SELECT player_id,position FROM depths_corpses WHERE player_id=?",(pid,)).fetchone()
            assert corpse is not None
            assert db.execute("SELECT count(*) FROM depths_players WHERE id=?",(pid,)).fetchone()==(0,)
            assert db.execute("SELECT qty FROM depths_items WHERE position=? AND kind=2",(corpse[1],)).fetchone()==(1,)
        with sqlite3.connect(score) as db:
            assert db.execute("SELECT outcome,depth FROM game_high_score WHERE game_id='the-depths'").fetchone()==("dead",1)
        b=s.connect();frame=s.latest(b)
        assert frame["id"]>pid
        s.send(b,b"g")
        picked=s.wait(b,lambda f:f["turns"]==1)
        assert picked["blade"]==b"Y"
        s.quit(b)
        print("PASS: starvation permadeath, corpse and equipment persist, new player loots blade, independent score recorded")
    finally:s.close()

def verify_escape(command,env,path):
    score=Path(path).with_name("escape-scores.sqlite3")
    with sqlite3.connect(score) as db:db.executescript((ROOT/"schema.sql").read_text())
    env=dict(env,TARPIT_SCORE_DB=str(score),SSH_CONNECTION="192.0.2.3 12345 192.0.2.2 2222")
    s=DepthsSessions(command,env)
    try:
        a=s.connect();frame=s.latest(a);pid=frame["id"]
        # The map generator preserves the exit at (27,13). These fixtures
        # test terminal completion rather than replacing the full model replay.
        with sqlite3.connect(path) as db:
            db.execute("UPDATE depths_world SET unlocked=1")
            db.execute("UPDATE depths_players SET position=? WHERE id=?",(13*29+27,pid))
        s.send(a,b">")
        assert a.wait(timeout=8)==0
        s.outputs[a].extend(a.stdout.read())
        assert b"EXPEDITION COMPLETE" in s.outputs[a]
        with sqlite3.connect(path) as db:
            assert db.execute("SELECT count(*) FROM depths_players").fetchone()==(0,)
            assert db.execute("SELECT count(*) FROM depths_corpses").fetchone()==(0,)
        with sqlite3.connect(score) as db:
            assert db.execute("SELECT score,depth,outcome FROM game_high_score WHERE game_id='the-depths'").fetchone()==(25,1,"cleared")
        b=s.connect()
        assert s.latest(b)["id"]>pid
        s.quit(b)
        print("PASS: exit closes session normally, stores cleared score, persistent dungeon admits new character")
    finally:s.close()

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--ssh",action="store_true")
    parser.add_argument("--binary",default=str(ROOT/"target/release/fail2play"))
    args=parser.parse_args()
    if args.ssh:verify(SSH,os.environ.copy())
    else:
        with tempfile.TemporaryDirectory() as d:
            command=[args.binary,"--game","the-depths"]
            path=str(Path(d)/"world.sqlite3")
            env=dict(os.environ,TARPIT_DEPTHS_DB=path)
            verify(command,env)
            healing=str(Path(d)/"healing.sqlite3")
            verify_inventory_healing(command,dict(env,TARPIT_DEPTHS_DB=healing),healing)
            death=str(Path(d)/"death.sqlite3")
            verify_death_and_score(command,dict(env,TARPIT_DEPTHS_DB=death),death)
            escape=str(Path(d)/"escape.sqlite3")
            verify_escape(command,dict(env,TARPIT_DEPTHS_DB=escape),escape)
