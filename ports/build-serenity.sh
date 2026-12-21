#!/bin/sh
# Build and stage the C candidate using an installed x86_64 SerenityOS GNU SDK.
set -eu
if [ "$#" -ne 1 ]; then
    echo "usage: $0 /path/to/serenity" >&2
    exit 2
fi
serenity=$(cd "$1" && pwd -P)
cd "$(dirname "$0")/.."
cc="$serenity/Toolchain/Local/x86_64/bin/x86_64-pc-serenity-gcc"
root="$serenity/Build/x86_64/Root"
if [ ! -x "$cc" ] || [ ! -d "$root/usr/include" ]; then
    echo "Build the GNU x86_64 Serenity SDK first: Meta/serenity.sh install x86_64 GNU" >&2
    exit 1
fi
case $("$cc" -dumpmachine) in x86_64-*-serenity*) ;; *) echo "Not a SerenityOS compiler" >&2; exit 1;; esac
make -B -C ports/serenity BUILD=build/serenity CC="\"$cc\" --sysroot=\"$root\"" all
install -Dm755 ports/serenity/build/serenity/fail2play "$root/usr/local/bin/fail2play"
printf 'Staged %s/usr/local/bin/fail2play\nRebuild/boot the Serenity image with Meta/serenity.sh run x86_64 GNU.\n' "$root"
