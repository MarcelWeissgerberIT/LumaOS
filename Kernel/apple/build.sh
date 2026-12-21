#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -z "${RUSTC:-}" ] && command -v rustup >/dev/null 2>&1; then
    RUSTC=$(rustup which --toolchain nightly-2025-03-01 rustc)
fi
compiler=${RUSTC:-rustc}
host=$("$compiler" -vV | sed -n 's/^host: //p')
root=$("$compiler" --print sysroot)
linker=${LLD:-"$root/lib/rustlib/$host/bin/rust-lld"}
out=../build/apple
mkdir -p "$out"

# The host tool uses the Rust standard library, independently of the
# freestanding kernel compiler. Keep local debug paths out of macOS builds.
host_compiler=${HOST_RUSTC:-rustc}
if [ -z "${HOST_RUSTC:-}" ] && ! command -v rustc >/dev/null 2>&1; then
    host_compiler=$compiler
fi
host_flags=
if [ "$(uname -s)" = Darwin ]; then host_flags="-C link-arg=-Wl,-S"; fi
"$host_compiler" --edition=2021 -Dwarnings -C opt-level=s $host_flags \
    --crate-name luma_pack pack.rs -o "$out/LumaPack"

build_program() {
    "$compiler" --edition=2021 --target aarch64-unknown-none-softfloat --crate-type=lib \
        --emit=obj --crate-name "$1" -C opt-level=s -C panic=abort -C relocation-model=static \
        -C overflow-checks=off -C codegen-units=1 -Dwarnings "$1.rs" -o "$out/$1.o"
    "$linker" -flavor gnu -m aarch64elf -T init.ld -static --no-undefined --no-dynamic-linker \
        --gc-sections --fatal-warnings --oformat=binary "$out/$1.o" -o "$out/$1.bin"
    "$out/LumaPack" --embed "$out/$1.bin" "$out/$2.inc"
}

python3 -B ../locales/compile.py apple --apple-language "${LUMA_LANG:-en}"
python3 -B ../../Desktop/mark.py --boot "$out/mark.raw"
case "$*" in
    "") name=apple; target=LumaOS; flags=; disk=0 ;;
    --system)
        name=system; target=LumaSystem; flags="--cfg system_image"; disk=1
        build_program init embedded
        build_program home home
        ;;
    *) echo 'Usage: sh apple/build.sh [--system]' >&2; exit 2 ;;
esac
"${CLANG:-clang}" -target aarch64-none-elf -c entry.S -o "$out/entry.o"
"$compiler" --edition=2021 --target aarch64-unknown-none-softfloat --crate-type=lib \
    --emit=obj --crate-name apple -C opt-level=s -C panic=abort -C relocation-model=static \
    -C overflow-checks=off -C codegen-units=1 \
    -Dwarnings $flags main.rs -o "$out/$name.o"
"$linker" -flavor gnu -m aarch64elf --defsym=SYSTEM_IMAGE=$disk -T image.ld -static --no-undefined --no-dynamic-linker \
    -z max-page-size=16384 --gc-sections --fatal-warnings --emit-relocs \
    "$out/entry.o" "$out/$name.o" -o "$out/$name.elf"
"$out/LumaPack" "$out/$name.elf" "$out/$target.macho"
"$out/LumaPack" --inspect "$out/$target.macho"
