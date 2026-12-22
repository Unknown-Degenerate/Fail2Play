#!/usr/bin/env python3
"""Copy explicitly supplied native Win32 game distributions onto the tools CD.
No downloads, no execution; reject non-i386 binaries and symlinks.
"""
import pathlib
import shutil
import struct
import sys

ENGINES = {"nethack": "nethack.exe", "brogue": "brogue.exe", "angband": "angband.exe"}

def pe32(path):
    with path.open("rb") as f:
        head = f.read(64)
        if len(head) != 64 or head[:2] != b"MZ":
            return False
        f.seek(struct.unpack_from("<I", head, 60)[0])
        pe = f.read(26)
    return (len(pe) == 26 and pe[:4] == b"PE\0\0" and
            struct.unpack_from("<H", pe, 4)[0] == 0x14C and
            struct.unpack_from("<H", pe, 24)[0] == 0x10B)

def stage(src, dst):
    selected = 0
    for name, executable in ENGINES.items():
        folder = src / name
        if not folder.exists():
            continue
        if not folder.is_dir() or folder.is_symlink():
            raise ValueError(f"Invalid engine directory: {folder}")
        files = list(folder.rglob("*"))
        if any(p.is_symlink() for p in files):
            raise ValueError(f"Symlinks are not accepted: {folder}")
        if not any(p.is_file() and p.parent == folder and p.name.lower() == executable for p in files):
            raise ValueError(f"{folder}: extract the distribution with {executable} at its top level")
        for path in files:
            if path.is_file() and path.suffix.lower() in (".exe", ".dll") and not pe32(path):
                raise ValueError(f"Not an i386 PE32 executable/library: {path}")
            if not path.is_file() and not path.is_dir():
                raise ValueError(f"Not a regular file/directory: {path}")
        shutil.copytree(folder, dst / name)
        selected += 1
        print(f"Staged {name}: i386 candidate (runtime not verified)")
    if not selected:
        raise ValueError(f"No nethack, brogue or angband distribution in {src}")

if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: stage-nt-engines.py SOURCE_DIR DEST_DIR")
    try:
        stage(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]))
    except (OSError, ValueError) as e:
        sys.exit(str(e))
