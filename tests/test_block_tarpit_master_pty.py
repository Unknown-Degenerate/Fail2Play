"""Real-time local master pilot exercises the production detector via a PTY."""
import os
from pathlib import Path
import pty
import select
import subprocess
import tempfile
import termios
import time

ROOT = Path(__file__).resolve().parents[1]
def main():
    master, slave = pty.openpty()
    initial = termios.tcgetattr(slave)
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, FAIL2PLAY_MASTER_TEST="1",
                   TARPIT_MATCH_DB=str(Path(tmp)/"match.db"),
                   TARPIT_SCORE_DB=str(Path(tmp)/"score.db"))
        for key in ("SSH_CONNECTION", "SSH_TTY", "FAIL2PLAY_BOT_DUEL"):
            env.pop(key, None)
        proc = subprocess.Popen([str(ROOT/"target/release/fail2play"),"--game","block-tarpit"],
                                stdin=slave,stdout=slave,stderr=slave,env=env)
        try:
            deadline = time.monotonic()+45
            seen = bytearray()
            while b"bot play detected" not in seen:
                if time.monotonic() >= deadline:
                    raise AssertionError("Master pilot did not trigger the live detector")
                ready, _, _ = select.select([master],[],[],0.5)
                if ready:
                    seen.extend(os.read(master,8192))
                    if len(seen)>200_000: del seen[:-100_000]
                if proc.poll() is not None:
                    raise AssertionError("Master test exited before the detector warning")
            assert not termios.tcgetattr(slave)[3]&termios.ICANON
            os.write(master,b"\x03")
            deadline=time.monotonic()+6
            while proc.poll() is None and time.monotonic()<deadline:
                ready,_,_=select.select([master],[],[],0.2)
                if ready: os.read(master,8192)
            assert proc.wait(timeout=2)==0
            assert termios.tcgetattr(slave)==initial
            assert not list(Path(tmp).iterdir()),"Master test wrote production state"
            print("PASS: master pilot triggered live defensive warning, clean Ctrl-C, no persistent state")
        finally:
            if proc.poll() is None: proc.kill();proc.wait()
            os.close(master);os.close(slave)

if __name__=="__main__": main()
