#!/bin/sh
# Startet ausschließlich eine virtuelle Maschine ohne Netzwerkkarte oder Datenträger.
set -eu
cd "$(dirname "$0")"
if [ -n "${QEMU:-}" ]; then
    emulator="$QEMU"
elif command -v qemu-system-aarch64 >/dev/null 2>&1; then
    emulator=qemu-system-aarch64
else
    echo "Für den Test wird qemu-system-aarch64 benötigt. Hinweise in README.md."
    exit 1
fi
if [ ! -f build/kernel.elf ]; then
    sh build.sh
fi
printf '%s\n' 'Emulator mit Strg+C beenden.'
exec "$emulator" -machine virt,gic-version=2 -accel tcg,thread=multi -cpu cortex-a72 -m 8192 -smp 4 -nographic \
    -nodefaults -serial stdio -monitor none -nic none -kernel build/kernel.elf
