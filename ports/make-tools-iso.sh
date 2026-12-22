#!/bin/sh
# Put candidate binaries on a read-only virtual CD for guest testing.
set -eu
cd "$(dirname "$0")/.."
flavor=${1:-c32-gnu}
case "$flavor" in
    c32-gnu|c32-gnullvm) c_only=1; flavor=${flavor#c32-};;
    gnu|gnullvm) c_only=0;;
    *) echo "usage: $0 [c32-gnu|c32-gnullvm|gnu|gnullvm]" >&2; exit 2;;
esac
if ! command -v xorriso >/dev/null 2>&1; then
    echo 'Missing xorriso; install it before creating the tools ISO.' >&2
    exit 1
fi
if [ "$c_only" = 1 ] && [ ! -f "ports/serenity/build/i686-$flavor/fail2play.exe" ]; then
    printf 'Missing C executable; run ./ports/build-nt.sh c32-%s first.\n' "$flavor" >&2
    exit 1
fi
vm_dir=${FAIL2PLAY_VM_DIR:-"$HOME/.local/share/fail2play-vms"}
mkdir -p "$vm_dir"
vm_dir=$(cd "$vm_dir" && pwd -P)
tmp=$(mktemp -d "$vm_dir/tools.XXXXXX")
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
mkdir "$tmp/files"
if [ "$c_only" = 1 ]; then
    cp "ports/serenity/build/i686-$flavor/fail2play.exe" "$tmp/files/c32.exe"
else
for pair in i686:32 x86_64:64; do
    arch=${pair%:*}; bits=${pair#*:}
    cp "target/$arch-pc-windows-$flavor/release/fail2play.exe" "$tmp/files/rust$bits.exe"
    cp "ports/serenity/build/$arch-$flavor/fail2play.exe" "$tmp/files/c$bits.exe"
done
fi
# Optional, explicitly supplied upstream engine distributions. The guest must
# copy them to a writable installation directory before play.
if [ -n "${FAIL2PLAY_NT_ENGINES_DIR:-}" ]; then
    python3 ports/stage-nt-engines.py "$FAIL2PLAY_NT_ENGINES_DIR" "$tmp/files/engines"
fi
xorriso -as mkisofs -J -R -V FAIL2PLAY_PORTS -o "$tmp/tools.iso" "$tmp/files"
mv "$tmp/tools.iso" "$vm_dir/tools.iso"
printf 'Created %s/tools.iso\n' "$vm_dir"
