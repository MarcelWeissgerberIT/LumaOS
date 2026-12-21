"""Verify the LumaDB worker barrier, corruption handling and guest timing."""
import argparse
from contextlib import contextmanager
from functools import partial
from pathlib import Path
import re
import secrets
from statistics import median
import tempfile
from unittest.mock import patch

import boot
from test_fly import guest, ask
from test_lumadb import RECORDS, SECTOR, lines
from test_system import require
from test_vault import digest


def measure(u, n, expected):
    reply = ask(u, 'db stats', f'Keys {n}', f'Records {n}/')
    m = re.search(r'Replay (\d+) us / CPU (\d+)', reply)
    require(m and int(m[2]) == expected, reply)
    for i in [0, n // 2, n - 1]:
        lines(u, f'get k{i}', f'k{i} = v{i}')
    return int(m[1])


def submit(u, start, end):
    for pos in range(start, end, 16):
        lines(u, 'begin', 'Transaction open.')
        for i in range(pos, min(end, pos + 16)):
            ask(u, f'db put k{i} v{i}', 'Staged.')
        lines(u, 'commit', 'Done.')


def replay(disk, password, serial):
    @contextmanager
    def run(kernel=None):
        target = partial(boot.machine, kernel=kernel) if kernel else boot.machine
        with patch.object(boot, 'machine', target), guest(disk, password) as u:
            yield u

    with run() as u:
        submit(u, 0, 31)
        lines(u, 'compact', 'Compacted.')
        measure(u, 31, 1)
        submit(u, 31, 32)
        lines(u, 'compact', 'Compacted.')
        measure(u, 32, 4)
        submit(u, 32, 33)
    with run() as u:
        measure(u, 33, 4)
        for _ in range(2):
            lines(u, 'compact', 'Compacted.')
            measure(u, 33, 4)
        submit(u, 33, 513)

    before = digest(disk)
    parallel_us, serial_us = [], []
    for _ in range(5 if serial else 1):
        with run() as u:
            parallel_us.append(measure(u, 513, 4))
        if serial:
            with run(serial) as u:
                serial_us.append(measure(u, 513, 1))
    require(digest(disk) == before, 'Replay modified the disk')
    print(f'LUMADB REPLAY PASS | 513 records, four workers {parallel_us} us')
    if serial:
        print(f'Single worker {serial_us} us | medians {median(serial_us)} vs '
              f'{median(parallel_us)} us, disk I/O excluded')

    # Four compactions returned the log to bank zero. Damage the first
    # record in each of the four uneven shards, one guest at a time.
    for i in (0, 128, 256, 384):
        pos = RECORDS + SECTOR * i + 89
        with disk.open('r+b') as f:
            f.seek(pos)
            original = f.read(1)
            f.seek(pos)
            f.write(bytes([original[0] ^ 1]))
        try:
            with run() as u:
                ask(u, 'db stats', 'LumaDB log damaged.')
                ask(u, 'db get k1', 'LumaDB log damaged.')
        finally:
            with disk.open('r+b') as f:
                f.seek(pos)
                f.write(original)
    require(digest(disk) == before, 'Rejection modified the disk')
    print('LUMADB WORKERS PASS | 31/32 threshold, repeated bank switches, damage in each shard')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--serial', type=Path, help='ELF built with LUMADB_SERIAL=1')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumadb-replay-') as name:
        secret = secrets.token_hex(18)
        replay(Path(name) / 'disk.img', lambda _: secret,
               args.serial.resolve(strict=True) if args.serial else None)
