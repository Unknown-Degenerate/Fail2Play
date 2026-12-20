"""Test the compiled full carousel without changing the system clock."""
import os,pathlib,subprocess,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
BIN=ROOT/"target/release/fail2play"
ROSTER="block-tarpit rogue-access the-counter the-depths nethack packet-paddle brogue-ce packet-crossing port-invaders brute-force-bricks angband".split()
def main():
    roster=[line.split("#",1)[0].strip() for line in (ROOT/"rotation.conf").read_text().splitlines()]
    assert [x for x in roster if x]==ROSTER
    env=dict(os.environ,TZ="Pacific/Honolulu");env.pop("SSH_CONNECTION",None)
    for day in range(22):
        for second in (0,43200,86399):
            selected=subprocess.check_output([BIN,"--today-at",str(day*86400+second)],env=env,text=True).strip()
            assert selected==ROSTER[day%11],(day,second,selected)
    before=int(time.time())//86400
    selected=subprocess.check_output([BIN,"--today"],env=env,text=True).strip()
    after=int(time.time())//86400
    assert selected in {ROSTER[before%11],ROSTER[after%11]}
    assert subprocess.run([BIN,"--today-at","bad"],capture_output=True,env=env).returncode!=0
    print("PASS: all 11 slots, two cycles, UTC boundaries, local time zone independence")
if __name__=="__main__":main()
