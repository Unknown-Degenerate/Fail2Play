"""Real PTY gameplay, or a disposable SSH endpoint with this game selected."""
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
SSH=["ssh","-tt","-p","2222","-o","StrictHostKeyChecking=no",
     "-o","UserKnownHostsFile=/dev/null","-o","PreferredAuthentications=none",
     "-o","BatchMode=yes","visitor@127.0.0.1"]

class Session:
    def __init__(self,cmd,env):
        self.master,self.slave=pty.openpty()
        fcntl.ioctl(self.slave,termios.TIOCSWINSZ,struct.pack("HHHH",24,80,0,0))
        self.before=termios.tcgetattr(self.slave)
        self.proc=subprocess.Popen(cmd,stdin=self.slave,stdout=self.slave,stderr=self.slave,env=env)
        self.out=bytearray()
    def send(self,key):
        mark=len(self.out)
        os.write(self.master,key)
        return mark
    def wait(self,pattern,start=0,timeout=12):
        deadline=time.monotonic()+timeout
        while True:
            match=re.search(pattern,self.out[start:])
            if match:return match
            remaining=deadline-time.monotonic()
            if remaining<=0:
                raise AssertionError((pattern,bytes(self.out[-3000:])))
            ready,_,_=select.select([self.master],[],[],min(remaining,.25))
            if ready:
                data=os.read(self.master,8192)
                if not data:raise AssertionError("early PTY EOF")
                self.out.extend(data)
            elif self.proc.poll() is not None:
                raise AssertionError(("early exit",self.proc.returncode,bytes(self.out[-3000:])))
    def open(self):
        self.wait(rb"BRUTE FORCE BRICKS")
        self.wait(rb"READY: SPACE TO SERVE")
        assert not termios.tcgetattr(self.slave)[3]&termios.ICANON
    def closed(self):
        assert self.proc.wait(timeout=6)==0, bytes(self.out[-1500:])
        assert termios.tcgetattr(self.slave)==self.before
    def close(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:self.proc.wait(timeout=3)
            except subprocess.TimeoutExpired:self.proc.kill();self.proc.wait()
        if self.master is not None:os.close(self.master)
        os.close(self.slave)

def controls(cmd,env):
    s=Session(cmd,env)
    try:
        s.open()
        # Each direction runs for four physics frames; allow the entire tap
        # to settle before testing the opposite direction.
        for key,col in ((b"a",25),(b"\x1b[C",31),(b"4",25),(b"\x1bOv",31),
                        (b"h",25),(b"d",31),(b"\x1bOD",25),(b"6",31)):
            s.wait(f"PADDLE COL {col}".encode()+rb"(?:\r?\n)",s.send(key),4)
        s.wait(rb"GLIDE ON",s.send(b"g"),4)
        s.wait(rb"PADDLE COL 56",s.send(b"d"),4)
        s.send(b"s")
        s.wait(rb"GLIDE OFF",s.send(b"g"),4)
        # Move back to center for a predictable initial collision.
        s.wait(rb"GLIDE ON",s.send(b"g"),4)
        mark=s.send(b"a")
        s.wait(rb"PADDLE COL (?:2[5-9]|3[0-5])",mark,4)
        s.send(b"s")
        s.wait(rb"GLIDE OFF",s.send(b"g"),4)
        launch=s.send(b" ");s.wait(rb"BALL ACTIVE",launch,4)
        s.wait(rb"SCORE [1-9][0-9]*",launch,8)
        s.wait(rb"PAUSED: P TO RESUME",s.send(b"p"),4)
        s.wait(rb"BALL ACTIVE",s.send(b"p"),4)
        s.wait(rb"ACCESS DENIED",s.send(b"\x03"),6);s.closed()
        print("PASS: single-byte movement, keypad, CSI/SS3 arrows, serve, actual brick damage, pause, resume, Ctrl-C and PTY restoration")
    finally:s.close()

def loss(cmd,env):
    s=Session(cmd,env)
    try:
        s.open()
        # An idle paddle is not a winning strategy. Each serve is a single
        # Space byte; the real simulation must lose all three lives.
        for remaining in (2,1):
            start=s.send(b" ")
            s.wait(rb"BALL ACTIVE",start,4)
            s.wait(rb"GLIDE ON",s.send(b"g"),4)
            s.send(b"a")
            s.wait(f"LIVES {remaining} ".encode(),start,20)
            s.wait(rb"READY: SPACE TO SERVE",start,4)
            s.wait(rb"GLIDE OFF",s.send(b"g"),4)
        start=s.send(b" ")
        s.wait(rb"GLIDE ON",s.send(b"g"),4)
        s.send(b"a")
        s.wait(rb"LIVES 0 ",start,20)
        s.wait(rb"NO LIVES LEFT",start,4)
        s.wait(rb"ACCESS DENIED",start,6);s.closed()
        assert re.search(rb"SCORE [1-9][0-9]*",s.out)
        print("PASS: complete live loss after three serves; score earned through collisions; terminal restored")
    finally:s.close()

def disconnected(cmd,env):
    s=Session(cmd,env)
    try:
        s.open();s.wait(rb"BALL ACTIVE",s.send(b" "),4)
        os.close(s.master);s.master=None
        s.proc.wait(timeout=8)
        print("PASS: abrupt local PTY hangup did not leave a running game")
    finally:s.close()

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--ssh",action="store_true")
    parser.add_argument("--complete",action="store_true",help="also play a complete idle-loss session")
    args=parser.parse_args()
    if args.ssh:
        controls(SSH,None)
        if args.complete:loss(SSH,None)
    else:
        with tempfile.TemporaryDirectory() as temp:
            score=pathlib.Path(temp)/"scores.sqlite3"
            with sqlite3.connect(score) as db:
                db.executescript((ROOT/"schema.sql").read_text())
                db.execute("INSERT INTO high_score VALUES('192.0.2.110',42,1,0)")
            cmd=[str(ROOT/"target/release/fail2play"),"--game","brute-force-bricks"]
            def env(n):
                return dict(os.environ,SSH_CONNECTION=f"192.0.2.{n} 12345 192.0.2.1 2222",TARPIT_SCORE_DB=str(score))
            controls(cmd,env(110))
            if args.complete:loss(cmd,env(111))
            disconnected(cmd,env(112))
            with sqlite3.connect(score) as db:
                record=db.execute("SELECT score,depth,outcome FROM game_high_score WHERE game_id='brute-force-bricks' AND source_ip='192.0.2.110'").fetchone()
                assert record[0]>0 and record[1:]==(1,"quit"),record
                if args.complete:
                    record=db.execute("SELECT score,depth,outcome FROM game_high_score WHERE game_id='brute-force-bricks' AND source_ip='192.0.2.111'").fetchone()
                    assert record[0]>0 and record[1:]==(1,"dead"),record
                assert db.execute("SELECT score FROM high_score").fetchone()==(42,)
            print("PASS: actual per-game high scores, stage and outcome saved; legacy scores untouched")

if __name__=="__main__":main()
