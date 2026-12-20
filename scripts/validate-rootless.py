#!/usr/bin/env python3
"""Private operator validation of an already running rootless runc profile."""
import argparse
import fcntl
import hashlib
import importlib.util
import io
import ipaddress
import json
import os
from pathlib import Path
import pty
import pwd
import re
import select
import socket
import struct
import subprocess
import sys
import tarfile
import tempfile
import termios
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
from test_live_keypress import CASES, run_case
from test_nethack_pty import screen_state

spec = importlib.util.spec_from_file_location("rootless_deploy", ROOT / "scripts/rootless-deploy.py")
deploy = importlib.util.module_from_spec(spec)
spec.loader.exec_module(deploy)
GAMES = ("block-tarpit", "rogue-access", "the-counter", "the-depths", "nethack",
         "packet-paddle", "brogue-ce", "packet-crossing", "port-invaders",
         "brute-force-bricks", "angband")
BENCH = ("block-tarpit", "the-counter", "packet-paddle", "brute-force-bricks",
         "packet-crossing", "port-invaders")
SELECTOR = "/run/f2p-validation-game"


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def wrapper(source):
    """Change only the two trusted invocations, never consume SSH arguments."""
    needle = "/usr/local/bin/fail2play\n"
    require(source.count(needle) == 2, "Unexpected session wrapper; review manually")
    header = (
        'game="$(cat ' + SELECTOR + ')" || exit 1\n'
        'case "$game" in\n'
        '    ' + '|'.join(GAMES) + ') ;;\n'
        '    *) exit 1 ;;\n'
        'esac\n'
    )
    require(source.startswith("#!/bin/sh\n"), "Unexpected session shell")
    return source.replace("#!/bin/sh\n", "#!/bin/sh\n" + header, 1).replace(
        needle, '/usr/local/bin/fail2play --game "$game"\n')


def fixture_tar(source):
    files = {"fail2play-session": (wrapper(source), 0o755)}
    result = io.BytesIO()
    with tarfile.open(fileobj=result, mode="w") as archive:
        for name, (content, mode) in files.items():
            data = content.encode()
            item = tarfile.TarInfo(name)
            item.mode, item.size = mode, len(data)
            archive.addfile(item, io.BytesIO(data))
    return result.getvalue()


class Host:
    def __init__(self, checkout):
        self.uid = pwd.getpwnam("fail2play").pw_uid
        require(os.getuid() not in (0, self.uid), "Run from your normal administrator account, not root/fail2play")
        self.checkout = str(checkout)
        self.cores = os.sysconf("SC_NPROCESSORS_ONLN")
        self.cpus = deploy.quota(self.cores)
        self.account = ["sudo", "-H", "-u", "fail2play", "--"]
        self.prefix = self.account + ["env", "-u", "DOCKER_HOST", "-u", "DOCKER_CONTEXT",
                                     "F2P_ROOTLESS_RUNTIME=runc", f"F2P_ROOTLESS_CPU={self.cpus}",
                                     "docker", "--host", f"unix:///run/user/{self.uid}/docker.sock"]
        self.cid = None

    def docker(self, *args, data=None, capture=True, check=True, timeout=90):
        return subprocess.run(self.prefix + list(args), input=data, stdout=subprocess.PIPE if capture else None,
                              stderr=subprocess.PIPE if capture else None, check=check,
                              timeout=timeout)

    def out(self, *args):
        return self.docker(*args).stdout.decode().strip()

    def launcher(self, action):
        subprocess.run(self.account + ["python3", self.checkout + "/scripts/rootless-deploy.py",
                                       action], check=True, timeout=90)

    def inspect(self, cid):
        return json.loads(self.out("inspect", cid))[0]

    def prepare(self):
        self.launcher("check")  # includes guard and real container checks
        deploy.validate_engine(json.loads(self.out("info", "--format", "{{json .}}")), "runc")
        active = self.out("ps", "-q", "--no-trunc").splitlines()
        require(len(active) == 1, "Expected exactly one dedicated container")
        self.cid = active[0]
        info = self.inspect(self.cid)
        require(info["Config"]["Labels"]["com.docker.compose.project"] == "fail2play-rootless",
                "Unexpected running Compose project")
        deploy.validate_container(info, self.cpus, "runc")
        return info

    def key(self, cid):
        data = self.out("exec", cid, "ssh-keygen", "-y", "-f", "/run/sshd/host_ed25519_key").split()
        require(len(data) >= 2 and data[0] == "ssh-ed25519", "Unexpected SSH host key")
        return " ".join(data[:2])

    def exec(self, cid, *args):
        return self.out("exec", cid, *args)


def ssh_base(known, tty):
    return ["ssh", "-F", "/dev/null", "-tt" if tty else "-T", "-p", "2222",
            "-o", f"UserKnownHostsFile={known}", "-o", "GlobalKnownHostsFile=/dev/null",
            "-o", "StrictHostKeyChecking=yes", "-o", "PreferredAuthentications=none",
            "-o", "BatchMode=yes", "-o", "ConnectTimeout=5", "-o", "LogLevel=ERROR"]


def pin(directory, key):
    path = Path(directory) / "known_hosts"
    path.write_text("[127.0.0.1]:2222 " + key + "\n")
    path.chmod(0o600)
    return path


class Terminal:
    def __init__(self, command, rows=24, cols=80):
        self.master, self.slave = pty.openpty()
        self.before = termios.tcgetattr(self.slave)
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        self.proc = subprocess.Popen(command, stdin=self.slave, stdout=self.slave, stderr=self.slave,
                                     env=dict(os.environ, TERM="xterm"))
        self.output = bytearray()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(3)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        os.close(self.master)
        os.close(self.slave)

    def wait(self, predicate, timeout=15):
        end = time.monotonic() + timeout
        while not predicate():
            if self.proc.poll() is not None or time.monotonic() >= end:
                raise RuntimeError(f"Expected PTY state not reached: {bytes(self.output[-1500:])!r}")
            if select.select([self.master], [], [], 0.1)[0]:
                chunk = os.read(self.master, 8192)
                require(bool(chunk), "Unexpected PTY EOF")
                self.output.extend(chunk)

    def expect(self, pattern, timeout=15, start=0):
        self.wait(lambda: re.search(pattern, self.output[start:], re.I), timeout)

    def send(self, key):
        require(not isinstance(key, str), "Send raw key bytes")
        os.write(self.master, key)

    def action(self, key, pattern):
        start = len(self.output)
        self.send(key)
        self.expect(pattern, start=start)

    def quit(self, marker=b"ACCESS DENIED"):
        require(not termios.tcgetattr(self.slave)[3] & termios.ICANON, "Canonical input unexpectedly enabled")
        self.send(b"\x03")
        self.expect(marker, 12)
        require(self.proc.wait(10) == 0, "SSH session failed to exit")
        # Drain remaining transcript before checking forbidden command markers.
        while select.select([self.master], [], [], 0)[0]:
            chunk = os.read(self.master, 8192)
            if not chunk:
                break
            self.output.extend(chunk)
        require(termios.tcgetattr(self.slave) == self.before, "PTY not restored")


def native_smoke(game, command):
    with Terminal(command, 40, 120) as t:
        t.expect(rb"Fail2Play: today's game is " + game.encode())
        t.wait(lambda: len(t.output) > 300 and b"\x1b[" in t.output
               and b"ACCESS DENIED" not in t.output, 25)
        t.quit()
    print(f"PASS: {game}: native startup, Ctrl-C and PTY restoration (movement not tested)")


def nethack_smoke(command):
    # Independent of the randomized native repeat-wait CI test.
    with Terminal(command) as t:
        t.expect(b"Kill the Wizard of Yendor to gain access")
        t.action(b" ", rb"Who are you\?")
        t.action(b"Explorer\r", rb"Shall I pick .*\[ynaq\]")
        t.action(b"n", rb"w - a Wizard")
        t.action(b"w", rb"h - human")
        t.action(b"h", rb"f - female")
        t.action(b"f", rb"n - neutral")
        t.action(b"n", rb"Explorer, neutral female human Wizard")
        t.action(b"y", rb"Hello Explorer, welcome to NetHack")
        def state(predicate):
            seen = -1
            def ready():
                nonlocal seen
                screen, player, turn = screen_state(bytes(t.output))
                if any("--More--" in "".join(row) for row in screen):
                    if seen != len(t.output):
                        seen = len(t.output)
                        t.send(b" ")
                    return False
                return predicate(screen, player, turn)
            t.wait(ready, 12)
            return screen_state(bytes(t.output))
        screen, player, turn = state(lambda s, p, n: len(p) == 1 and n is not None)
        x, y = player[0]
        moves = [(dx,dy,k) for dx,dy,k in ((0,-1,b"8"),(0,1,b"2"),(1,0,b"6"),(-1,0,b"4"))
                 if 0 <= x+dx < 80 and 1 <= y+dy < 22 and screen[y+dy][x+dx] in ".<#>"]
        require(bool(moves), "No visible open adjacent tile for keypad test; rerun")
        dx,dy,key = moves[0]
        t.send(key)
        state(lambda s,p,n: p == [(x+dx,y+dy)] and n == turn+1)
        t.quit()
    print("PASS: nethack: character creation, single-byte keypad displacement, Ctrl-C and PTY restoration")


def validate_fixture(host, cid, project):
    deploy.validate_container(host.inspect(cid), host.cpus, "runc", validation_project=project)
    cpu, mem, pids, swap = [host.exec(cid, "cat", "/sys/fs/cgroup/" + name)
                            for name in ("cpu.max", "memory.max", "pids.max", "memory.swap.max")]
    deploy.validate_cgroup(cpu, mem, pids, host.cpus, swap)
    for _ in range(30):
        result = host.docker("exec", cid, "sh", "-ec", "test $(cat /proc/1/comm) = sshd && sshd -t",
                             check=False)
        if result.returncode == 0:
            return
        time.sleep(.5)
    raise RuntimeError("Disposable sshd failed to start")


def database_digests(host, cid):
    result = {}
    for name in ("highscores", "counter", "depths"):
        path = "/data/" + name + ".sqlite3"
        exists = host.docker("exec", cid, "test", "-f", path, check=False)
        require(exists.returncode in (0, 1), "Database existence probe failed")
        result[name] = None if exists.returncode == 1 else hashlib.sha256(
            host.docker("exec", "-u", "visitor", cid, "sqlite3", "-readonly", path, ".dump").stdout
        ).hexdigest()
    return result


def ssh_games(host):
    info = host.prepare()
    original_key = host.key(host.cid)
    original_databases = database_digests(host, host.cid)
    original_binary = host.exec(host.cid, "sha256sum", "/usr/local/bin/fail2play")
    tag = uuid.uuid4().hex[:12]
    project = "fail2play-validation-" + tag
    image = "fail2play-validation:" + tag
    seed_name = project + "-seed"
    compose = ["compose", "--project-directory", host.checkout, "-p", project, "--env-file", "/dev/null",
               "-f", host.checkout + "/compose.rootless.yaml", "-f", "-"]
    override = json.dumps({"services":{"fail2play":{"image":image}}}).encode()
    def compose_run(*args, **kw):
        return host.docker(*compose, *args, data=override, **kw)
    require(host.out("image", "inspect", "--format", "{{.Id}}", deploy.IMAGE) == info["Image"],
            "Running image differs from local production tag")
    # Use exactly the deployed wrapper, not an unrelated checkout's copy.
    original_wrapper = host.exec(host.cid, "cat", "/usr/local/bin/fail2play-session") + "\n"
    require(original_wrapper == (ROOT / "session.sh").read_text(), "Installed session wrapper differs from checkout")
    payload = fixture_tar(original_wrapper)
    stopped = False
    fixture_started = False
    image_created = False
    seed = None
    failures = []
    try:
        # Stop rather than remove the original container/volumes. Guard stays installed.
        host.docker("stop", host.cid, capture=False)
        stopped = True
        require(not host.out("ps", "-q"), "Unexpected workload in dedicated daemon")
        # Never run this stopped seed. Copy only the fixture wrapper into its
        # unused writable layer, then commit the local image; no build/pull or
        # registry access is needed. The actual fixture is fully hardened.
        seed = host.out("create", "--pull=never", "--network=none", "--name", seed_name,
                        "--cap-drop=ALL", "--security-opt=no-new-privileges:true", info["Image"])
        host.docker("cp", "-a", "-", seed + ":/usr/local/bin/", data=payload)
        host.docker("commit", seed, image, capture=False, timeout=180)
        image_created = True
        host.docker("rm", seed)
        seed = None
        fixture_started = True
        compose_run("up", "-d", "--no-build", "--pull", "never", capture=False)
        active = host.out("ps", "-q", "--no-trunc").splitlines()
        require(len(active) == 1, "Expected one disposable service")
        cid = active[0]
        validate_fixture(host, cid, project)
        require(host.exec(cid, "sha256sum", "/usr/local/bin/fail2play") == original_binary,
                "Fixture binary differs from deployed binary")
        require(host.exec(cid, "stat", "-c", "%u:%g %a", "/usr/local/bin/fail2play-session") == "0:0 755",
                "Fixture wrapper not root-owned/executable")
        with tempfile.TemporaryDirectory(prefix="f2p-known-") as temp:
            known = pin(temp, host.key(cid))
            command = ssh_base(known, True) + ["visitor@127.0.0.1"]
            for game in GAMES:
                host.exec(cid, "sh", "-ec",
                          'p=$(mktemp /run/f2p-validation-game.XXXXXX); printf "%s\\n" "$1" > "$p"; chmod 0444 "$p"; mv "$p" /run/f2p-validation-game',
                          "selector", game)
                try:
                    if game in CASES:
                        run_case(game, command, dict(os.environ, TERM="xterm"))
                    elif game == "nethack":
                        nethack_smoke(command)
                    else:
                        native_smoke(game, command)
                except (AssertionError, RuntimeError, OSError, subprocess.SubprocessError) as exc:
                    failures.append(game)
                    print(f"FAIL: {game}: {exc}", file=sys.stderr)
        require(not failures, "SSH games failed: " + ", ".join(failures))
    finally:
        # Only the unique disposable project may use --volumes.
        if fixture_started:
            compose_run("stop", capture=False, check=False)
            compose_run("down", "--volumes", capture=False)
        if image_created:
            host.docker("image", "rm", image, capture=False)
        if seed is not None:
            host.docker("rm", seed, capture=False)
    if stopped:
        host.launcher("start")
        host.prepare()
        require(host.key(host.cid) == original_key, "Production SSH key changed")
        require(database_digests(host, host.cid) == original_databases, "Production database logical dumps changed")
        print("PASS: original profile restored; host key and existing database logical dumps unchanged")


def forwarding(host):
    with tempfile.TemporaryDirectory(prefix="f2p-known-") as temp:
        known = pin(temp, host.key(host.cid))
        base = ["LogLevel=INFO" if arg == "LogLevel=ERROR" else arg for arg in ssh_base(known, False)]
        target = "visitor@127.0.0.1"
        unique = "F2P_FORBIDDEN_" + uuid.uuid4().hex
        today = host.exec(host.cid, "/usr/local/bin/fail2play", "--today")
        with Terminal(ssh_base(known, True) + [target, "printf '%s\\n' " + unique], rows=40, cols=120) as t:
            if today in CASES:
                t.expect(re.escape(CASES[today][0]))
            elif today == "nethack":
                t.expect(b"Press Space to begin")
            else:
                t.expect(rb"Fail2Play: today's game is " + today.encode())
                t.wait(lambda: len(t.output) > 300 and b"\x1b[" in t.output, 25)
            t.quit(b"SESSION CLOSED" if today == "rogue-access" else b"ACCESS DENIED")
            require(unique.encode() not in t.output, "Remote command was executed")
        print("PASS: remote command ignored; actual daily game launched")
        for name, options, expected in (
            ("direct TCP (local forwarding channel)", ["-W", "127.0.0.1:2222"], b"administratively prohibited"),
            ("remote TCP", ["-N", "-o", "ExitOnForwardFailure=yes", "-R", "127.0.0.1:0:127.0.0.1:2222"], b"remote port forwarding failed"),
        ):
            res = subprocess.run(base + options + [target], stdin=subprocess.DEVNULL,
                                 capture_output=True, timeout=10)
            require(res.returncode != 0 and expected in res.stderr.lower(),
                    f"{name}: denial not verified: {res.stderr!r}")
            print(f"PASS: {name} denied by SSH")
        config = dict(line.split(None, 1) for line in host.exec(host.cid, "sshd", "-T").splitlines() if " " in line)
        for key, value in {"disableforwarding":"yes", "allowtcpforwarding":"no", "allowagentforwarding":"no",
                           "x11forwarding":"no", "permittunnel":"no",
                           "forcecommand":"/usr/local/bin/fail2play-session"}.items():
            require(config.get(key) == value, "Unexpected effective sshd setting: " + key)
        print("PASS: effective SSH settings disable all forwarding (agent/X11/tunnel policy only)")


def denied(host, address, port):
    result = host.docker("exec", "-u", "visitor", host.cid, "timeout", "4", "bash", "-c",
                         'exec 3<>/dev/tcp/"$1"/"$2"', "probe", str(address), str(port), check=False)
    require(result.returncode in (1, 124), f"Canary denial not established: {result.returncode} {result.stderr!r}")


def local_canary(host, address, destination=None):
    family = socket.AF_INET if address.version == 4 else socket.AF_INET6
    with socket.socket(family, socket.SOCK_STREAM) as s:
        if family == socket.AF_INET6:
            s.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
        s.bind((str(address), 0))
        s.listen(4)
        port = s.getsockname()[1]
        with socket.create_connection((str(address), port), timeout=3):
            conn, _ = s.accept()
            conn.close()
        dest = destination or address
        denied(host, dest, port)
        require(not select.select([s], [], [], .2)[0], f"Container reached host canary {dest}")
        print(f"PASS: IPv{dest.version} controlled host canary denied (positive control succeeded)")


def network(host, args):
    host.prepare()
    listeners = subprocess.check_output(["ss", "-H", "-ltn", "sport = :2222"], text=True)
    require({line.split()[3] for line in listeners.splitlines()} == {"127.0.0.1:2222"},
            "Host port 2222 is not exclusively loopback-bound")
    print("PASS: actual host listener is loopback only")
    subprocess.run(["sudo", "nft", "-n", "list", "table", "inet", "fail2play_rootless"], check=True)
    forwarding(host)
    # Positive control for the actual container probe command: its own SSH
    # listener must be reachable from visitor before testing other addresses.
    host.out("exec", "-u", "visitor", host.cid, "timeout", "4", "bash", "-c", 'exec 3<>/dev/tcp/127.0.0.1/2222')
    # slirp4netns default host-loopback alias; operator may override for a
    # custom network. A failure establishes only denial to this address.
    local_canary(host, ipaddress.ip_address("127.0.0.1"), args.loopback_alias)
    for addr in args.canary:
        require(not addr.is_loopback and not addr.is_unspecified and not addr.is_multicast and
                not addr.is_link_local, "Use an assigned non-link-local host address")
        local_canary(host, addr)
    for addr, port in args.peer:
        with socket.create_connection((str(addr), port), timeout=5):
            pass
        denied(host, addr, port)
        print(f"PASS: IPv{addr.version} controlled peer TCP canary denied; confirm peer received only positive control")
    for version in (4, 6):
        if not any(a.version == version for a in args.canary) and not any(a.version == version for a,p in args.peer):
            print(f"SKIP: IPv{version} non-loopback egress not tested")
    print("SKIP: direct LAN ingress must be checked from a second authorized device")
    subprocess.run(["sudo", "nft", "-n", "list", "table", "inet", "fail2play_rootless"], check=True)
    host.launcher("check")


def slice_quota(value, cores):
    maximum, period = value.split()
    require(maximum != "max" and int(maximum) > 0 and int(period) > 0, "Missing account CPU limit")
    quota = int(maximum) / int(period)
    require(quota <= cores / 10 + 1e-8, "Account CPU quota exceeds 10% of online logical CPUs")
    return quota


def snapshot(path):
    stats = dict(line.split() for line in (path / "cpu.stat").read_text().splitlines())
    return {"time":time.monotonic(), "cpu_usec":int(stats["usage_usec"]),
            "throttled":int(stats.get("nr_throttled", 0)),
            "memory_bytes":int((path / "memory.current").read_text()),
            "tasks":int((path / "pids.current").read_text())}


def summarize(samples, cores):
    first, last = samples[0], samples[-1]
    wall = last["time"] - first["time"]
    cpu = (last["cpu_usec"] - first["cpu_usec"]) / 1e6
    require(wall > 0 and cpu >= 0, "Cgroup counters reset during benchmark")
    return {"wall_seconds":wall, "slice_cpu_seconds":cpu, "slice_host_cpu_percent":100*cpu/wall/cores,
            "sampled_peak_memory_bytes":max(s["memory_bytes"] for s in samples),
            "sampled_peak_tasks":max(s["tasks"] for s in samples),
            "slice_throttled_periods":last["throttled"]-first["throttled"]}


def helper_placement(host, path):
    # Inspect host processes, not namespace-local PIDs from Docker inspect.
    relative = "/" + str(path.relative_to("/sys/fs/cgroup"))
    ps = subprocess.check_output(["ps", "-eo", "uid=,pid=,comm="], text=True)
    found = set()
    for line in ps.splitlines():
        uid, pid, name = line.split(None, 2)
        if int(uid) != host.uid:
            continue
        if name not in ("rootlesskit", "slirp4netns", "dockerd", "containerd", "containerd-shim"):
            continue
        record = Path("/proc") / pid / "cgroup"
        try:
            membership = record.read_text().strip().split("::",1)[1]
        except PermissionError:
            membership = subprocess.check_output(["sudo", "cat", str(record)], text=True).strip().split("::",1)[1]
        require(membership == relative or membership.startswith(relative + "/"),
                f"{name} is outside dedicated user slice")
        found.add(name)
    require({"rootlesskit","slirp4netns","dockerd","containerd"} <= found, "Not all expected host helpers observed")
    return sorted(found)


def resources(host, args):
    host.prepare()
    path = Path(f"/sys/fs/cgroup/user.slice/user-{host.uid}.slice")
    quota = slice_quota((path / "cpu.max").read_text(), host.cores)
    helpers = helper_placement(host, path)
    print(f"PASS: account CPU quota {quota:.2f} cores; host helpers in dedicated slice: {', '.join(helpers)}")
    # Actual container cgroup plus the helper-process account slice.
    info = {"scope":"dedicated user slice; internal bot load, not SSH clients or unrelated host/kernel work",
            "online_logical_cpus":host.cores, "slice_quota_cores":quota, "helpers":helpers,
            "bots":args.bots,"requested_seconds_per_game":args.seconds,"games":[], "status":"incomplete"}
    dest = Path(args.report).expanduser()
    # Fail rather than overwrite an earlier private report.
    with dest.open("x", encoding="utf-8") as report:
        json.dump(info, report, indent=2); report.flush()
        for game in BENCH:
            samples = [snapshot(path)]
            cmd = host.prefix + ["exec","-u","visitor",host.cid,"/usr/local/bin/fail2play",
                                 "--benchmark",game,"--bots",str(args.bots),"--seconds",str(args.seconds),
                                 "--report-dir","/data/benchmarks"]
            with tempfile.TemporaryFile() as log:
                proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT)
                try:
                    while proc.poll() is None:
                        time.sleep(1)
                        samples.append(snapshot(path))
                        if time.monotonic()-samples[0]["time"] > args.seconds+60:
                            raise RuntimeError("Benchmark timed out")
                finally:
                    if proc.poll() is None:
                        proc.terminate()
                        try: proc.wait(5)
                        except subprocess.TimeoutExpired: proc.kill(); proc.wait()
                log.seek(0)
                output = log.read().decode(errors="replace")
            print(output, end="")
            require(proc.returncode == 0, "Benchmark failed: " + game)
            require(slice_quota((path / "cpu.max").read_text(), host.cores) == quota, "CPU quota changed")
            helper_placement(host, path)
            result = summarize(samples, host.cores)
            result["game"] = game
            result["benchmark_output"] = output.strip()
            info["games"].append(result)
            print(f"{game}: whole-slice {result['slice_host_cpu_percent']:.3f}% host CPU, "
                  f"sampled memory {result['sampled_peak_memory_bytes']/1024**2:.1f} MiB, "
                  f"tasks {result['sampled_peak_tasks']}")
            # Save every completed sample, even if a subsequent benchmark fails.
            report.seek(0); json.dump(info, report, indent=2); report.truncate(); report.flush()
        host.launcher("check")
        info["status"] = "complete"
        report.seek(0); json.dump(info, report, indent=2); report.truncate(); report.flush()
    print(f"Private resource report: {dest}")


def peer_arg(value):
    address, separator, port = value.rpartition(",")
    if not separator or not port.isdigit() or not 1 <= int(port) <= 65535:
        raise argparse.ArgumentTypeError("Use IP,PORT for a controlled TCP peer listener")
    try:
        addr = ipaddress.ip_address(address)
        if addr.is_unspecified or addr.is_multicast or addr.is_link_local or addr.is_loopback:
            raise ValueError("Use a non-loopback, non-link-local peer IP")
        return addr, int(port)
    except ValueError as exc:
        raise argparse.ArgumentTypeError(str(exc)) from exc


def main():
    os.umask(0o077)
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--checkout", type=Path, default=Path("/home/fail2play/Fail2Play"))
    sub = p.add_subparsers(dest="task", required=True)
    ssh = sub.add_parser("ssh", help="Disruptive: temporary disposable service on loopback 2222")
    ssh.add_argument("--idle-confirmed", action="store_true", required=True)
    net = sub.add_parser("network")
    net.add_argument("--canary", type=ipaddress.ip_address, action="append", default=[])
    net.add_argument("--loopback-alias", type=ipaddress.IPv4Address, default=ipaddress.IPv4Address("10.0.2.2"))
    net.add_argument("--peer", type=peer_arg, action="append", default=[], help="Owned TCP peer IP,PORT")
    res = sub.add_parser("resources")
    res.add_argument("--idle-confirmed", action="store_true", required=True)
    res.add_argument("--bots", type=int, choices=range(1, 57), default=32, metavar="1..56")
    res.add_argument("--seconds", type=int, choices=range(1, 601), default=60, metavar="1..600")
    res.add_argument("--report", default="rootless-slice-" + uuid.uuid4().hex[:12] + ".json")
    args = p.parse_args()
    host = None
    try:
        host = Host(args.checkout)
        if args.task == "ssh":
            ssh_games(host)
        elif args.task == "network":
            network(host, args)
        else:
            resources(host, args)
    except (Exception, KeyboardInterrupt) as exc:
        # Never silently leave a failed isolation profile serving connections.
        if host is not None and host.cid is not None:
            try:
                host.docker("stop", host.cid, capture=False, check=False)
            except Exception:
                pass
        if isinstance(exc, subprocess.CalledProcessError) and exc.stderr:
            print(exc.stderr.decode(errors="replace") if isinstance(exc.stderr, bytes) else exc.stderr,
                  file=sys.stderr)
        p.exit(1, f"FAIL: {exc}\nKeep the test service private; inspect the failure before restarting.\n")


if __name__ == "__main__":
    main()
