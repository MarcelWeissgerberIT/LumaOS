#!/bin/sh
# Referenz unter AArch64-Linux. Optional das Verzeichnis mit beiden ELFs angeben.
set -eu
if [ "$(uname -sm)" != 'Linux aarch64' ]; then
    echo 'Dieser Referenztest benötigt ein AArch64-Linux.' >&2
    exit 1
fi
cd "${1:-build/linux}"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
n=0
probe() {
    expected=$1
    printf '%b' "$2" > "$tmp/expected-out"
    printf '%b' "$3" > "$tmp/expected-err"
    shift 3
    rc=0
    "$@" > "$tmp/out" 2> "$tmp/err" || rc=$?
    n=$((n+1))
    printf 'Test %d   %s   Exit %d\n' "$n" "$*" "$rc"
    test "$rc" = "$expected"
    cmp "$tmp/expected-out" "$tmp/out"
    cmp "$tmp/expected-err" "$tmp/err"
}
usage='summe erwartet Dezimalzahlen ohne Vorzeichen\n'
over='Summe oder Zahl zu gross fuer u64\n'
probe 0 '42\n' '' ./summe 17 25
probe 0 '0\n' '' ./summe 0
probe 0 '12\n' '' ./summe 0002 0000 5 5
probe 0 '18446744073709551615\n' '' ./summe 18446744073709551614 1
probe 0 '18446744073709551615\n' '' ./summe 18446744073709551615
probe 2 '' "$usage" ./summe
probe 2 '' "$usage" ./summe 4 foo
probe 2 '' "$usage" ./summe -1
probe 2 '' "$usage" ./summe ''
probe 3 '' "$over" ./summe 18446744073709551616
probe 3 '' "$over" ./summe 18446744073709551615 1
probe 3 '' "$over" ./summe 20000000000000000000
probe 0 '' '' ./echo
probe 0 'Alpha\nBeta\n' '' ./echo Alpha Beta
probe 0 'Hallo Luma\n\nGrüße\n' '' ./echo 'Hallo Luma' '' 'Grüße'
rc=0
./summe 1 >&- || rc=$?
test "$rc" = 4
rc=0
./echo 1 >&- || rc=$?
test "$rc" = 4
echo "LINUX ABI REFERENCE PASS    $n comparisons and 2 closed output checks"
