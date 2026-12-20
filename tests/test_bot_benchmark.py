"""End-to-end CLI smoke: actual adapters, counted workload and JSON reports."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/fail2play"

def main():
    env = dict(os.environ)
    env.pop("SSH_CONNECTION", None)
    with tempfile.TemporaryDirectory() as tmp:
        cmd = [str(BIN), "--benchmark", "all", "--bots", "3",
               "--seconds", "5", "--report-dir", tmp]
        subprocess.run(cmd, env=env, check=True, timeout=60)
        reports = [json.loads(p.read_text()) for p in Path(tmp).glob("*.json")]
        assert {r["game"] for r in reports} == {
            "block-tarpit", "the-counter", "packet-paddle", "brute-force-bricks", "packet-crossing","port-invaders"}
        for r in reports:
            assert r["requested_bots"] == r["started_bots"] == r["active_bots"] == 3, r
            assert r["worker_errors"] == r["spawn_failed"] == 0, r
            assert r["cpu_seconds"] > 0 and r["wall_seconds"] >= 4.9, r
            assert r["actions"] > 0 and r["rendered_frames"] > 0, r
            expected = 100*r["cpu_seconds"]/r["wall_seconds"]
            assert abs(r["cpu_percent_one_core"] - expected) < 0.01, r
        blocked = subprocess.run([str(BIN),"--benchmark","all","--bots","1"],
                                 env=dict(env,SSH_CONNECTION="test"),capture_output=True)
        assert blocked.returncode != 0
        rejected = subprocess.run([str(BIN),"--benchmark","nethack","--bots","1"],
                                  env=env,capture_output=True)
        assert rejected.returncode != 0
        print("PASS: six sequential three-bot benchmarks; valid CPU reports; SSH and roguelike rejection")

if __name__ == "__main__":
    main()
