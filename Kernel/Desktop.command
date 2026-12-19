#!/bin/sh
# Desktop unter QEMU. Das lokale Datenverzeichnis bleibt zwischen Starts erhalten.
set -eu
cd "$(dirname "$0")"
exec python3 -B ./desktop.py "$@"
