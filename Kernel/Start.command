#!/bin/sh
# Gemeinsames Laufwerk mit dem Desktop. Der Agent startet in der seriellen Konsole.
set -eu
cd "$(dirname "$0")"
exec python3 -B ./launch.py "$@"
