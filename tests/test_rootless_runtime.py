"""Run benign native adapter confinement probes under the requested OCI runtime.

Run from the dedicated rootless account after building the image, with the
SSH service stopped. No network, no production data, no insecure fallback.
"""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import select
import subprocess
import tempfile
import time
import uuid

from test_external_sandbox import probe_source
from test_nethack_sandbox import PROBE as NH_PROBE

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("rootless", ROOT/"scripts/rootless-deploy.py")
deploy = importlib.util.module_from_spec(spec)
spec.loader.exec_module(deploy)
ENGINES = {"nethack": ("nethack", "fail2play-keypad-v1"),
           "brogue-ce": ("brogue", "1.14.1-f2p1"),
           "angband": ("angband", "4.2.5-f2p1")}


def fixture(path, game):
    path.chmod(0o755)
    name, version = ENGINES[game]
    engine = path/("."+game)
    engine.mkdir(mode=0o755)
    src = path/"probe.c"
    src.write_text(NH_PROBE if game=="nethack" else probe_source(game))
    subprocess.run(["cc","-static","-O2",str(src),"-o",str(engine/name)],check=True)
    (engine/name).chmod(0o755)
    (engine/("keypad-version" if game=="nethack" else "engine-version")).write_text(version+"\n")
    if game=="nethack":
        for f in ("nhdat","license","symbols"):
            (engine/f).touch(mode=0o644)
    if game=="angband":
        for d in ("gamedata","customize","help","screens","fonts","tiles","sounds","icons"):
            (engine/"lib"/d).mkdir(parents=True,mode=0o755)
    # Mapped visitor needs read/traverse on this disposable fixture, not host state.
    for p in path.rglob("*"):
        p.chmod(0o755 if p.is_dir() or p==engine/name else 0o644)


def probe(docker, runtime, game, cpus):
    with tempfile.TemporaryDirectory(prefix="f2p-runtime-probe-") as d:
        path=Path(d)
        fixture(path,game)
        name="f2p-runtime-probe-"+uuid.uuid4().hex[:12]
        args=docker+["run","--rm","-i","--name",name,"--pull=never","--runtime",runtime,
            "--network","none","--read-only",
            "--cap-drop","ALL","--security-opt","no-new-privileges:true",
            "--cpus",cpus,"--memory","128m","--memory-swap","128m","--pids-limit","64",
            "--tmpfs","/tmp:size=8m,mode=1777,nosuid,nodev,noexec",
            "--mount",f"type=bind,src={path},dst=/probe,readonly",
            "--workdir","/probe","--user","visitor","--env","FAIL2PLAY_PROBE_SECRET=not inherited",
            "--entrypoint","/usr/local/bin/fail2play",deploy.IMAGE,"--game",game]
        env={k:v for k,v in os.environ.items() if k not in {"DOCKER_HOST","DOCKER_CONTEXT"}}
        proc=subprocess.Popen(args,stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT,env=env)
        out=bytearray()
        def wait_for(marker,seconds):
            end=time.monotonic()+seconds
            while marker not in out and time.monotonic()<end:
                if select.select([proc.stdout],[],[],0.2)[0]:
                    data=os.read(proc.stdout.fileno(),8192)
                    if not data: break
                    out.extend(data)
            if marker not in out:
                raise RuntimeError(f"{game}: expected {marker!r}; {bytes(out[-4000:])!r}")
        try:
            if game=="nethack":
                wait_for(b"Press Space to begin",30)
                proc.stdin.write(b" ");proc.stdin.flush()
            else:
                wait_for(b"PROBE READY",30)
                proc.stdin.write(b"h");proc.stdin.flush()
            wait_for(b"SANDBOX PROBE PASSED",15)
            if proc.wait(timeout=15)!=0:
                raise RuntimeError(f"{game}: process failed")
            out.extend(proc.stdout.read())
            if b"ACCESS DENIED" not in out:
                raise RuntimeError(f"{game}: did not exit normally")
            print(f"PASS: {runtime} / {game}: native adapter isolation probe")
        finally:
            if proc.poll() is None:
                # Remove only our uniquely named disposable container.
                deploy.run(docker,"rm","-f",name,check=False,capture=True)
                proc.kill()
                proc.wait()
            proc.stdin.close()
            proc.stdout.close()


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--runtime",choices=["runc","runsc"],required=True)
    a=p.parse_args()
    uid,docker=deploy.ensure_account()
    info=json.loads(deploy.run(docker,"info","--format","{{json .}}",capture=True).stdout)
    deploy.validate_engine(info,a.runtime)
    if deploy.run(docker,"ps","-q",capture=True).stdout.strip():
        raise RuntimeError("Stop all dedicated containers before starting isolated probes")
    for game in ENGINES:
        probe(docker,a.runtime,game,deploy.quota(os.sysconf("SC_NPROCESSORS_ONLN")))


if __name__=="__main__":
    main()
