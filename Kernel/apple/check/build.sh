#!/bin/sh
# Host utility only. The freestanding kernel has its own toolchain.
set -eu
cd "$(dirname "$0")"
out=../../build/check
mkdir -p "$out"
compiler=${HOST_RUSTC:-rustc}
case "${1:-}" in
    ""|--universal) ;;
    *) echo "usage: sh apple/check/build.sh [--universal]" >&2; exit 2 ;;
esac
"$compiler" --edition=2021 -Dwarnings --test main.rs -o "$out/check-tests"
"$out/check-tests"
compile() {
    dest=$1
    shift
    # Omit the linker debug map, which would contain local toolchain paths.
    "$compiler" --edition=2021 -Dwarnings -C opt-level=s -C panic=abort -C link-arg=-Wl,-S \
        --crate-name luma_check "$@" main.rs -o "$out/$dest"
}
if [ "${1:-}" = --universal ]; then
    export MACOSX_DEPLOYMENT_TARGET=11.0
    compile arm64 --target aarch64-apple-darwin
    if [ -n "${INTEL_SYSROOT:-}" ]; then
        compile intel --target x86_64-apple-darwin --sysroot "$INTEL_SYSROOT"
    else
        compile intel --target x86_64-apple-darwin
    fi
    /usr/bin/lipo -create "$out/arm64" "$out/intel" -output "$out/LumaCheck"
    /usr/bin/codesign --force --sign - --timestamp=none --identifier org.lumaos.check "$out/LumaCheck"
    /usr/bin/codesign --verify --strict --all-architectures "$out/LumaCheck"
else
    compile LumaCheck
fi
"$out/LumaCheck" --help
