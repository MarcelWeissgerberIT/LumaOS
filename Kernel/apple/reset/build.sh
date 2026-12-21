#!/bin/sh
# A separate QEMU-only fixture. The Apple image never imports this code.
set -eu
cd "$(dirname "$0")"
if [ -z "${RUSTC:-}" ] && command -v rustup >/dev/null 2>&1; then
    RUSTC=$(rustup which --toolchain nightly-2025-03-01 rustc)
fi
compiler=${RUSTC:-rustc}
host=$("$compiler" -vV | sed -n 's/^host: //p')
root=$("$compiler" --print sysroot)
linker=${LLD:-"$root/lib/rustlib/$host/bin/rust-lld"}
out=../../build/apple
mkdir -p "$out"
"$compiler" --edition=2021 --target aarch64-unknown-none-softfloat --crate-type=lib \
    --emit=obj --crate-name reset -C opt-level=s -C panic=abort -C relocation-model=static \
    -C overflow-checks=off -C codegen-units=1 -Dwarnings rom.rs -o "$out/reset.o"
"$linker" -flavor gnu -m aarch64elf -T rom.ld -static --no-undefined --no-dynamic-linker \
    --gc-sections --fatal-warnings --oformat=binary "$out/reset.o" -o "$out/reset.bin"
