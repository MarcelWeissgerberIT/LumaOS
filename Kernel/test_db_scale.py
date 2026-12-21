"""Two million encrypted writes, cold boot, exact vector results and bank swap."""
import argparse
from pathlib import Path
import re
import secrets
from statistics import median
import tempfile
import time

from test_db_growth import guest, stats
from test_db_volume import expanded
from test_fly import PROMPT, ask
from test_lumadb import lines
from test_lumadb_search import compare
from test_system import require
from test_vault import digest


def slow(u, command, timeout=600):
    raw = ('db ' + command).encode()
    u.send(raw + b'\r')
    u.until(raw + b'\r\n', 20)
    return u.until(PROMPT, timeout).decode().removesuffix(PROMPT.decode()).strip()


def samples(u, n):
    for i in sorted({1, 2032, 2033, 4096, 4097, n//2, n-1, n}):
        lines(u, f'get row.{i}', f'row.{i} = Value-{i}')


def latency(label, times):
    p95 = sorted(times)[(95*len(times)-1)//100]
    print(f'{len(times)} {label} including console | median {median(times):.3f} ms, '
          f'p95 {p95:.3f} ms')


def populate(disk, password, writer, n):
    with guest(disk, password, writer) as u:
        start = time.monotonic()
        print('Initial allocated bytes', expanded(disk), flush=True)
        for goal in sorted({8192, min(n, 100000), min(n, 1000000), n}):
            reply = slow(u, 'fill ' + str(goal))
            require(f'Keys {goal}' in reply, reply)
            print(f'Wrote {goal} keys in {time.monotonic()-start:.2f} s, '
                  f'{expanded(disk)} allocated bytes', flush=True)
            samples(u, goal)
        lookups, searches = [], []
        for _ in range(5):
            reply = slow(u, 'speed')
            m = re.fullmatch(r'get_ns=([1-9]\d*) search_ns=([1-9]\d*)', reply)
            require(m, reply)
            lookups.append(int(m[1]))
            searches.append(int(m[2]))
        for label, times in (('100000 checked lookups', lookups),
                             ('4096 distinct selective searches', searches)):
            print(f'Guest mean ns for {label} | {times} | median {median(times)}')
        lines(u, 'put grocery Buy bread and milk', f'Saved #{n+1}')


def verify(disk, password, reference, n, min_speedup=0):
    cap = 1 << n.bit_length()
    queries = [('Einkaufsliste', 'grocery'), (str(n), f'row.{n}'), (f'row.{n}', f'row.{n}')]
    before = digest(disk)
    start = time.monotonic()
    with guest(disk, password) as u:
        print(f'Unlock, guest boot and prompt in {time.monotonic()-start:.2f} s')
        stats(u, n+1, 0, n+1, cap)
        samples(u, n)
        reads = []
        for i in range(1, 41):
            seq = i*n//40
            start = time.perf_counter_ns()
            lines(u, f'get row.{seq}', f'row.{seq} = Value-{seq}')
            reads.append((time.perf_counter_ns()-start)/1e6)
        latency('key reads', reads)
        print(ask(u, 'db stats', 'CPU 4'))
        # A page number well beyond the four-digit legacy limit.
        page = (n-1)//6+1
        ask(u, 'db list row. ' + str(page), f'row.{n}')
        print('Production search')
        fast = []
        indexed = [compare(u, q, k, first_ms=fast) for q, k in queries]
    if reference:
        print('Exhaustive search on the same encrypted disk')
        with guest(disk, password, reference) as u:
            baseline = []
            linear = [compare(u, q, k, first_ms=baseline) for q, k in queries]
        require(linear == indexed, 'Search results differ in order, content or score')
        # Do not count warm cache hits towards the performance check.
        ratios = [a / b for a, b in zip(baseline, fast)]
        print(f'First-query speedups vs exhaustive | {[round(x, 2) for x in ratios]}')
        require(min(ratios) >= min_speedup, f'Below {min_speedup}x on an uncached query')
    require(digest(disk) == before, 'Search changed the image')
    with guest(disk, password) as u:
        writes = []
        for i in range(min(40, (1 << 21) - n - 2)):
            start = time.perf_counter_ns()
            lines(u, f'put grocery Superseded-{i}', f'Saved #{n+i+2}')
            writes.append((time.perf_counter_ns()-start)/1e6)
        latency('single commits', writes)
        lines(u, 'delete grocery', f'Deleted #{n+len(writes)+2}')
        start = time.monotonic()
        reply = slow(u, 'compact')
        require(reply == 'Compacted.', reply)
        print(f'Compacted {n} live records in {time.monotonic()-start:.2f} s')
        samples(u, n)
    with guest(disk, password) as u:
        stats(u, n, 1, n, 1 << (n-1).bit_length())
        samples(u, n)
        lines(u, 'get grocery', 'Key not found.')
    print(f'LUMADB SCALE PASS | {n} distinct keys, reboot, ranked search and streamed compaction')


def ceiling(disk, password, writer):
    # Keep one stale version in a completely occupied bank. A pin must
    # prevent reclaiming it. Releasing it must permit exactly one new key.
    limit = 1 << 21
    with guest(disk, password, writer) as u:
        require(f'Keys {limit-1}' in slow(u, f'fill {limit-1}'), 'Short fixture')
        lines(u, 'snapshot', 'Done.')
        lines(u, 'put row.1 changed', f'Saved #{limit}')
        ask(u, 'db put final value', 'LumaDB log full.')
        lines(u, 'at row.1', 'row.1 = Value-1')
        lines(u, 'get final', 'Key not found.')
    with guest(disk, password) as u:
        lines(u, 'release', 'Done.')
        require(slow(u, 'put final value') == f'Saved #{limit}', 'Space was not reclaimed')
        stats(u, limit, 1, limit, limit)
        ask(u, 'db put overflow refused', 'LumaDB log full.')
        lines(u, 'get overflow', 'Key not found.')
        lines(u, 'get final', 'final = value')
        lines(u, 'get row.1', 'row.1 = changed')
        compare(u, 'final', 'final', repeats=1)
    with guest(disk, password) as u:
        stats(u, limit, 1, limit, limit)
        lines(u, 'get final', 'final = value')
        lines(u, 'get row.1', 'row.1 = changed')
    print('LUMADB CEILING PASS | 2097152 live keys, pin, automatic bank swap and refusal')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--writer', required=True, type=Path, help='ELF built with LUMADB_BENCH=1')
    parser.add_argument('--reference', type=Path, help='ELF built with LUMADB_LINEAR=1')
    parser.add_argument('--rows', type=int, default=2_000_000)
    parser.add_argument('--min-speedup', type=int, default=0,
                        help='Require this speedup for every first query vs --reference')
    parser.add_argument('--ceiling', action='store_true', help='Test the last physical slot instead')
    args = parser.parse_args()
    if not 8192 <= args.rows <= 2_097_149:
        parser.error('Choose 8192 to 2097149 rows')
    if args.min_speedup < 0 or (args.min_speedup and (args.ceiling or not args.reference)):
        parser.error('Use --min-speedup with --reference and without --ceiling')
    with tempfile.TemporaryDirectory(prefix='lumadb-scale-') as name:
        image = Path(name) / 'scale.img'
        secret = secrets.token_hex(18)
        writer = args.writer.resolve(strict=True)
        if args.ceiling:
            ceiling(image, lambda _: secret, writer)
        else:
            populate(image, lambda _: secret, writer, args.rows)
            reference = args.reference.resolve(strict=True) if args.reference else None
            verify(image, lambda _: secret, reference, args.rows, args.min_speedup)
