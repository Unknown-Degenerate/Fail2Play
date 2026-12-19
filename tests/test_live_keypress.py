"""Real PTY test of the compiled games, or of one game through the SSH service.

Every move and quit is transmitted as a single byte, with NO newline.
"""
import argparse
import os
import pathlib
import pty
import re
import select
import subprocess
import termios
import tempfile
import time

ROOT=pathlib.Path(__file__).resolve().parents[1]
CASES={
    "block-tarpit":(b"ACCESS VERIFICATION",b"x",b"SCORE: 5"),
    "rogue-access":(b"ROGUE ACCESS",b".",b"TURNS 1"),
    "the-counter":(b"THE COUNTER | SHARED ROOM",b"d",b"MOVES 1"),
    "the-depths":(b"THE DEPTHS | SHARED DUNGEON",b".",b"TURNS 1"),
    "packet-paddle":(b"SOLO | YOU LEFT",b"w",b"PADDLE ROW 6"),
    "port-invaders":(b"PORT INVADERS",b"a",b"MOVES 1"),
    "packet-crossing":(b"PACKET CROSSING",b"a",b"MOVES 1"),
    "brute-force-bricks":(b"BRUTE FORCE BRICKS",b"a",b"PADDLE COL 2"),
}

def run_case(game,command,env=None):
    master,slave=pty.openpty()
    before=termios.tcgetattr(slave)
    proc=subprocess.Popen(command,stdin=slave,stdout=slave,stderr=slave,env=env)
    output=bytearray()
    def wait_for(marker,timeout=9):
        deadline=time.monotonic()+timeout
        while marker not in output:
            remaining=deadline-time.monotonic()
            if remaining<=0:
                raise AssertionError(f"{game}: missing {marker!r}: {bytes(output[-3000:])!r}")
            ready,_,_=select.select([master],[],[],remaining)
            if not ready:
                raise AssertionError(f"{game}: no frame before deadline: {bytes(output[-3000:])!r}")
            chunk=os.read(master,8192)
            if not chunk:raise AssertionError(f"{game}: early EOF")
            output.extend(chunk)
            if len(output)>200_000:del output[:-100_000]
    try:
        initial,key,changed=CASES[game]
        wait_for(initial)
        attrs=termios.tcgetattr(slave)
        assert not attrs[3]&termios.ICANON, f"{game}: canonical input still enabled"
        # No newline. A successful frame proves the action was consumed.
        os.write(master,key)
        wait_for(changed,timeout=4)
        if game=="brute-force-bricks":
            os.write(master,b" ")
            wait_for(b"BALL ACTIVE",timeout=4)
        if game=="port-invaders":
            os.write(master,b" ")
            wait_for(b"SHOTS 1",timeout=4)
            os.write(master,b"e")
            wait_for(b"PULSES 0",timeout=4)
        if game=="packet-crossing":
            for key, marker in [(b"\x1b[C",b"MOVES 2"),(b"4",b"MOVES 3"),(b"l",b"MOVES 4")]:
                os.write(master,key)
                wait_for(marker,timeout=4)
        if game=="the-depths":
            os.write(master,b"i")
            wait_for(b"RATIONS 3/8 | 1/E EAT | 2/F FEED PET",timeout=4)
            os.write(master,b"1")
            wait_for(b"RATIONS 2/8",timeout=4)
            wait_for(b"Ate a ration.",timeout=4)
            # Closing the inventory neither moves nor consumes a turn.
            os.write(master,b"i")
            wait_for(b"TURNS 2",timeout=4)
        os.write(master,b"\x03") # Ctrl-C, also without Enter.
        wait_for(b"SESSION CLOSED",timeout=6) if game=="rogue-access" else wait_for(b"ACCESS DENIED",timeout=6)
        assert proc.wait(timeout=6)==0, f"{game}: nonzero exit"
        assert termios.tcgetattr(slave)==before, f"{game}: PTY was not restored"
        if game == "block-tarpit":
            assert re.search(rb"(?:^|\n|\x1b\[H)ACCESS VERIFICATION\r*\n", output), output
            for forbidden in (b"fail2play", b"block tarpit", b"block-tarpit", b"duel verification"):
                assert forbidden not in output.lower(), (forbidden, output)
        print(f"PASS: {game}: single-byte action, clean Ctrl-C, restored PTY")
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:proc.wait(timeout=3)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
        os.close(master);os.close(slave)

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--binary",default=str(ROOT/"target/release/fail2play"))
    parser.add_argument("--ssh",choices=list(CASES))
    args=parser.parse_args()
    if args.ssh:
        # CI/local isolated endpoint only. Production clients must verify host keys.
        cmd=["ssh","-tt","-p","2222","-o","StrictHostKeyChecking=no",
             "-o","UserKnownHostsFile=/dev/null","-o","PreferredAuthentications=none",
             "-o","BatchMode=yes","visitor@127.0.0.1"]
        run_case(args.ssh,cmd)
    else:
        with tempfile.TemporaryDirectory() as directory:
            for game in CASES:
                env=dict(os.environ,TARPIT_COUNTER_DB=str(pathlib.Path(directory)/"counter.sqlite3"),
                         TARPIT_DEPTHS_DB=str(pathlib.Path(directory)/"depths.sqlite3"))
                run_case(game,[args.binary,"--game",game],env)
