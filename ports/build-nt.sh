#!/bin/sh
# Build candidate PE executables, not a verified or deployable NT port.
set -eu
cd "$(dirname "$0")/.."
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C target-feature=+crt-static"
case ${1:-gnu} in
    c32-gnu|c32-gnullvm)
        flavor=${1#c32-}
        case "$flavor" in gnu) cc=i686-w64-mingw32-gcc;; gnullvm) cc=i686-w64-mingw32-clang;; esac
        command -v "$cc" >/dev/null
        make -C ports/serenity BUILD="build/i686-$flavor" EXEEXT=.exe CC="$cc" \
            LDFLAGS="-static -Wl,--subsystem,console:5.02" all
        ;;
    gnu)
        for arch in i686 x86_64; do
            command -v "$arch-w64-mingw32-gcc" >/dev/null
            cargo build --locked --release --target "$arch-pc-windows-gnu"
            make -C ports/serenity BUILD="build/$arch-gnu" EXEEXT=.exe CC="$arch-w64-mingw32-gcc" \
                LDFLAGS="-static -Wl,--subsystem,console:5.02" all
        done
        ;;
    gnullvm)
        command -v llvm-ar >/dev/null
        command -v i686-w64-mingw32-clang >/dev/null
        command -v x86_64-w64-mingw32-clang >/dev/null
        export CC_i686_pc_windows_gnullvm=i686-w64-mingw32-clang
        export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
        export AR_i686_pc_windows_gnullvm=llvm-ar AR_x86_64_pc_windows_gnullvm=llvm-ar
        export CARGO_TARGET_I686_PC_WINDOWS_GNULLVM_LINKER=i686-w64-mingw32-clang
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
        for arch in i686 x86_64; do
            cargo build --locked --release --target "$arch-pc-windows-gnullvm"
            make -C ports/serenity BUILD="build/$arch-gnullvm" EXEEXT=.exe CC="$arch-w64-mingw32-clang" \
                LDFLAGS="-static -Wl,--subsystem,console:5.02" all
        done
        ;;
    *) echo "usage: $0 [c32-gnu|c32-gnullvm|gnu|gnullvm]" >&2; exit 2;;
esac
