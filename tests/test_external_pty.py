"""Upstream terminal startup and Ctrl-C smoke test; not a full movement test."""
import argparse,fcntl,os,pathlib,pty,select,struct,subprocess,termios,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser()
parser.add_argument("game",choices=["brogue-ce","angband"])
parser.add_argument("--ssh",action="store_true")
a=parser.parse_args()
cmd=["ssh","-tt","-p","2222","-o","StrictHostKeyChecking=no","-o","UserKnownHostsFile=/dev/null","-o","PreferredAuthentications=none","-o","BatchMode=yes","visitor@127.0.0.1"] if a.ssh else [str(ROOT/"target/release/fail2play"),"--game",a.game]
m,s=pty.openpty()
fcntl.ioctl(s,termios.TIOCSWINSZ,struct.pack("HHHH",40,120,0,0))
before=termios.tcgetattr(s)
p=subprocess.Popen(cmd,stdin=s,stdout=s,stderr=s,cwd=ROOT)
out=bytearray()
def read_until(predicate,seconds):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if predicate():return
        if select.select([m],[],[],0.2)[0]:out.extend(os.read(m,8192))
        if p.poll() is not None and not predicate():break
    assert predicate(),bytes(out[-4000:])
try:
    # The engine must draw in the alternate screen and emit terminal content.
    # Brogue may not use ?1049h on every terminal build, so accept cursor moves
    # plus substantive output, but require a live child and no access denial.
    read_until(lambda:len(out)>300 and b"\x1b[" in out and b"ACCESS DENIED" not in out,20)
    assert p.poll() is None
    assert not termios.tcgetattr(s)[3]&termios.ICANON
    os.write(m,b"\x03")
    read_until(lambda:b"ACCESS DENIED" in out,10)
    assert p.wait(timeout=10)==0
    assert termios.tcgetattr(s)==before
    print("PASS: native startup and Ctrl-C/PTY restoration:",a.game)
finally:
    if p.poll() is None:p.kill();p.wait()
    os.close(m);os.close(s)
