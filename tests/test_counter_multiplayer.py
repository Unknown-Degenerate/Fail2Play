"""Direct compiled or isolated localhost SSH integration test of The Counter.

Starts four concurrent sessions, pushes a crate, checks that peers see the
same board, disconnects everyone, verifies persistence, resets the room,
solves level one and checks that all participants advance and can reconnect
to the new level. A separate local final-level fixture tests campaign completion.
Use a fresh disposable room for --ssh; the test intentionally changes it.
"""
import argparse
import os
from pathlib import Path
import re
import selectors
import sqlite3
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
FRAME = re.compile(
    rb"(?m)^THE COUNTER \| SHARED ROOM \| LEVEL (\d+)/474 \| SIZE (\d+)x(\d+)\r?\n"
    rb"PLAYER P(\d+) \| PLAYERS (\d+)/8 \| REVISION (\d+)\r?\n"
    rb"CRATES ON TARGETS (\d+)/(\d+) \| MOVES (\d+) \| SCORE (\d+)\r?\n"
)
SRC=ROOT/"src/games/the_counter"
SSH = ["ssh","-T","-p","2222","-o","StrictHostKeyChecking=no",
       "-o","UserKnownHostsFile=/dev/null","-o","PreferredAuthentications=none",
       "-o","BatchMode=yes","visitor@127.0.0.1"]


class Sessions:
    def __init__(self, command, env):
        self.command, self.env = command, env
        self.selector = selectors.DefaultSelector()
        self.outputs = {}

    def connect(self):
        p = subprocess.Popen(self.command, env=self.env, stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.outputs[p] = bytearray()
        self.selector.register(p.stdout, selectors.EVENT_READ, p)
        self.wait(p, lambda f: True)
        return p

    def latest(self, p):
        for m in reversed(list(FRAME.finditer(self.outputs[p]))):
            level,w,h=map(int,(m[1],m[2],m[3]))
            rows=self.outputs[p][m.end():].splitlines()
            if len(rows)<h+1 or not rows[h].startswith(b"Players:") or any(len(row)!=w for row in rows[:h]):
                continue
            return {"level":level,"id":int(m[4]),"players":int(m[5]),"revision":int(m[6]),
                    "covered":int(m[7]),"targets":int(m[8]),"moves":int(m[9]),"score":int(m[10]),
                    "board":rows[:h]}
        return None

    def wait(self, p, condition, timeout=12):
        deadline = time.monotonic() + timeout
        while True:
            frame = self.latest(p)
            if frame and condition(frame):
                return frame
            if time.monotonic() >= deadline:
                raise AssertionError(bytes(self.outputs[p][-2000:]))
            for key, _ in self.selector.select(0.1):
                q = key.data
                chunk = os.read(key.fileobj.fileno(), 8192)
                if chunk:
                    self.outputs[q].extend(chunk)
                    if len(self.outputs[q]) > 100_000:
                        del self.outputs[q][:-50_000]
                else:
                    self.selector.unregister(key.fileobj)
                    if q is p and p.poll() is not None:
                        raise AssertionError(f"early exit: {bytes(self.outputs[p][-2000:])!r}")

    @staticmethod
    def send(p, data):
        p.stdin.write(data)
        p.stdin.flush()

    def quit(self, p):
        self.send(p, b"q")  # no newline
        assert p.wait(timeout=6) == 0

    def close(self):
        self.selector.close()
        for p in self.outputs:
            if p.poll() is None:
                p.terminate()
                try:
                    p.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait()
            p.stdin.close()
            p.stdout.close()


def verify(command, env):
    s = Sessions(command, env)
    try:
        a, b, c, d = [s.connect() for _ in range(4)]
        players = [a, b, c, d]
        initial = [s.wait(p, lambda f: f["players"] == 4) for p in players]
        assert len({f["id"] for f in initial}) == 4
        assert initial[0]["level"] == 1 and initial[0]["board"][2][3] == ord("$"), "test requires the original room"
        # From the first spawn at (1,1): down, right, push right.
        s.send(a, b"sdd")
        pushed = s.wait(a, lambda f: f["moves"] == 3 and f["board"][2][4] == ord("$"))
        for p in (b, c, d):
            s.wait(p, lambda f: f["revision"] >= pushed["revision"] and f["board"][2][4] == ord("$"))
        ids = {f["id"] for f in initial}
        for p in players:
            s.quit(p)
        new = s.connect()
        persisted = s.wait(new, lambda f: f["players"] == 1 and f["board"][2][4] == ord("$"))
        assert persisted["id"] not in ids
        s.send(new, b"r")
        reset = s.wait(new, lambda f: f["revision"] > persisted["revision"] and f["board"][2][3] == ord("$"))
        peer = s.connect()
        joined = s.wait(peer, lambda f: f["players"] == 2)
        s.send(peer, b"r")
        # The reset is globally rate-limited, including a different player.
        limit = time.monotonic() + 5
        while b"Reset is on cooldown." not in s.outputs[peer]:
            if time.monotonic() >= limit:
                raise AssertionError(bytes(s.outputs[peer][-2000:]))
            # Poll the open stream for fresh bytes; wait for a frame with the message.
            for key, _ in s.selector.select(0.1):
                p=key.data
                chunk=os.read(key.fileobj.fileno(),8192)
                if chunk:
                    s.outputs[p].extend(chunk)
                else:
                    s.selector.unregister(key.fileobj)
        assert s.latest(peer)["revision"] == joined["revision"]
        assert reset["revision"] > persisted["revision"]
        # Move the observer out of the solution path along the top corridor.
        s.send(peer,b"d"*9)
        s.wait(peer,lambda f:f["moves"]==9)
        # Solve without Enter; both participants must advance automatically.
        solution=(SRC/"levels.solutions").read_text().splitlines()[0].encode()
        s.send(new,solution)
        winner=s.wait(new,lambda f:f["level"]==2)
        assert winner["score"]==3
        observer=s.wait(peer,lambda f:f["level"]==2)
        assert winner["revision"]==observer["revision"]
        assert new.poll() is None and peer.poll() is None
        s.quit(peer)
        s.quit(new)
        fresh=s.connect()
        s.wait(fresh,lambda f:f["level"]==2 and f["players"]==1)
        s.quit(fresh)
        print("PASS: four players, shared movement, persistence, reset/cooldown and automatic team advancement")
    finally:
        s.close()


def verify_final(command,env,path):
    # Populate only a disposable local database with the last original level.
    layout=(SRC/"levels.txt").read_text().strip().split("\n\n")[-1].splitlines()
    w=len(layout[0])
    crates=[y*w+x for y,row in enumerate(layout) for x,c in enumerate(row) if c in "$*"]
    db=sqlite3.connect(path)
    db.executescript((SRC/"schema.sql").read_text()+"\nPRAGMA user_version=3;")
    db.execute("INSERT INTO counter_room VALUES(1,3,0,473)")
    db.executemany("INSERT INTO counter_crates VALUES(?)",[(p,) for p in crates])
    # The fixture maps the final catalog ID to the final campaign step.
    db.executemany("INSERT INTO counter_order VALUES(?,?)",[(i,i) for i in range(474)])
    db.commit();db.close()
    score_path=str(Path(path).with_name("final-scores.sqlite3"))
    with sqlite3.connect(score_path) as scores:
        scores.executescript((ROOT/"schema.sql").read_text())
    env=dict(env,TARPIT_SCORE_DB=score_path,SSH_CONNECTION="192.0.2.1 12345 192.0.2.2 2222")
    s=Sessions(command,env)
    try:
        a=s.connect()
        assert s.latest(a)["level"]==474
        solution=(SRC/"levels.solutions").read_text().splitlines()[-1].encode()
        s.send(a,solution)
        s.wait(a,lambda f:f["covered"]==f["targets"],timeout=max(12,len(solution)*0.15+8))
        assert a.wait(timeout=6)==0
        s.outputs[a].extend(a.stdout.read())
        assert b"CHALLENGE COMPLETE" in s.outputs[a]
        with sqlite3.connect(score_path) as scores:
            row=scores.execute("SELECT depth,outcome FROM game_high_score WHERE game_id='the-counter'").fetchone()
            assert row==(474,"cleared"), row
        b=s.connect()
        assert s.latest(b)["level"]==1
        s.quit(b)
        print("PASS: final level completes campaign, score stores depth 474, next session starts level one")
    finally:
        s.close()


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--ssh",action="store_true")
    parser.add_argument("--binary",default=str(ROOT/"target/release/fail2play"))
    args=parser.parse_args()
    if args.ssh:
        verify(SSH,os.environ.copy())
    else:
        with tempfile.TemporaryDirectory() as directory:
            env=dict(os.environ,TARPIT_COUNTER_DB=str(Path(directory)/"counter.sqlite3"))
            verify([args.binary,"--game","the-counter"],env)
            final_path=str(Path(directory)/"final.sqlite3")
            verify_final([args.binary,"--game","the-counter"],dict(env,TARPIT_COUNTER_DB=final_path),final_path)
