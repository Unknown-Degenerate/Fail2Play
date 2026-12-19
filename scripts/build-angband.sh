#!/bin/sh
# Pin the upstream revision and retain both original and modified source.
set -eu
dest=${1:-"$PWD/.angband"}
mkdir -p "$dest";dest=$(cd "$dest" && pwd)
work=$(mktemp -d);trap 'rm -rf "$work"' EXIT HUP INT TERM
git clone --depth 1 --branch 4.2.5 https://github.com/angband/angband.git "$work/source"
cd "$work/source"
test "$(git rev-parse HEAD)" = 69e24dbb001818d5f902215e7a474d122e12202c
git archive --format=tar.gz --prefix=angband-4.2.5/ HEAD > "$dest/angband-4.2.5-source.tar.gz"
# Relative resource and mutable state paths. The launcher constructs a private
# lib/ with read-only resource aliases and writable saves/scores/user.
for macro in DEFAULT_CONFIG_PATH DEFAULT_LIB_PATH DEFAULT_DATA_PATH; do
    grep -q ", $macro, sizeof(" src/main.c
    sed -i "s/, $macro, sizeof(/, \"lib\/\", sizeof(/" src/main.c
done
git diff > "$dest/fail2play-relative-paths.patch"
git ls-files -z | tar --null -T - -czf "$dest/angband-4.2.5-fail2play-source.tar.gz"
./autogen.sh
LDFLAGS=-static ./configure --with-no-install --enable-curses --disable-x11 --disable-sdl --disable-sdl2
make -j "${F2P_BUILD_JOBS:-2}"
rm -f "$dest/engine-version"
if [ -f angband ]; then exe=angband; else exe=src/angband; fi
install -m 0755 "$exe" "$dest/angband"
if readelf -l "$dest/angband" | grep -q INTERP; then echo "Static build required" >&2; exit 1; fi
mkdir -p "$dest/lib" "$dest/terminfo/x" "$dest/locale"
for dir in gamedata customize help screens fonts tiles sounds icons; do
    if [ -d "lib/$dir" ]; then cp -a "lib/$dir" "$dest/lib/"; else mkdir -p "$dest/lib/$dir"; fi
done
test -s "$dest/lib/gamedata/constants.txt"
for base in /usr/share/terminfo /lib/terminfo /etc/terminfo; do
    if [ -f "$base/x/xterm" ]; then install -m 0644 "$base/x/xterm" "$dest/terminfo/x/xterm"; break; fi
done
test -s "$dest/terminfo/x/xterm"
localedef --no-archive -i C -f UTF-8 "$dest/locale/C.UTF-8"
printf '%s\n' 4.2.5-f2p1 > "$dest/engine-version"
