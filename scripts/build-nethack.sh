#!/bin/sh
# Build the official engine with restricted system features and keypad aliases.
set -eu
script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
version=3.6.7
sha=98cf67df6debf9668a61745aa84c09bcab362e5d33f5b944ec5155d44d2aacb2
dest=${1:-"$PWD/.nethack"}
mkdir -p "$dest"
dest=$(cd "$dest" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
archive="$work/nethack-367-src.tgz"
if [ -n "${NETHACK_SOURCE_ARCHIVE:-}" ]; then
    cp "$NETHACK_SOURCE_ARCHIVE" "$archive"
else
    curl --fail --location --proto '=https' --retry 3 \
        https://www.nethack.org/download/3.6.7/nethack-367-src.tgz -o "$archive"
fi
printf '%s  %s\n' "$sha" "$archive" | sha256sum -c -
tar -xzf "$archive" -C "$work"
cd "$work/NetHack-$version"
patch -p1 < "$script_dir/nethack-keypad.patch"
# Disable external compression, shell, job suspension and crash helpers.
# Keep standard internal save-file compression and normal tty gameplay.
sed -i '/^#define SUSPEND /d' include/unixconf.h
sed -i '/^#define COMPRESS /d; /^#define COMPRESS_EXTENSION /d' include/config.h
sed -i '1i /* Fail2Play integration 2026-12-18: disable external compression. */' include/config.h
sed -i '1i /* Fail2Play integration 2026-12-18: disable process suspension. */' include/unixconf.h
cp sys/unix/hints/linux-minimal sys/unix/hints/fail2play
sed -i 's@^CFLAGS=.*@CFLAGS=-O2 -I../include -DNOTPARMDECL -DDLB -DNOSHELL -DNOMAIL -DSECURE@' sys/unix/hints/fail2play
printf '\nLFLAGS=-static\nYACC=bison -y\nLEX=flex\n' >> sys/unix/hints/fail2play
printf '\n# Fail2Play integration 2026-12-18: static tty, no shell or mail.\n' >> sys/unix/hints/fail2play
# Complete corresponding modified source; preserve all upstream notices.
tar -czf "$dest/nethack-367-fail2play-source.tgz" -C "$work" "NetHack-$version"
(cd sys/unix && sh setup.sh hints/fail2play)
make -j "${NETHACK_BUILD_JOBS:-2}" nethack
make YACC="bison -y" LEX=flex data engrave bogusmon epitaph rumors oracles options quest.dat dungeon spec_levs dlb
# Build artifacts are static and non-setuid; per-session state is created by Rust.
rm -f "$dest/keypad-version"
install -m 0755 src/nethack "$dest/nethack"
for file in nhdat license symbols; do install -m 0644 "dat/$file" "$dest/$file"; done
mkdir -p "$dest/terminfo/x"
for base in /usr/share/terminfo /lib/terminfo /etc/terminfo; do
    if [ -f "$base/x/xterm" ]; then
        install -m 0644 "$base/x/xterm" "$dest/terminfo/x/xterm"
        break
    fi
done
test -s "$dest/terminfo/x/xterm"
# Corresponding source, including the build modifications, accompanies any binary.
install -m 0644 "$archive" "$dest/nethack-367-src.tgz"
printf '%s\n' 'fail2play-keypad-v1' > "$dest/keypad-version"
# Include dependency notices in redistributable installations where available.
for pkg in libc6-dev libncurses-dev ncurses-base; do
    if [ -f "/usr/share/doc/$pkg/copyright" ]; then
        install -m 0644 "/usr/share/doc/$pkg/copyright" "$dest/$pkg.copyright"
    fi
done
