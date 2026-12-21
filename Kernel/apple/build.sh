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
mkdir -p ../build/apple
python3 -B ../locales/compile.py apple --apple-language "${LUMA_LANG:-en}"
out=../build/apple
python3 -B ../../Desktop/mark.py --boot "$out/mark.raw"
"${CLANG:-clang}" -target aarch64-none-elf -c entry.S -o "$out/entry.o"
"$compiler" --edition=2021 --target aarch64-unknown-none-softfloat --crate-type=lib \
    --emit=obj --crate-name apple -C opt-level=s -C panic=abort -C relocation-model=static \
    -C overflow-checks=off -C codegen-units=1 \
    -Dwarnings main.rs -o "$out/apple.o"
"$linker" -flavor gnu -m aarch64elf -T image.ld -static --no-undefined --no-dynamic-linker \
    -z max-page-size=16384 --gc-sections --fatal-warnings --emit-relocs \
    "$out/entry.o" "$out/apple.o" -o "$out/apple.elf"
python3 -B pack.py "$out/apple.elf" "$out/LumaOS.macho"
