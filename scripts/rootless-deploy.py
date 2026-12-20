#!/usr/bin/env python3
"""Optional, loopback-only Fail2Play profile. No sudo or rootful fallback."""
import argparse
import errno
import grp
import json
import os
from pathlib import Path
import pwd
import re
import socket
import stat
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
MARKER = Path("/run/fail2play-rootless.guard")
IMAGE = "fail2play-rootless:local"
CAPS = {"CHOWN", "DAC_OVERRIDE", "FOWNER", "KILL", "SETGID", "SETUID", "SYS_CHROOT", "AUDIT_WRITE"}


def ensure_account():
    uid = os.getuid()
    if uid == 0 or pwd.getpwuid(uid).pw_name != "fail2play":
        raise RuntimeError("Use a dedicated non-root account named fail2play")
    groups = {grp.getgrgid(g).gr_name for g in set(os.getgroups()) | {os.getgid()}}
    if groups & {"sudo", "wheel", "docker", "lxd", "incus", "libvirt"}:
        raise RuntimeError("The dedicated decoy account must not be an administrator")
    path = Path(f"/run/user/{uid}/docker.sock")
    info = path.lstat()
    if not stat.S_ISSOCK(info.st_mode) or info.st_uid != uid:
        raise RuntimeError("Expected a local, account-owned rootless Docker socket")
    return uid, ["docker", "--host", f"unix://{path}"]


def run(docker, *args, capture=False, check=True, env=None):
    clean = dict(os.environ)
    for k in list(clean):
        if k.startswith("COMPOSE_") or k in {"DOCKER_HOST", "DOCKER_CONTEXT"}:
            clean.pop(k)
    if env:
        clean.update(env)
    return subprocess.run(docker + list(args), cwd=ROOT, env=clean, text=True,
                          capture_output=capture, check=check)


def validate_engine(info, runtime):
    if not any("name=rootless" in opt.split(",") for opt in info.get("SecurityOptions", [])):
        raise RuntimeError("Docker daemon is not rootless")
    if not any("name=seccomp" in opt.split(",") and "profile=unconfined" not in opt.split(",")
               for opt in info.get("SecurityOptions", [])):
        raise RuntimeError("Docker default seccomp profile must be enabled")
    if info.get("CgroupVersion") != "2" or info.get("CgroupDriver") != "systemd":
        raise RuntimeError("Rootless CPU/memory/PID limits require cgroup v2 and systemd")
    if runtime not in info.get("Runtimes", {}):
        raise RuntimeError(f"Requested OCI runtime {runtime} is not installed")


def quota(cores):
    if cores <= 0:
        raise ValueError("Invalid online logical CPU count")
    return f"{cores / 10:.2f}"


def verify_guard(uid):
    marker = MARKER.lstat()
    if (not stat.S_ISREG(marker.st_mode) or marker.st_uid != 0 or
            marker.st_mode & 0o022 or MARKER.read_text().strip() != str(uid)):
        raise RuntimeError("Host administrator must install the rootless netguard first")
    # The supported network helper uses the host account's sockets. Refuse
    # pasta, host network and privileged/rootful port drivers in this profile.
    found = False
    for path in Path("/proc").glob("[0-9]*/cmdline"):
        try:
            if path.stat().st_uid != uid:
                continue
            argv = path.read_bytes().split(b"\0")
            if (argv and Path(os.fsdecode(argv[0])).name == "rootlesskit" and
                    (b"--net=slirp4netns" in argv or
                     any(a == b"--net" and b == b"slirp4netns" for a, b in zip(argv, argv[1:]))) and
                    (b"--disable-host-loopback" in argv or b"--disable-host-loopback=true" in argv)):
                found = True
        except (OSError, ValueError):
            continue
    if not found:
        raise RuntimeError("Required rootlesskit slirp4netns/disable-host-loopback not observed")
    # A listener controlled by this test should normally accept a local TCP
    # connection. Under the guard the NEW outgoing connection must be denied.
    for family, address in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
        try:
            server = socket.socket(family, socket.SOCK_STREAM)
        except OSError as exc:
            if family == socket.AF_INET6 and exc.errno == errno.EAFNOSUPPORT:
                print("IPv6 unavailable on host; IPv6 ingress not validated")
                continue
            raise
        with server:
            try:
                server.bind((address, 0))
            except OSError as exc:
                if family == socket.AF_INET6 and exc.errno == errno.EADDRNOTAVAIL:
                    print("IPv6 loopback unavailable; IPv6 ingress not validated")
                    continue
                raise
            server.listen(1)
            with socket.socket(family, socket.SOCK_STREAM) as client:
                client.settimeout(1)
                try:
                    client.connect(server.getsockname())
                except (PermissionError, TimeoutError):
                    continue
                except OSError as exc:
                    if exc.errno in {errno.EHOSTUNREACH, errno.ENETUNREACH, errno.EACCES, errno.EPERM}:
                        continue
                    raise
            raise RuntimeError(f"Host netguard failed: outgoing {address} TCP connection succeeded")


def compose_args(runtime):
    # Separate project-scoped data/key volumes; never reuse the v1.0 database
    # or switch OCI runtimes over the same test state.
    project = "fail2play-rootless" if runtime == "runc" else "fail2play-gvisor"
    return ["compose", "-p", project, "--env-file", "/dev/null",
            "-f", str(ROOT / "compose.rootless.yaml")]


def validate_container(inspect, cpus, runtime, *, validation_project=None):
    host = inspect["HostConfig"]
    project = "fail2play-rootless" if runtime == "runc" else "fail2play-gvisor"
    # Used only by the separate operator validation harness. Never select
    # this project through the deployment CLI or reuse production volumes.
    if validation_project is not None:
        if runtime != "runc" or not re.fullmatch(r"fail2play-validation-[0-9a-f]{12}", validation_project):
            raise RuntimeError("Invalid disposable validation project")
        project = validation_project
    opts = host.get("SecurityOpt") or []
    caps = {c.removeprefix("CAP_") for c in host.get("CapAdd") or []}
    if (host["Privileged"] or host["NetworkMode"] != project + "_default" or
            host.get("PidMode") == "host" or host.get("IpcMode") == "host" or
            host.get("Devices") or host.get("DeviceRequests") or host.get("DeviceCgroupRules") or
            not host["ReadonlyRootfs"] or host["Runtime"] != runtime or
            "ALL" not in (host.get("CapDrop") or []) or caps != CAPS or
            not any(s.startswith("no-new-privileges") for s in opts) or
            any("unconfined" in s for s in opts) or
            host["NanoCpus"] != round(float(cpus) * 1e9) or host["Memory"] != 128 * 1024**2 or
            host["MemorySwap"] != 128 * 1024**2 or host["PidsLimit"] != 64 or
            host["RestartPolicy"]["Name"] not in ("no", "")):
        raise RuntimeError("Container hardening or resource configuration mismatch")
    volumes = {(m.get("Destination"), m.get("Name")) for m in inspect.get("Mounts", [])
               if m["Type"] == "volume"}
    if (any(m["Type"] not in {"volume", "tmpfs"} for m in inspect.get("Mounts", [])) or
            volumes != {("/data", project + "_scores"),
                        ("/var/lib/fail2play/hostkeys", project + "_host-keys")}):
        raise RuntimeError("Unexpected host mount or non-private volume")
    if host.get("PortBindings") != {"2222/tcp": [{"HostIp": "127.0.0.1", "HostPort": "2222"}]}:
        raise RuntimeError("Unexpected public listener")


def check_exclusive(docker, compose, env):
    active = set(run(docker, "ps", "-q", "--no-trunc", capture=True).stdout.split())
    own = set(run(docker, *compose, "ps", "-q", capture=True, env=env).stdout.split())
    # Compose output may be abbreviated. Require every running ID to belong to
    # this one project and refuse any unrelated workload.
    if len(active) > 1 or any(not any(cid.startswith(short) for short in own) for cid in active):
        raise RuntimeError("Stop other dedicated containers before starting/checking this profile")


def validate_cgroup(cpu, memory, pids, target, swap="0"):
    maximum, period = cpu.strip().split()
    if maximum == "max" or int(maximum) <= 0 or int(period) <= 0:
        raise RuntimeError("CPU quota missing")
    if int(maximum) / int(period) > float(target) + 1e-6:
        raise RuntimeError("CPU quota exceeds the host budget")
    if memory.strip() == "max" or int(memory) != 128 * 1024**2:
        raise RuntimeError("Memory limit missing or wrong")
    if swap.strip() != "0":
        raise RuntimeError("Swap limit missing or wrong")
    if pids.strip() != "64":
        raise RuntimeError("PID limit missing or wrong")


def verify(docker, compose, env, runtime, cpus):
    cid = run(docker, *compose, "ps", "-q", "fail2play", capture=True, env=env).stdout.strip()
    if not cid or "\n" in cid:
        raise RuntimeError("Expected one running Fail2Play service")
    data = json.loads(run(docker, "inspect", cid, capture=True).stdout)[0]
    if not data["State"]["Running"]:
        raise RuntimeError("Fail2Play did not start")
    validate_container(data, cpus, runtime)
    def cgroup(name):
        return run(docker, "exec", cid, "cat", f"/sys/fs/cgroup/{name}", capture=True).stdout
    validate_cgroup(cgroup("cpu.max"), cgroup("memory.max"), cgroup("pids.max"), cpus, cgroup("memory.swap.max"))
    for _ in range(20):
        result = run(docker, "exec", cid, "sh", "-ec",
                     "test $(cat /proc/1/comm) = sshd && sshd -t",
                     capture=True, check=False)
        if result.returncode == 0:
            break
        time.sleep(0.5)
    else:
        raise RuntimeError("sshd did not become ready")
    fingerprint = run(docker, "exec", cid, "ssh-keygen", "-lf",
                      "/run/sshd/host_ed25519_key", capture=True).stdout.strip()
    print(f"PASS: rootless {runtime}, loopback only, cgroup CPU <= {cpus} cores, "
          f"128 MiB memory, 64 PIDs; decoy host key: {fingerprint}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["build", "start", "check", "stop"])
    parser.add_argument("--runtime", choices=["runc", "runsc"], default="runc")
    args = parser.parse_args()
    try:
        uid, docker = ensure_account()
        info = json.loads(run(docker, "info", "--format", "{{json .}}", capture=True).stdout)
        validate_engine(info, args.runtime)
        cpus = quota(os.sysconf("SC_NPROCESSORS_ONLN"))
        env = {"F2P_ROOTLESS_RUNTIME": args.runtime, "F2P_ROOTLESS_CPU": cpus}
        compose = compose_args(args.runtime)
        if args.action == "stop":
            run(docker, *compose, "down", env=env)  # Never remove volumes.
            return
        if args.action == "build":
            if run(docker, "ps", "-q", capture=True).stdout.strip():
                raise RuntimeError("Stop all dedicated rootless containers before building")
            run(docker, *compose, "build", env=env)
            return
        check_exclusive(docker, compose, env)
        if args.action == "start":
            # The entire Compose project is separate from the default stack.
            # Do not implicitly fetch/pull/build while accepting connections.
            try:
                verify_guard(uid)
                run(docker, *compose, "up", "-d", "--no-build", "--pull", "never", env=env)
                verify(docker, compose, env, args.runtime, cpus)
            except Exception:
                run(docker, *compose, "stop", env=env, check=False)
                raise
        else:
            try:
                verify_guard(uid)
                verify(docker, compose, env, args.runtime, cpus)
            except Exception:
                run(docker, *compose, "stop", env=env, check=False)
                raise
    except (OSError, RuntimeError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        parser.exit(1, f"FAIL: {exc}\n")


if __name__ == "__main__":
    main()
