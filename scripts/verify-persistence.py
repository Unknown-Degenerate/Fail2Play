#!/usr/bin/env python3
"""Operator-only, read-only SQLite backups; optional idle-service restart check."""
import argparse
import datetime
import hashlib
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
DATABASES = {
    "highscores.sqlite3": {"high_score", "game_high_score"},
    "counter.sqlite3": {"counter_room", "counter_crates"},
    "depths.sqlite3": {"depths_world", "depths_players"},
}
# The SQLite online backup API includes committed WAL data without modifying
# the source. A private staging file lives on /data (not the small /tmp).
# Never transfer raw database pages across SSH gameplay or print score rows.
BACKUP_COMMAND = """set -eu
src="/data/$1"
[ -f "$src" ] || exit 44
tmp="$(mktemp /data/.f2p-backup-XXXXXX)"
trap 'rm -f "$tmp"' EXIT
trap 'exit 1' HUP INT TERM
sqlite3 -batch -readonly "$src" '.timeout 10000' ".backup $tmp"
cat "$tmp"
"""


def compose(*args, **kwargs):
    return subprocess.run(["docker", "compose", *args], cwd=ROOT, **kwargs)


def snapshot(name, destination):
    if name not in DATABASES:
        raise ValueError("Unknown database")
    with destination.open("xb") as stream:
        result = compose("exec", "-T", "fail2play", "sh", "-c",
                         BACKUP_COMMAND, "sh", name, stdout=stream)
    if result.returncode == 44:
        destination.unlink()
        return None
    if result.returncode:
        raise RuntimeError(f"Backup failed for {name}; partial file retained")
    return inspect(destination, DATABASES[name])


def inspect(path, required):
    # A private local backup can be opened read-only and checked independently.
    db = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise RuntimeError(f"Integrity check failed: {path.name}")
        if db.execute("PRAGMA foreign_key_check").fetchone() is not None:
            raise RuntimeError(f"Foreign key check failed: {path.name}")
        tables = {row[0] for row in db.execute(
            "SELECT name FROM sqlite_master WHERE type='table'")}
        if not required <= tables:
            raise RuntimeError(f"Missing expected tables: {path.name}")
        # Compare logical contents rather than file bytes, which may change
        # with SQLite journaling and page bookkeeping. Keep digest private.
        digest = hashlib.sha256()
        for line in db.iterdump():
            digest.update(line.encode("utf-8"))
            digest.update(b"\n")
        counts = {}
        for table in sorted(tables - {"sqlite_sequence"}):
            ident = '"' + table.replace('"', '""') + '"'
            counts[table] = db.execute("SELECT count(*) FROM " + ident).fetchone()[0]
        return digest.digest(), counts, db.execute("PRAGMA user_version").fetchone()[0]
    finally:
        db.close()


def collect(directory):
    results = {}
    for name in DATABASES:
        result = snapshot(name, directory / name)
        if result is None:
            print(f"SKIP: {name} does not exist; no prior state verified", flush=True)
            if name == "highscores.sqlite3":
                raise RuntimeError("Expected high-score database is missing")
            continue
        results[name] = result
        _, counts, version = result
        print(f"PASS: {name} integrity; schema version {version}; "
              f"table counts {counts}", flush=True)
    return results


def wait_for_sshd():
    for _ in range(30):
        status = compose("exec", "-T", "fail2play", "cat", "/proc/1/comm",
                         capture_output=True, text=True)
        if status.returncode == 0 and status.stdout.strip() == "sshd":
            return
        time.sleep(1)
    raise RuntimeError("Service did not reach sshd startup")


def verify(parent, restart):
    os.umask(0o077)
    parent = parent.expanduser().resolve()
    parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    backup_dir = Path(tempfile.mkdtemp(prefix=f"fail2play-{stamp}-", dir=parent))
    print(f"Private backup: {backup_dir}", flush=True)
    before = collect(backup_dir)
    if restart:
        print("Restarting idle Fail2Play service (active games would disconnect)...", flush=True)
        compose("restart", "fail2play", check=True)
        wait_for_sshd()
        with tempfile.TemporaryDirectory(prefix="after-", dir=backup_dir) as after_dir:
            after = collect(Path(after_dir))
            if before != after:
                raise RuntimeError("Database contents changed across restart; "
                                   "original backups retained. Check for concurrent play.")
        print("PASS: all existing persistent databases unchanged after restart", flush=True)
    else:
        print("Backup verified; restart persistence not tested (use --restart on idle service).")
    if len(before) != len(DATABASES):
        print("NOTE: missing databases were not validated; play their games first if needed.")
    print("Keep backups private: scores can contain source IP addresses.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, default=Path.home() / "Fail2Play-backups")
    parser.add_argument("--restart", action="store_true",
                        help="restart the idle service and compare committed SQLite state")
    args = parser.parse_args()
    try:
        verify(args.directory, args.restart)
    except (OSError, sqlite3.Error, RuntimeError, subprocess.SubprocessError) as err:
        parser.exit(1, f"FAIL: {err}\n")


if __name__ == "__main__":
    main()
