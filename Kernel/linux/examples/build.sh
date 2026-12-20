#!/bin/sh
# Statische AArch64-Linux-Programme. Weder Sysroot des Zielsystems noch libc nötig.
set -eu
cd "$(dirname "$0")/../.."
if [ -z "${RUSTC:-}" ] && command -v rustup >/dev/null 2>&1; then
    RUSTC=$(rustup which --toolchain nightly-2025-03-01 rustc)
fi
rustc_bin=${RUSTC:-rustc}
asm_bin=${CLANG:-clang}
host=$("$rustc_bin" -vV | sed -n 's/^host: //p')
sysroot=$("$rustc_bin" --print sysroot)
linker=${LLD:-"$sysroot/lib/rustlib/$host/bin/rust-lld"}
src=linux/examples
out=build/linux
mkdir -p "$out"
python3 -B locales/compile.py summe
tmp=$(mktemp -d "$out/objects.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

for name in echo summe/start write; do
    "$asm_bin" -target aarch64-linux-gnu -c "$src/$name.S" -o "$tmp/${name##*/}.o"
done
"$rustc_bin" --edition=2021 --target aarch64-unknown-linux-gnu --crate-type=lib \
    --emit=obj --crate-name summe -C opt-level=2 -C panic=abort -C overflow-checks=off \
    -C relocation-model=static -C codegen-units=1 -C no-vectorize-loops -C no-vectorize-slp \
    -Dwarnings "$src/summe/main.rs" -o "$tmp/summe.o"

link_linux() {
    "$linker" -flavor gnu -m aarch64elf -static --no-dynamic-linker --no-undefined \
        --gc-sections --fatal-warnings -z max-page-size=4096 -z separate-code \
        -z norelro -z noexecstack -e _start -s "$tmp/write.o" "$@"
}
link_linux "$tmp/start.o" "$tmp/summe.o" -o "$out/summe"
link_linux "$tmp/echo.o" -o "$out/echo"
