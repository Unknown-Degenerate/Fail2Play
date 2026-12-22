#!/bin/sh
# Source-build candidate for ReactOS i386; Wine runs only build-time tools.
# A successful build is not proof of ReactOS API compatibility.
set -eu
cd "$(dirname "$0")/.."
[ "$#" -eq 1 ] || { echo "usage: $0 /path/to/nt-engines" >&2; exit 2; }
mkdir -p "$1"
dest=$(cd "$1" && pwd -P)
[ ! -e "$dest/nethack" ] || { echo "Move the previous NetHack distribution aside first: $dest/nethack" >&2; exit 1; }
for tool in curl sha256sum tar python3 make wine i686-w64-mingw32-gcc i686-w64-mingw32-g++ i686-w64-mingw32-ar i686-w64-mingw32-windres; do
    command -v "$tool" >/dev/null 2>&1 || { echo "Missing: $tool" >&2; exit 1; }
done
repo=$(pwd -P)
work=${FAIL2PLAY_NH_BUILD_DIR:-"$HOME/.cache/fail2play/nethack-5.0.0-nt"}
mkdir -p "$work"
work=$(cd "$work" && pwd -P)
cd "$work"
fetch() {
    url=$1 file=$2 digest=$3
    # Discard a cached file that no longer matches
    if [ -f "$file" ] && ! printf '%s  %s\n' "$digest" "$file" | sha256sum -c - >/dev/null 2>&1; then
        echo "Discarding bad cached file: $file" >&2
        rm -f "$file"
    fi
    if [ ! -f "$file" ]; then
        curl --fail --location --retry 2 "$url" -o "$file.part"
        # Verify before it enters the cache
        if ! printf '%s  %s\n' "$digest" "$file.part" | sha256sum -c -; then
            rm -f "$file.part"
            echo "Hash mismatch for download: $url" >&2
            exit 1
        fi
        mv "$file.part" "$file"
    fi
}
fetch 'https://www.nethack.org/download/5.0.0/nethack-500-src.tgz' nethack-500-src.tgz 2959b7886aac76185b90aea0c9f80d14343f604de0ae96b3dd2a760f7ab3bde9
fetch 'https://www.lua.org/ftp/lua-5.4.8.tar.gz' lua-5.4.8.tar.gz 4f18ddae154e793e46eeab727c59ef1c0c0c2b744e7b94219710d76f530629ae
# Use a clean build directory; preserve any prior attempt/log for diagnosis.
build=$(mktemp -d "$work/build.XXXXXX")
tar -xzf nethack-500-src.tgz -C "$build"
src="$build/NetHack-5.0.0"
[ -f "$src/sys/windows/GNUmakefile" ] || { echo "Unexpected release archive layout: $build" >&2; exit 1; }
mkdir -p "$src/lib"
tar -xzf lua-5.4.8.tar.gz -C "$src/lib"
# Debian/Ubuntu MinGW includes use lower-case names; the upstream Windows
# source includes several SDK headers with Windows-style capitalization.
headers=${FAIL2PLAY_MINGW_INCLUDE:-/usr/i686-w64-mingw32/include}
[ -d "$headers" ] || { echo "Set FAIL2PLAY_MINGW_INCLUDE to the target SDK include directory." >&2; exit 1; }
python3 "$repo/ports/prepare-nethack-nt.py" "$src" "$headers"
printf 'Compiling NetHack 5.0.0 in %s\n' "$src"
# Keep the Wine prefix isolated from the user's normal Wine applications.
export WINEPREFIX="${FAIL2PLAY_NH_WINEPREFIX:-$work/wine32}"
export WINEARCH=win32
# Explicit compiler names keep the host gcc from producing ELF objects.
if ! make -C "$src/src" -j1 binary MSYSTEM=MINGW32 DEBUGINFO=N \
    INTERNET_AVAILABLE=N GIT_AVAILABLE=N SKIP_NETHACKW=Y USE_LUADLL=N SOUND_LIBRARIES= \
    'cc=i686-w64-mingw32-gcc -c' 'cxx=i686-w64-mingw32-g++ -c' \
    ld=i686-w64-mingw32-gcc 'rc=i686-w64-mingw32-windres --target=pe-i386' \
    AR=i686-w64-mingw32-ar 'LDFLAGS=-s -Wl,--subsystem,console:5.02' \
    >"$build/build.log" 2>&1; then
    tail -40 "$build/build.log" >&2
    printf 'NetHack candidate build failed; full log: %s/build.log\n' "$build" >&2
    exit 1
fi
[ -f "$src/binary/NetHack.exe" ] && [ -f "$src/binary/nhdat500" ] || {
    echo "Incomplete NetHack distribution; inspect $build/build.log" >&2; exit 1;
}
# Retain source license, templates, data archive and release notes.
cp -a "$src/binary" "$dest/nethack"
echo "Staged NetHack 5.0.0 candidate in $dest/nethack; verify --version and gameplay on ReactOS."
