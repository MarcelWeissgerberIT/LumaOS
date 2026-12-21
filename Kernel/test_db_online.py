"""Automatic large-bank compaction under live traffic on an offline ARM64 guest."""
import argparse
from pathlib import Path
import secrets
import tempfile
import time

from test_db_background import traffic, worker_timing, progress
from test_db_growth import guest, stats
from test_db_scale import slow
from test_fly import ask
from test_lumadb import lines
from test_system import require


def online(disk, password, writer, n, limit):
    kept = n * 3 // 4
    with guest(disk, password, writer) as u:
        require(f'Keys {kept}' in slow(u, f'fill {kept}'), 'Short initial log')
        lines(u, 'snapshot', 'Done.')
        require(f'Records {n}/' in slow(u, f'revise {n}'), 'Short history')
        lines(u, 'at row.1', 'row.1 = Value-1')
        lines(u, 'get row.1', f'row.1 = Value-{n}')
        require(progress(u).phase == 0, 'Reclaimed while pinned')
    # A user snapshot is the only thing holding the old versions. The
    # ordinary kernel schedules the copy automatically on release.
    with guest(disk, password) as u:
        stats(u, kept, 0, n)
        start = time.monotonic()
        lines(u, 'release', 'Done.')
        elapsed = (time.monotonic() - start) * 1000
        print(f'Snapshot release with {n} records took {elapsed:.3f} ms')
        require(not limit or elapsed <= limit, 'Release waited for compaction')
        require(progress(u).phase == 1, 'Expected automatic background job')
        lines(u, 'get row.1', f'row.1 = Value-{n}')
        # A deletion of a key ahead of the scanner must also win after
        # handoff. The snapshot of liveness must retain its old base row.
        ask(u, 'db delete row.1', 'Deleted #')
        lines(u, 'get row.1', 'Key not found.')
        last, peak = traffic(u)
        print(f'Automatic switch and reclamation in {time.monotonic()-start:.2f} s')
        worker_timing(u)
        records = stats(u, kept, 1)
        require(kept < records < n, 'History was not reclaimed')
        print(f'After cleanup | {records} records including foreground mutations')
        lines(u, 'get pulse', 'pulse = ' + last)
        lines(u, 'get row.1', 'Key not found.')
    with guest(disk, password) as u:
        stats(u, kept, 1, records)
        lines(u, 'get row.1', 'Key not found.')
        lines(u, 'get pulse', 'pulse = ' + last)
        ask(u, 'db search ' + last, 'pulse = ' + last)
        for i in (2, 2032, 2033, kept//2, kept):
            lines(u, f'get row.{i}', f'row.{i} = Value-{i}')
    require(not limit or peak <= limit, f'Foreground latency exceeded {limit} ms')
    print(f'LUMADB ONLINE PASS | {n} records, automatic trigger, live traffic and reboot')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--writer', required=True, type=Path, help='ELF built with LUMADB_BENCH=1')
    parser.add_argument('--rows', type=int, default=2_000_000)
    parser.add_argument('--max-ms', type=int, default=0, help='Optional per-command latency budget')
    args = parser.parse_args()
    if not 100000 <= args.rows <= 2_000_000 or 4*args.rows < 3*(1 << (args.rows-1).bit_length()):
        parser.error('Choose 100000 to 2000000 rows occupying at least 75% of a power-of-two bank')
    if args.max_ms < 0:
        parser.error('Use a nonnegative latency budget')
    with tempfile.TemporaryDirectory(prefix='lumadb-online-') as name:
        secret = secrets.token_hex(18)
        online(Path(name)/'online.img', lambda _: secret, args.writer.resolve(strict=True),
               args.rows, args.max_ms)
