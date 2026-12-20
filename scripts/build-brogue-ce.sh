#!/bin/sh
# Reproducible upstream revision; no graphical/server frontend.
set -eu
dest=${1:-"$PWD/.brogue-ce"}
mkdir -p "$dest"; dest=$(cd "$dest" && pwd)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT HUP INT TERM
git clone --depth 1 --branch v1.14.1 https://github.com/BrogueCE/BrogueCE.git "$work/source"
cd "$work/source"
test "$(git rev-parse HEAD)" = 516bf818c6d9a624d2774fbd5f4ba74ddb1045a1
git archive --format=tar.gz --prefix=BrogueCE-1.14.1/ HEAD > "$dest/BrogueCE-1.14.1-source.tar.gz"
make -j "${F2P_BUILD_JOBS:-2}" TERMINAL=YES GRAPHICS=NO WEBBROGUE=NO RELEASE=YES LDLIBS="-static -ltinfo"
rm -f "$dest/engine-version"
cp -a bin/. "$dest/"
chmod 0755 "$dest/brogue"
# Reject dynamically linked engines: the sandbox deliberately has no loader.
if readelf -l "$dest/brogue" | grep -q INTERP; then echo "Static build required" >&2; exit 1; fi
install -m 0644 LICENSE.txt "$dest/LICENSE.txt"
mkdir -p "$dest/terminfo/x"
for base in /usr/share/terminfo /lib/terminfo /etc/terminfo; do
    if [ -f "$base/x/xterm" ]; then install -m 0644 "$base/x/xterm" "$dest/terminfo/x/xterm"; break; fi
done
test -s "$dest/terminfo/x/xterm"
printf '%s\n' 1.14.1-f2p1 > "$dest/engine-version"
