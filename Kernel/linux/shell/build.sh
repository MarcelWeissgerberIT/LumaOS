#!/bin/sh
# Eigenständiges ELF und zugehöriger Fingerabdruck für das Sitzungsprofil.
set -eu
cd "$(dirname "$0")/../.."
if [ -z "${RUSTC:-}" ] && command -v rustup >/dev/null 2>&1; then
    RUSTC=$(rustup which --toolchain nightly-2025-03-01 rustc)
fi
compiler=${RUSTC:-rustc}
host=$("$compiler" -vV | sed -n 's/^host: //p')
root=$("$compiler" --print sysroot)
linker=${LLD:-"$root/lib/rustlib/$host/bin/rust-lld"}
mkdir -p build/linux
python3 -B locales/compile.py shell
tmp=$(mktemp -d build/linux/lsh.XXXXXXXX)
trap 'rm -rf "$tmp"' EXIT
"$compiler" --edition=2021 --target aarch64-unknown-none-softfloat --crate-type=lib \
    --emit=obj --crate-name lsh -C opt-level=2 -C panic=abort -C relocation-model=static \
    -C overflow-checks=off -C codegen-units=1 -Dwarnings linux/shell/main.rs -o "$tmp/lsh.o"
"${CLANG:-clang}" -target aarch64-none-elf -c linux/shell/start.S -o "$tmp/start.o"
"$linker" -flavor gnu -m aarch64elf -static --no-undefined --no-dynamic-linker \
    -z max-page-size=4096 -z separate-code -z noexecstack -z norelro \
    --gc-sections --fatal-warnings --strip-all "$tmp/start.o" "$tmp/lsh.o" -o "$tmp/lsh"
python3 -B - "$tmp" <<'PY'
import hashlib
from pathlib import Path
import sys
tmp = Path(sys.argv[1])
data = (tmp / 'lsh').read_bytes()
digest = ''.join(f'\\x{x:02x}' for x in hashlib.sha256(data).digest())
(tmp / 'lsh_hash.rs').write_text(
    f'pub(super) const SIZE: u64 = {len(data)};\n'
    f'pub(super) fn digest() -> u64 {{ b"{digest}" as *const _ as u64 }}\n',
    encoding='ascii')
PY
mv "$tmp/lsh" build/linux/lsh
mv "$tmp/lsh_hash.rs" build/linux/lsh_hash.rs
