"""Packet Crossing direct-terminal/persistence regression (no production data)."""
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
from test_live_keypress import run_case, ROOT

BIN = ROOT / "target/release/fail2play"

def main():
    with tempfile.TemporaryDirectory() as tmp:
        db = Path(tmp) / "score.sqlite3"
        with sqlite3.connect(db) as conn:
            conn.executescript((ROOT / "schema.sql").read_text())
        env = dict(os.environ, SSH_CONNECTION="127.0.0.1 12345 127.0.0.1 2222",
                   TARPIT_SCORE_DB=str(db))
        run_case("packet-crossing", [str(BIN), "--game", "packet-crossing"], env)
        with sqlite3.connect(db) as conn:
            rows = conn.execute("SELECT game_id,source_ip,score,depth,outcome FROM game_high_score").fetchall()
            assert rows == [("packet-crossing", "127.0.0.1", 0, 0, "quit")], rows
            assert conn.execute("SELECT COUNT(*) FROM high_score").fetchone() == (0,)
        # A plain --game quit with no tty also works and does not affect other
        # game rows. Test the compiled dispatcher independently of SSH.
        proc = subprocess.run([str(BIN), "--game", "packet-crossing"],
                              input=b"q", capture_output=True, env=env, timeout=10)
        assert proc.returncode == 0, proc.stderr
        assert b"PACKET CROSSING" in proc.stdout and b"ACCESS DENIED" in proc.stdout
        print("PASS: Packet Crossing per-game score persistence and non-PTY quit")

if __name__ == "__main__":
    main()
