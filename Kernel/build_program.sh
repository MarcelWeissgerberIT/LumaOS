#!/bin/sh
# Two freestanding Rust binaries at fixed EL0 virtual addresses.
# Neither link permits undefined symbols.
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
mkdir -p build
python3 -B locales/compile.py apps
build_program() {
    folder=$1
    entry=$2
    target=$3
    name=$4
    # Keep the shared desktop image within its fixed 512 KiB mapping.
    # The model loop has a separate image and stays speed-optimized.
    opt=$5
    "$rustc_bin" --edition=2021 --target "$target" --crate-type=lib \
        --emit=obj --crate-name "$name" -C opt-level="$opt" -C panic=abort \
        -C relocation-model=static -C overflow-checks=off -C codegen-units=1 \
        -Dwarnings "$folder/main.rs" -o "build/$folder.o"
    "$asm_bin" -target aarch64-none-elf -c -x assembler -o "build/$folder-entry.o" - <<END
.section .text.start,"ax"
.global _enter
_enter:
    bl $entry
    mov x8, #0
    svc #0
    brk #0
END
    "$linker" -flavor gnu -m aarch64elf -T program.ld -static --no-undefined \
        --no-dynamic-linker --gc-sections --fatal-warnings --oformat=binary \
        -Map="build/$folder.map" "build/$folder-entry.o" "build/$folder.o" -o "build/$folder.bin"
}

build_program apps update aarch64-unknown-none-softfloat apps s
build_program llm generate aarch64-unknown-none model 2
"$asm_bin" -target aarch64-none-elf -c -x assembler -o build/programs.o - <<'END'
.section .apps,"a"
.incbin "build/apps.bin"
.section .llm,"a"
.incbin "build/llm.bin"
.section .weights_en,"a"
.incbin "llm/model-en.bin"
.section .weights_fly,"a"
.incbin "llm/fly-model.bin"
.section .weights_script,"a"
.incbin "llm/script-model.bin"
.section .weights,"a"
.incbin "llm/model.bin"
END
