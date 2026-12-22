"""Local game selector, native hand-off and explicit ISO staging checks."""
import os
import pathlib
import struct
import subprocess
import sys
import tempfile

binary = pathlib.Path(sys.argv[1]).resolve()
stage = pathlib.Path(__file__).resolve().parents[2] / "stage-nt-engines.py"
env = os.environ.copy()
env.pop("SSH_CONNECTION", None)
env["FAIL2PLAY_LOCAL_GAME_CONFIG"] = os.devnull

def run(args, **kwargs):
    return subprocess.run([str(binary), *args], env=kwargs.pop("env", env),
                          input=kwargs.pop("input", ""), text=True,
                          capture_output=True, check=False, **kwargs)

names = run(["--list"]).stdout.splitlines()
assert names == ["packet-paddle", "the-counter", "packet-crossing", "block-tarpit",
                 "brute-force-bricks", "port-invaders", "rogue-access", "the-depths",
                 "nethack", "brogue-ce", "angband"]
with tempfile.TemporaryDirectory() as tmp:
    base = pathlib.Path(tmp)
    executable = base / "native engine"
    executable.write_text("#!/bin/sh\nprintf 'NATIVE HANDOFF OK\\n'\n")
    executable.chmod(0o755)
    for name, var, hotkey in [("nethack", "FAIL2PLAY_NETHACK", "9"),
                              ("brogue-ce", "FAIL2PLAY_BROGUE", "a"),
                              ("angband", "FAIL2PLAY_ANGBAND", "b")]:
        test_env = dict(env, **{var: str(executable)})
        result = run(["--game", name], env=test_env)
        assert result.returncode == 0 and "NATIVE HANDOFF OK" in result.stdout
        result = run([], env=test_env, input=hotkey)
        assert result.returncode == 0 and "NATIVE HANDOFF OK" in result.stdout
        result = run(["--game", name], env=dict(test_env, SSH_CONNECTION="test"))
        assert result.returncode != 0 and "NATIVE HANDOFF OK" not in result.stdout
        result = run(["--game", name], env=dict(env, **{var: str(base / "missing")}))
        assert result.returncode == 2 and var in result.stderr
    config = base / "local-game.txt"
    config.write_text(f"private-game\nPrivate local game\n{executable}\n")
    local_env = dict(env, FAIL2PLAY_LOCAL_GAME_CONFIG=str(config))
    assert run(["--list"], env=local_env).stdout.splitlines() == names + ["private-game"]
    for args, keys in [(["--game", "private-game"], ""), ([], "c")]:
        result = run(args, env=local_env, input=keys)
        assert result.returncode == 0 and "NATIVE HANDOFF OK" in result.stdout
    assert run([], env=dict(local_env, SSH_CONNECTION="test"), input="c").returncode != 0
    config.write_text(f"nethack\nDuplicate\n{executable}\n")
    assert run(["--list"], env=local_env).stdout.splitlines() == names
    config.write_text("extra\nInvalid\nrelative/path\n")
    assert run(["--list"], env=local_env).stdout.splitlines() == names
    source = base / "sources"
    folder = source / "nethack"
    folder.mkdir(parents=True)
    exe = folder / "NetHack.exe"
    # Minimal synthetic headers test the architecture gate, not executable startup.
    def header(machine, magic):
        data = bytearray(90)
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 60, 64)
        data[64:68] = b"PE\0\0"
        struct.pack_into("<H", data, 68, machine)
        struct.pack_into("<H", data, 88, magic)
        return data
    exe.write_bytes(header(0x14C, 0x10B))
    destination = base / "staged"
    cmd = [sys.executable, str(stage), str(source), str(destination)]
    subprocess.run(cmd, check=True, capture_output=True)
    assert (destination / "nethack" / "NetHack.exe").read_bytes() == exe.read_bytes()
    local = source / "local"
    local.mkdir()
    (local / "extra.exe").write_bytes(header(0x14C, 0x10B))
    (source / "local-game.txt").write_text("extra\nExtra game\nC:\\Fail2Play\\engines\\local\\extra.exe\n")
    subprocess.run([*cmd[:-1], str(base / "with-local")], check=True, capture_output=True)
    assert (base / "with-local" / "local-game.txt").is_file()
    assert (base / "with-local" / "local" / "extra.exe").is_file()
    exe.write_bytes(header(0x8664, 0x20B))
    result = subprocess.run([*cmd[:-1], str(base / "rejected")], capture_output=True, text=True)
    assert result.returncode != 0 and "Not an i386 PE32" in result.stderr
print("Launcher: eleven entries, all three native hand-offs, configurable local entry, missing engine/SSH rejection and PE32 staging gate passed")
