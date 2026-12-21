#!/bin/sh
# Keine Zielbibliotheken. Getestet mit rustc nightly-2025-03-01.
set -eu
cd "$(dirname "$0")"
if [ -z "${RUSTC:-}" ] && command -v rustup >/dev/null 2>&1; then
    RUSTC=$(rustup which --toolchain nightly-2025-03-01 rustc)
fi
rustc_bin=${RUSTC:-rustc}
asm_bin=${CLANG:-clang}
host=$("$rustc_bin" -vV | sed -n 's/^host: //p')
sysroot=$("$rustc_bin" --print sysroot)
linker=${LLD:-"$sysroot/lib/rustlib/$host/bin/rust-lld"}
sh linux/shell/build.sh
sh build_program.sh
mkdir -p build
python3 -B locales/compile.py kernel
cd build
for source in virt cpu user; do
    "$asm_bin" -target aarch64-none-elf -c -x assembler "../$source.S" -o "$source.o"
done
# Optional reference build for measuring the same replay on one CPU.
set --
if [ "${LUMADB_SERIAL:-0}" = 1 ]; then set -- --cfg db_serial; fi
if [ "${LUMADB_LINEAR:-0}" = 1 ]; then set -- "$@" --cfg db_linear; fi
if [ "${LUMADB_BENCH:-0}" = 1 ]; then set -- "$@" --cfg db_bench; fi
"$rustc_bin" "$@" --edition=2021 --target aarch64-unknown-none-softfloat --crate-type=lib \
    --emit=obj --crate-name kernel -C opt-level=2 -C panic=abort -C relocation-model=static \
    -C overflow-checks=off -C codegen-units=1 -Dwarnings ../kernel.rs -o kernel.o
"$linker" -flavor gnu -m aarch64elf -T ../virt.ld -static --no-undefined --no-dynamic-linker \
    -z max-page-size=4096 --gc-sections --fatal-warnings --trace -Map=kernel.map \
    virt.o cpu.o user.o kernel.o programs.o -o kernel.elf > objects.txt
cat objects.txt

# A source launch can use the same usable display size as the Finder app.
# Cross-only toolchains without a host standard library remain supported.
if [ "$host" = aarch64-apple-darwin ]; then
    native=${HOST_RUSTC:-$rustc_bin}
    if [ -d "$("$native" --print target-libdir)" ]; then
        "$native" --edition=2021 -Dwarnings -C opt-level=s ../macos/viewport.rs -o viewport
    fi
fi
