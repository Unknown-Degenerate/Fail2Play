"""Short actual-engine smoke: not a balancing tournament."""
import csv
import os
import pathlib
import subprocess
import tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as temp:
    path=pathlib.Path(temp)/"smite.csv"
    env=dict(os.environ,FAIL2PLAY_SMITE_SWEEP=str(path),SMITE_SWEEP_TRIALS="1",SMITE_SWEEP_SECONDS="1")
    for name in ("SSH_CONNECTION","SSH_TTY","FAIL2PLAY_BOT_LAB","FAIL2PLAY_BOT_DUEL"):
        env.pop(name,None)
    subprocess.run([str(ROOT/"target/release/fail2play"),"--game","block-tarpit"],env=env,check=True,timeout=120)
    with path.open() as f: rows=list(csv.DictReader(f))
    assert len(rows)==120
    assert len({(x["interval_ms"],x["noise_pct"],x["pressure_pct"],x["opponent"]) for x in rows})==120
    for x in rows:
        assert None not in x and None not in x.values(),x
        assert 0 < int(x["smite_cpu_us"]) <= int(x["total_cpu_us"]),x
        assert 0 < int(x["virtual_ms"]) <= 1000,x
        assert int(x["smite_actions"])>0,x
    subprocess.run(["python3",str(ROOT/"scripts/rank-smite-sweep.py"),str(path)],check=True)
    print("PASS: focused Smite CSV schema, bounded grid and CPU clock")
