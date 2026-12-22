#!/bin/sh
# Build the actual upstream native ports (not substitutes), using the existing
# Serenity checkout and its package manager/build environment.
set -eu
[ "$#" -eq 1 ] || { echo "usage: $0 /path/to/serenity" >&2; exit 2; }
serenity=$(cd "$1" && pwd -P)
[ -d "$serenity/Build/x86_64/Root" ] || {
    echo 'Build the x86_64 GNU Serenity OS/SDK first.' >&2; exit 1;
}
export SERENITY_SOURCE_DIR="$serenity" SERENITY_ARCH=x86_64 SERENITY_TOOLCHAIN=GNU
for port in nethack brogue angband; do
    [ -x "$serenity/Ports/$port/package.sh" ] || {
        printf 'Missing upstream Serenity port: Ports/%s/package.sh\n' "$port" >&2
        exit 1
    }
done
for port in nethack brogue angband; do
    printf 'Building native Serenity port: %s\n' "$port"
    (cd "$serenity/Ports/$port" && ./package.sh)
done
printf '%s\n' 'Native ports staged. Rebuild/boot the Serenity image.'
