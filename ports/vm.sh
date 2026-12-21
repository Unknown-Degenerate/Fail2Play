#!/bin/sh
# Isolated VM lab. No host directories shared, no guest networking.
set -eu
umask 077
VM_DIR=${FAIL2PLAY_VM_DIR:-"$HOME/.local/share/fail2play-vms"}
mkdir -p "$VM_DIR"
cd "$VM_DIR"
VM_DIR=$(pwd -P)
ROS_ARCHIVE=reactos-bootcd-0.4.17-dev-1481-g93a28d6-x86-gcc-lin-dbg.7z
LNT_TAG=nt10.0-043-2555-g8e478a22a1e
LNT_ARCHIVE=LiberNT-img-clang-amd64-Debug-target0xA00-8e478a22a1e.zip
fetch() {
    url=$1 file=$2
    if [ ! -f "$file" ]; then
        curl --fail --location --retry 3 --proto '=https' -o "$file.part" "$url"
        mv "$file.part" "$file"
    fi
}
prepare_ros() {
    fetch "https://iso.reactos.org/bootcd/$ROS_ARCHIVE" "$ROS_ARCHIVE"
    if [ ! -f reactos.iso ]; then
        tmp=$(mktemp -d "$VM_DIR/extract.XXXXXX")
        trap 'rm -rf "$tmp"' EXIT HUP INT TERM
        if command -v 7zz >/dev/null 2>&1; then extractor=7zz; else extractor=7z; fi
        "$extractor" x -o"$tmp" "$ROS_ARCHIVE"
        iso=$(find "$tmp" -type f -iname '*.iso' -print)
        [ -f "$iso" ] || { echo 'Expected one ReactOS installation ISO' >&2; exit 1; }
        mv "$iso" reactos.iso
        rm -rf "$tmp"
        trap - EXIT HUP INT TERM
    fi
    if [ ! -f reactos.qcow2 ]; then qemu-img create -f qcow2 reactos.qcow2 12G; fi
    sha256sum "$ROS_ARCHIVE" reactos.iso > reactos.sha256
}
prepare_lnt() {
    fetch "https://github.com/LiberNT/LiberNT/releases/download/$LNT_TAG/$LNT_ARCHIVE" "$LNT_ARCHIVE"
    if [ ! -f libernt.qcow2 ]; then
        tmp=$(mktemp -d "$VM_DIR/extract.XXXXXX")
        trap 'rm -rf "$tmp"' EXIT HUP INT TERM
        unzip -q "$LNT_ARCHIVE" -d "$tmp"
        img=$(find "$tmp" -type f -iname '*.img' -print)
        [ -f "$img" ] || { echo 'Expected one LiberNT disk image' >&2; exit 1; }
        qemu-img convert -f raw -O qcow2 "$img" libernt.qcow2.part
        mv libernt.qcow2.part libernt.qcow2
        rm -rf "$tmp"
        trap - EXIT HUP INT TERM
    fi
    sha256sum "$LNT_ARCHIVE" > libernt.sha256
}
accel=tcg
if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then accel=kvm; fi
case ${1:-help} in
    prepare) prepare_ros; prepare_lnt;;
    prepare-reactos) prepare_ros;;
    prepare-libernt) prepare_lnt;;
    install-reactos)
        [ -f reactos.iso ] && [ -f reactos.qcow2 ]
        exec qemu-system-x86_64 -machine pc -accel "$accel" -m 1024 -smp 1 -vga std -nic none \
            -drive file=reactos.qcow2,format=qcow2,if=ide -cdrom reactos.iso -boot order=c,once=d \
            -serial file:reactos-serial.log
        ;;
    reactos)
        [ -f reactos.qcow2 ]
        set --
        if [ -f tools.iso ]; then set -- -cdrom tools.iso; fi
        exec qemu-system-x86_64 -machine pc -accel "$accel" -m 1024 -smp 1 -vga std -nic none \
            -drive file=reactos.qcow2,format=qcow2,if=ide -boot order=c -serial file:reactos-serial.log "$@"
        ;;
    libernt)
        [ -f libernt.qcow2 ]
        set --
        if [ -f tools.iso ]; then set -- -cdrom tools.iso; fi
        exec qemu-system-x86_64 -machine pc -accel "$accel" -m 4096 -smp 2 -vga std -nic none \
            -drive file=libernt.qcow2,format=qcow2,if=ide -boot order=c -serial file:libernt-serial.log "$@"
        ;;
    *) echo "usage: $0 {prepare|prepare-reactos|prepare-libernt|install-reactos|reactos|libernt}"; exit 2;;
esac
