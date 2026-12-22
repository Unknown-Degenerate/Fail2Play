#!/usr/bin/env python3
"""Adapt exactly the NetHack 5.0.0 Windows source for a 32-bit NT candidate.
Run only on a fresh verified source archive, not on the Linux engine.
"""
from pathlib import Path
import re
import sys

def replace_one(s, pattern, replacement):
    out, n = re.subn(pattern, lambda _: replacement, s, flags=re.M | re.S)
    if n != 1:
        raise ValueError(f"NetHack 5.0.0 source did not match: {pattern}")
    return out

def normalize_windows_headers(root, header_dir):
    # MinGW's Windows SDK headers use lower-case names on a case-sensitive host.
    headers = {p.name.lower():p.name for p in header_dir.iterdir() if p.is_file()}
    if not headers:
        raise ValueError("Could not locate MinGW SDK headers")
    for folder in ("include", "src", "sys/windows", "win/win32", "util", "sound", "sys/share"):
        for p in (root / folder).rglob("*"):
            if p.suffix.lower() not in (".c", ".h", ".cpp", ".rc") or not p.is_file():
                continue
            original = p.read_bytes()
            def rename(m):
                name = m.group(2).decode("ascii")
                return m.group(1) + headers.get(name.lower(), name).encode("ascii") + m.group(3)
            new = re.sub(rb"(?m)^(\s*#\s*include\s*[<\"])([A-Za-z0-9_.-]+)([>\"])", rename, original)
            if new != original:
                p.write_bytes(new)

def prepare(root, header_dir=None):
    make = root / "sys/windows/GNUmakefile"
    s = make.read_text()
    if 'NETHACK_VERSION="5.0.0"' not in s:
        raise ValueError("Expected the NetHack 5.0.0 release")
    # All tools executing during build are PE32. Wine executes them on Linux.
    # Keep builds serial since upstream setup creates generated files as side effects.
    s = re.sub(r"(?m)^\t(\$[<^](?: [^\n]*)?)$", r"\twine \1", s)
    s = s.replace("\t$(U)dlb.exe ", "\twine $(U)dlb.exe ")
    s = s.replace("\tar rcs ", "\t$(AR) rcs ")
    # GNUmakefile defines fetch targets only when online; our pinned Lua
    # is already extracted and the optional PDCurses port is disabled.
    s += "\n.PHONY: fetchlua fetchpdcurses\nfetchlua fetchpdcurses:\n\t@:\n"
    s = s.replace("-lrpcrt4 -lbcrypt", "-lrpcrt4 -ladvapi32")
    # Use the console resource only; never identify the result as Win10.
    (root / "src/GNUmakefile").write_text(s)
    (root / "src/GNUmakefile.depend").write_bytes(
        (root / "sys/windows/GNUmakefile.depend").read_bytes())
    p = root / "sys/windows/windsys.c"
    s = p.read_text().replace("#include <bcrypt.h>", "#include <wincrypt.h>\n#include <bcrypt.h>", 1)
    s = replace_one(s, r"unsigned long\nsys_random_seed\(void\)\n\{.*?\n\}", '''unsigned long
sys_random_seed(void)
{
    unsigned long seed = 0UL;
    HCRYPTPROV provider = 0;
    if (CryptAcquireContextA(&provider, NULL, NULL, PROV_RSA_FULL,
                             CRYPT_VERIFYCONTEXT)) {
        BOOL ok = CryptGenRandom(provider, sizeof seed, (BYTE *) &seed);
        CryptReleaseContext(provider, 0);
        if (ok) {
            has_strong_rngseed = TRUE;
            return seed;
        }
    }
    paniclog("sys_random_seed", "CryptoAPI unavailable, falling back");
    return (unsigned long) time(NULL);
}''')
    s = replace_one(s, r"int\nget_known_folder_path\(const KNOWNFOLDERID \*folder_id, char \*path,\s*size_t path_size\)\n\{.*?\n\}", '''int
get_known_folder_path(const KNOWNFOLDERID *folder_id, char *path,
                      size_t path_size)
{
    int folder;
    char result[MAX_PATH];
    if (IsEqualGUID(folder_id, &FOLDERID_Profile))
        folder = CSIDL_PROFILE;
    else if (IsEqualGUID(folder_id, &FOLDERID_LocalAppData))
        folder = CSIDL_LOCAL_APPDATA;
    else if (IsEqualGUID(folder_id, &FOLDERID_ProgramData))
        folder = CSIDL_COMMON_APPDATA;
    else
        return FALSE;
    if (FAILED(SHGetFolderPathA(NULL, folder, NULL,
                                SHGFP_TYPE_CURRENT, result)))
        return FALSE;
    if (strlen(result) >= path_size)
        return FALSE;
    Strcpy(path, result);
    return TRUE;
}''')
    p.write_text(s)
    if header_dir is not None:
        normalize_windows_headers(root, header_dir)

if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit("usage: prepare-nethack-nt.py SOURCE_DIRECTORY [MINGW_INCLUDE_DIRECTORY]")
    try:
        prepare(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv)==3 else None)
    except (OSError, ValueError) as exc:
        sys.exit(str(exc))
