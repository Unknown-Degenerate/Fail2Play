"""Live integration test: requires the compose container listening on localhost."""
import os
import re
import selectors
import subprocess
import time

OPTIONS=[
    "ssh","-T","-p","2222","-o","StrictHostKeyChecking=no",
    "-o","UserKnownHostsFile=/dev/null","-o","PreferredAuthentications=none",
    "-o","BatchMode=yes","visitor@127.0.0.1"
]
players=[]
selector=selectors.DefaultSelector()
data={}
# Both modes share the title. A solo frame has the board border immediately
# after the release/elapsed line, unlike a duel or challenger-intro frame.
SOLO_FRAME=re.compile(rb"(?m)^ACCESS VERIFICATION\r?\n2000 rows for release \| ELAPSED +\d+s\r?\n\+")

def connect():
    p=subprocess.Popen(OPTIONS,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
    players.append(p)
    data[p]=bytearray()
    selector.register(p.stdout,selectors.EVENT_READ,p)
    return p

def wait_for(markers, targets, timeout=30):
    deadline=time.monotonic()+timeout
    def found(mark, transcript):
        return bool(mark.search(transcript)) if isinstance(mark, re.Pattern) else mark in transcript
    while not all(all(found(mark, data[p]) for mark in markers) for p in targets):
        remaining=deadline-time.monotonic()
        if remaining<=0:
            raise AssertionError({p.pid:bytes(data[p][-2400:]) for p in targets})
        for key,_ in selector.select(min(remaining,0.5)):
            p=key.data
            chunk=os.read(key.fileobj.fileno(),8192)
            if not chunk:
                selector.unregister(key.fileobj)
                if p in targets:
                    raise AssertionError(f"Session {p.pid} ended before expected frame")
            else:
                data[p].extend(chunk)
                if len(data[p])>200000:
                    del data[p][:-100000]

try:
    a=connect()
    wait_for([SOLO_FRAME],[a])
    b_started=time.monotonic()
    b=connect()
    wait_for([SOLO_FRAME],[b])
    b.stdin.write(b"x");b.stdin.flush()
    wait_for([b"SCORE: 5"],[b],timeout=7)
    assert b"A new challenger has arrived" not in data[b]
    wait_for([b"A new challenger has arrived",b"YOUR PIT",b"CHALLENGER PIT"],[a,b])
    assert time.monotonic()-b_started >= 15, "newcomer paired before 15-second grace"
    wait_for([b"DUEL ACTIVE // SCORE x2",b"ADH-D-DoS"],[a,b])
    for p in (a,b):
        for forbidden in (b"fail2play", b"block tarpit", b"block-tarpit", b"duel verification"):
            assert forbidden not in data[p].lower(), (forbidden, data[p])
    b.stdin.write(b"q\n"); b.stdin.flush()
    b.wait(timeout=8)
    # Clear old frames before checking the remaining player transitions to solo.
    data[a].clear()
    wait_for([SOLO_FRAME],[a])
    a.stdin.write(b"q\n"); a.stdin.flush()
    a.wait(timeout=8)
    print("PASS: two SSH sessions match, pause, render both pits, resume, and unpair")
finally:
    selector.close()
    for p in players:
        if p.poll() is None:
            p.terminate()
            try: p.wait(timeout=3)
            except subprocess.TimeoutExpired:
                p.kill(); p.wait()
