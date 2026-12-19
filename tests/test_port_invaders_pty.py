"""Live local PTY movement, firing, pulse, quit and independent score."""
import os
import pty
import re
import select
import subprocess
import termios
import time
from pathlib import Path
import sqlite3
import tempfile
from test_live_keypress import run_case, ROOT
BIN=ROOT/"target/release/fail2play"

def held_space_regression():
    """PTY repeat bytes, including empty frames, then release (silence)."""
    master,slave=pty.openpty()
    original=termios.tcgetattr(slave)
    env=dict(os.environ)
    for key in ("SSH_CONNECTION","SSH_TTY","TARPIT_SCORE_DB"):
        env.pop(key,None)
    proc=subprocess.Popen([str(BIN),"--game","port-invaders"],stdin=slave,
                          stdout=slave,stderr=slave,env=env)
    output=bytearray()
    def drain_for(seconds):
        deadline=time.monotonic()+seconds
        while time.monotonic()<deadline:
            if proc.poll() is not None: raise AssertionError("early game exit")
            ready,_,_=select.select([master],[],[],max(0,deadline-time.monotonic()))
            if ready:
                output.extend(os.read(master,8192))
                if len(output)>200_000:del output[:-100_000]
    def shots():
        values=re.findall(rb"SHOTS (\d+)",output)
        assert values,"missing shot counter"
        return int(values[-1])
    try:
        for _ in range(30):
            drain_for(0.1)
            if b"PORT INVADERS" in output:break
        assert b"PORT INVADERS" in output
        assert not termios.tcgetattr(slave)[3]&termios.ICANON
        assert shots()==0
        began=time.monotonic()
        # First key fires immediately; subsequent bytes emulate keyboard
        # auto-repeat, not manually alternating movement/firing.
        os.write(master,b" ")
        drain_for(0.45)
        assert shots()==1
        for _ in range(12):
            os.write(master,b" ")
            drain_for(0.18)
        assert shots()>=3,"held space failed to sustain shots"
        # Give the hold lease time to expire and verify no subsequent fire.
        drain_for(0.45)
        stopped=shots()
        assert stopped<=1+int((time.monotonic()-began)/0.6),stopped
        drain_for(0.9)
        assert shots()==stopped,"laser kept firing after key repeats stopped"
        os.write(master,b"\x03")
        deadline=time.monotonic()+5
        while proc.poll() is None and time.monotonic()<deadline:
            ready,_,_=select.select([master],[],[],0.1)
            if ready:os.read(master,8192)
        assert proc.wait(timeout=2)==0
        assert termios.tcgetattr(slave)==original
        print("PASS: Port Invaders held-space auto-fire, cooldown, release and clean quit")
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
        os.close(master);os.close(slave)

def main():
    with tempfile.TemporaryDirectory() as tmp:
        db=Path(tmp)/"score.sqlite3"
        with sqlite3.connect(db) as conn:
            conn.executescript((ROOT/"schema.sql").read_text())
        env=dict(os.environ,SSH_CONNECTION="127.0.0.1 12345 127.0.0.1 2222",TARPIT_SCORE_DB=str(db))
        run_case("port-invaders",[str(BIN),"--game","port-invaders"],env)
        with sqlite3.connect(db) as conn:
            rows=conn.execute("SELECT game_id,source_ip,depth,outcome FROM game_high_score").fetchall()
            assert rows==[("port-invaders","127.0.0.1",0,"quit")],rows
            assert conn.execute("SELECT COUNT(*) FROM high_score").fetchone()==(0,)
        print("PASS: Port Invaders independent score persistence")
    held_space_regression()
if __name__=="__main__":main()
