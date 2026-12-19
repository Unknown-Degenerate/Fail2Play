"""Real compiled game via local PTY or disposable SSH endpoint, no Enter keys."""
import argparse
import fcntl
import os
import pathlib
import pty
import re
import select
import sqlite3
import struct
import subprocess
import tempfile
import termios
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
ROOM=re.compile(rb"DUEL ROOM (\d+) \| YOU (LEFT|RIGHT)")
BALL_FRAME=re.compile(rb"\+[-]{36}\+\r?\n((?:\|[^\r\n]*\|\r?\n){14})\+[-]{36}\+")
SSH=["ssh","-tt","-p","2222","-o","StrictHostKeyChecking=no",
     "-o","UserKnownHostsFile=/dev/null","-o","PreferredAuthentications=none",
     "-o","BatchMode=yes","visitor@127.0.0.1"]

class Session:
    def __init__(self,cmd,env):
        self.started=time.monotonic()
        self.master,self.slave=pty.openpty()
        fcntl.ioctl(self.slave,termios.TIOCSWINSZ,struct.pack("HHHH",24,80,0,0))
        self.before=termios.tcgetattr(self.slave)
        self.proc=subprocess.Popen(cmd,stdin=self.slave,stdout=self.slave,stderr=self.slave,env=env)
        self.out=bytearray()
    def send(self,key):
        mark=len(self.out)
        os.write(self.master,key)
        return mark
    def close(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:self.proc.wait(timeout=3)
            except subprocess.TimeoutExpired:self.proc.kill();self.proc.wait()
        os.close(self.master);os.close(self.slave)
    def assert_closed(self):
        assert self.proc.wait(timeout=6)==0, bytes(self.out[-1800:])
        assert termios.tcgetattr(self.slave)==self.before
    def positions(self,mark=0):
        # Verify actual ball position changes in rendered frames, not merely
        # the countdown or a status value. Unicode center marks are one cell.
        result=set()
        for block in BALL_FRAME.findall(self.out[mark:]):
            for y,line in enumerate(block.decode("utf-8").splitlines()):
                if "o" in line:result.add((line.index("o")-1,y))
        return result

class Harness:
    def __init__(self,cmd,env):
        self.cmd,self.env=cmd,env
        self.sessions=[]
        self.eof=set()
    def drain(self,timeout=.1):
        # Retain exited sessions until their final queued terminal bytes drain.
        active=[s for s in self.sessions if s not in self.eof]
        ready,_,_=select.select([s.master for s in active],[],[],max(0,timeout))
        for s in active:
            if s.master in ready:
                try:
                    chunk=os.read(s.master,8192)
                    if chunk:s.out.extend(chunk)
                    else:self.eof.add(s)
                except OSError:self.eof.add(s)
    def until(self,check,timeout=10):
        end=time.monotonic()+timeout
        while not check():
            remaining=end-time.monotonic()
            if remaining<=0:
                raise AssertionError([bytes(s.out[-2000:]) for s in self.sessions])
            self.drain(min(.1,remaining))
    def wait(self,s,pattern,mark=0,timeout=10):
        self.until(lambda: re.search(pattern,s.out[mark:]) is not None,timeout)
        return re.search(pattern,s.out[mark:])
    def open(self):
        env=None if self.env is None else dict(self.env,SSH_CONNECTION=f"192.0.2.{80+len(self.sessions)} 12345 192.0.2.1 2222")
        s=Session(self.cmd,env);self.sessions.append(s)
        self.wait(s,rb"SOLO \| YOU LEFT")
        assert not termios.tcgetattr(s.slave)[3]&termios.ICANON
        return s
    def quit(self,s,key=b"\x03"):
        self.wait(s,rb"ACCESS DENIED",s.send(key))
        s.assert_closed()
    def close(self):
        for s in self.sessions:s.close()

def exercise(cmd,env,complete=False):
    h=Harness(cmd,env)
    try:
        solo=h.open()
        h.wait(solo,rb"PADDLE ROW 6",solo.send(b"w"))
        # CSI down, SS3 up, and keypad down without Return.
        h.wait(solo,rb"PADDLE ROW 8",solo.send(b"\x1b[B"))
        h.wait(solo,rb"PADDLE ROW 6",solo.send(b"\x1bOA"))
        h.wait(solo,rb"PADDLE ROW 8",solo.send(b"2"))
        h.until(lambda:len(solo.positions())>=3,6)
        h.quit(solo)
        print("PASS: solo AI, real moving packet, W/S, arrows, keypad, clean Ctrl-C and restored PTY")

        a=h.open();b=h.open();c=h.open();d=h.open()
        # All entrants continue practicing until both sides are eligible.
        deadline=d.started+27
        while time.monotonic()<deadline:
            h.drain(.1)
            assert all(ROOM.search(p.out) is None for p in (a,b,c,d)), "early pairing"
        ra=h.wait(a,ROOM,timeout=15);rb=h.wait(b,ROOM,timeout=15)
        rc=h.wait(c,ROOM,timeout=15);rd=h.wait(d,ROOM,timeout=15)
        assert time.monotonic()-d.started>=30
        # Simultaneous clients can be admitted in any transaction order.
        groups={}
        for p,r in [(a,ra),(b,rb),(c,rc),(d,rd)]:
            groups.setdefault(r.group(1),{})[r.group(2)]=p
        assert len(groups)==2 and all(set(pair)=={b"LEFT",b"RIGHT"} for pair in groups.values())
        (first,second)=groups.values()
        a,b=first[b"LEFT"],first[b"RIGHT"]
        c,d=second[b"LEFT"],second[b"RIGHT"]
        am=a.send(b"w");bm=b.send(b"s")
        h.wait(a,rb"LEFT ROW 6 \| RIGHT ROW 10",am)
        h.wait(b,rb"LEFT ROW 6 \| RIGHT ROW 10",bm)
        h.wait(c,rb"LEFT ROW 8 \| RIGHT ROW 8",len(c.out))
        h.wait(d,rb"LEFT ROW 8 \| RIGHT ROW 8",len(d.out))
        h.until(lambda:len(a.positions(am))>=3 and len(b.positions(bm))>=3,8)
        print("PASS: two, three and four players matched into two independent arenas; both views share paddle moves and live ball")

        # Closing one room must neither stop nor re-pair the other.
        a_end=len(a.out);h.quit(b,b"q")
        h.wait(a,rb"OPPONENT LEFT \| DUEL CLOSED",a_end)
        h.wait(a,rb"ACCESS DENIED",a_end);a.assert_closed()
        assert c.proc.poll() is None and d.proc.poll() is None
        cmark=c.send(b"8")
        h.wait(c,rb"LEFT ROW 6 \| RIGHT ROW 8",cmark)
        h.wait(d,rb"LEFT ROW 6 \| RIGHT ROW 8",len(d.out))
        d_end=len(d.out);h.quit(c)
        h.wait(d,rb"OPPONENT LEFT \| DUEL CLOSED",d_end)
        h.wait(d,rb"ACCESS DENIED",d_end);d.assert_closed()
        print("PASS: quit/disconnect closes only its own duel, both PTYs restored")
        if complete:
            idle=h.open()
            h.wait(idle,rb"YOU LOSE",timeout=90)
            h.wait(idle,rb"LEFT 0 : 0 RIGHT",mark=len(idle.out),timeout=5)
            h.quit(idle)
            print("PASS: completed solo round automatically restarts; clean quit and restored PTY")
    finally:
        h.close()

def main():
    p=argparse.ArgumentParser();p.add_argument("--ssh",action="store_true");p.add_argument("--complete",action="store_true");args=p.parse_args()
    if args.ssh:
        exercise(SSH,None,args.complete)
    else:
        with tempfile.TemporaryDirectory() as temp:
            score=pathlib.Path(temp)/"scores.sqlite3"
            matches=pathlib.Path(temp)/"paddle.sqlite3"
            with sqlite3.connect(score) as con:
                con.executescript((ROOT/"schema.sql").read_text())
                con.execute("INSERT INTO high_score VALUES('192.0.2.80',42,1,0)")
            env=dict(os.environ,TARPIT_SCORE_DB=str(score),TARPIT_PADDLE_DB=str(matches))
            exercise([str(ROOT/"target/release/fail2play"),"--game","packet-paddle"],env,args.complete)
            with sqlite3.connect(score) as con:
                assert con.execute("SELECT COUNT(*) FROM game_high_score WHERE game_id='packet-paddle'").fetchone()==(6 if args.complete else 5,)
                assert con.execute("SELECT score FROM high_score").fetchone()==(42,)
                if args.complete:
                    assert con.execute("SELECT outcome FROM game_high_score WHERE game_id='packet-paddle' AND source_ip='192.0.2.85'").fetchone()==("quit",)
            with sqlite3.connect(matches) as con:
                assert con.execute("SELECT COUNT(*) FROM paddle_room").fetchone()==(0,)
            print("PASS: all sessions saved independent Packet Paddle records; legacy scores untouched; rooms removed")

if __name__=="__main__":main()
