#!/bin/sh
# Put candidate binaries on a read-only virtual CD for guest testing.
set -eu
cd "$(dirname "$0")/.."
flavor=${1:-gnu}
case "$flavor" in gnu|gnullvm) ;; *) exit 2;; esac
vm_dir=${FAIL2PLAY_VM_DIR:-"$HOME/.local/share/fail2play-vms"}
mkdir -p "$vm_dir"
vm_dir=$(cd "$vm_dir" && pwd -P)
tmp=$(mktemp -d "$vm_dir/tools.XXXXXX")
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
mkdir "$tmp/files"
for pair in i686:32 x86_64:64; do
    arch=${pair%:*}; bits=${pair#*:}
    cp "target/$arch-pc-windows-$flavor/release/fail2play.exe" "$tmp/files/rust$bits.exe"
    cp "ports/serenity/build/$arch-$flavor/fail2play.exe" "$tmp/files/c$bits.exe"
done
xorriso -as mkisofs -J -R -V FAIL2PLAY_PORTS -o "$tmp/tools.iso" "$tmp/files"
mv "$tmp/tools.iso" "$vm_dir/tools.iso"
printf 'Created %s/tools.iso\n' "$vm_dir"
