"""Measure checked foreground traffic while ARM64 LumaDB switches log banks."""
import argparse
from pathlib import Path
import re
import secrets
from statistics import median
import tempfile
import time
from typing import NamedTuple

from test_db_growth import fill, guest, stats, wait_swap
from test_db_scale import populate
from test_fly import PROMPT, ask
from test_lumadb import lines
from test_system import require


class Progress(NamedTuple):
    phase: int
    scanned: int
    copied: int
    target: int
    epoch: int


def decode_progress(reply):
    reply = reply.removesuffix(PROMPT.decode()).strip()
    fields = re.fullmatch(r'phase=([0-3]) scanned=(\d+) copied=(\d+) target=(\d+) epoch=(\d+)', reply)
    require(fields, reply)
    return Progress(*map(int, fields.groups()))


def progress(u):
    return decode_progress(ask(u, 'db maintenance'))


def automatic(disk, password):
    with guest(disk, password) as u:
        # Keep rewriting sixteen keys. 1,520 of the first 2,032 slots is
        # just under the threshold. Crossing it while pinned must be safe.
        fill(u, 0, 1520, 'cycle', recycle=True)
        require(progress(u).phase == 0, 'Started below the growth threshold')
        stats(u, 16, 0, 1520)
        lines(u, 'snapshot', 'Done.')
        fill(u, 1520, 1536, 'cycle', recycle=True)
        lines(u, 'at cycle.0', 'cycle.0 = marker1505')
        lines(u, 'get cycle.0', 'cycle.0 = marker1521')
        ask(u, 'db compact async', 'Snapshot active.')
        require(progress(u).phase == 0, 'Compacted through a snapshot')
        lines(u, 'release', 'Done.')
        wait_swap(u, 1)
        stats(u, 16, 1, 16)
        lines(u, 'get cycle.0', 'cycle.0 = marker1521')
        # This time the triggering action is an ordinary unpinned commit.
        fill(u, 16, 1524, 'cycle', recycle=True)
        wait_swap(u, 2)
        stats(u, 16, 2, 16)
    with guest(disk, password) as u:
        lines(u, 'get cycle.3', 'cycle.3 = marker1524')
        lines(u, 'get cycle.4', 'cycle.4 = marker1509')
        stats(u, 16, 2, 16)
    print('LUMADB AUTOMATIC PASS | snapshot release, unpinned write, both banks and reboot')


def start_copy(u, epoch, n):
    start = time.perf_counter_ns()
    lines(u, 'compact async', 'Done.')
    elapsed = (time.perf_counter_ns() - start) / 1e6
    deadline = time.monotonic() + 30
    while True:
        job = progress(u)
        require(job.epoch == epoch and job.phase == 1 and job.scanned < n, f'Missed copy phase {job}')
        if job.copied > 0:
            return elapsed
        require(time.monotonic() < deadline, f'No copy progress {job}')
        time.sleep(.001)


def interrupted(disk, password, n):
    with guest(disk, password) as u:
        ask(u, 'db put guard initial', 'Saved #')
        ask(u, 'fly script new Card form db', '[LumaDB]')
        ask(u, 'fly script input Card 1 Original', '1 Name Original')
        ask(u, 'fly remember drink coffee', 'Remembered')
        start_copy(u, 0, n)
        # Pin after the complete copy, while the new index is still
        # under construction. No partially rebuilt state may escape.
        deadline = time.monotonic() + 180
        while True:
            job = progress(u)
            if job.phase == 2:
                break
            require(job.phase == 1 and time.monotonic() < deadline, f'Missed verification {job}')
            time.sleep(.005)
        lines(u, 'snapshot', 'Done.')
        ask(u, 'db put guard pinned', 'Saved #')
        wait_swap(u, 0)
        lines(u, 'at guard', 'guard = initial')
        lines(u, 'get guard', 'guard = pinned')
        lines(u, 'release', 'Done.')
        start_copy(u, 0, n)
        ask(u, 'db put guard durable', 'Saved #')
        job = progress(u)
        require(job.phase == 1 and job.epoch == 0, f'Expected interrupted copy, got {job}')
        u.p.kill()
        require(u.p.wait(timeout=10) < 0, 'Expected abrupt QEMU termination')
    with guest(disk, password) as u:
        stats(u, n + 2, 0)
        lines(u, 'get guard', 'guard = durable')
        ask(u, 'fly script run Card', '1 Name Original')
        ask(u, 'fly memory drink', 'drink = coffee')
    print('LUMADB INTERRUPT PASS | snapshot cancelled verification, acknowledged write survived kill')


def latency(label, samples):
    peak = max(samples)
    p95 = sorted(samples)[(95 * len(samples) - 1) // 100]
    print(f'{len(samples)} {label} including console | median {median(samples):.3f} ms, '
          f'p95 {p95:.3f} ms, max {peak:.3f} ms')


def worker_timing(u):
    reply = ask(u, 'db maintenance timing').removesuffix(PROMPT.decode()).strip()
    fields = re.fullmatch(r'slices=(\d+) max_us=(\d+) switch_us=(\d+) replayed=(\d+) '
                          r'read_us=\d+ write_us=\d+ flush_us=\d+', reply)
    require(fields, reply)
    slices, peak, switch, replayed = map(int, fields.groups())
    require(slices > 1 and peak >= switch > 0 and replayed > 0, reply)
    print('Guest worker |', reply)


def traffic(u):
    # All requests are checked. Include the pair straddling publication
    # and keep measuring until the retired bank has been reclaimed.
    samples = {'writes': [], 'reads': [], 'searches': [], 'probes': []}
    overlaps = {1: 0, 2: 0}
    deadline = time.monotonic() + 300
    seq = 0
    before = progress(u)
    while True:
        require(time.monotonic() < deadline, f'Stalled job {before}')
        seq += 1
        value = f'Sample{seq}'
        start = time.perf_counter_ns()
        ask(u, 'db put pulse ' + value, 'Saved #')
        saved = time.perf_counter_ns()
        lines(u, 'get pulse', 'pulse = ' + value)
        read = time.perf_counter_ns()
        ask(u, 'db search ' + value, 'pulse = ' + value)
        found = time.perf_counter_ns()
        job = progress(u)
        done = time.perf_counter_ns()
        for name, ticks in (('writes', saved-start), ('reads', read-saved),
                            ('searches', found-read), ('probes', done-found)):
            samples[name].append(ticks / 1e6)
        require(before.epoch <= job.epoch <= 1, f'Unexpected epoch {job}')
        if before.phase == job.phase and job.phase in overlaps and job.epoch == 0:
            overlaps[job.phase] += 1
        if job.phase == 0 and job.epoch == 1:
            break
        before = job
    require(all(overlaps.values()), f'No foreground overlap in a required phase {overlaps}')
    print(f'Checked read/write/search cycles | copy {overlaps[1]}, verify {overlaps[2]}')
    for name, times in samples.items():
        latency(name, times)
    return value, max(max(times) for times in samples.values())


def concurrent(disk, password, n, limit):
    with guest(disk, password) as u:
        ask(u, 'fly script run Card', '1 Name Original')
        # Prime the old result cache. Delete a copied key and a key ahead
        # of the scanner in the same commit, and update both sides too.
        ask(u, f'db search {n}', f'row.{n} = Value-{n}')
        start = time.monotonic()
        launch = start_copy(u, 0, n)
        print(f'Background request acknowledged in {launch:.3f} ms')
        lines(u, 'begin', 'Transaction open.')
        for mutation in ('delete row.1', f'delete row.{n}', 'put row.2 EarlyTag',
                         f'put row.{n-1} LateTag'):
            ask(u, 'db ' + mutation, 'Staged.')
        lines(u, 'get row.1', 'row.1 = Value-1')
        lines(u, 'commit', 'Done.')
        job = progress(u)
        require(job.phase == 1 and job.scanned < n - 1, f'Updates missed the copy frontier {job}')
        lines(u, 'get row.1', 'Key not found.')
        lines(u, f'search {n}', 'No matching keys.')
        ask(u, 'fly remember drink tea', 'updated')
        ask(u, 'fly script input Card 1 PrivateData', '1 Name PrivateData')
        ask(u, 'note Anchor.md Concurrent', 'Note saved')
        last, peak = traffic(u)
        print(f'First swap and cleanup under traffic in {time.monotonic()-start:.2f} s')
        worker_timing(u)
        stats(u, n + 1, 1)
        ask(u, 'db changes 0 0', 'Invalid or expired cursor')
        lines(u, 'get row.1', 'Key not found.')
        lines(u, f'get row.{n}', 'Key not found.')
        ask(u, 'db search EarlyTag', 'row.2 = EarlyTag')
        ask(u, 'db search LateTag', f'row.{n-1} = LateTag')
        lines(u, 'search PrivateData', 'No matching keys.')
        ask(u, 'fly memory drink', 'drink = tea')
        ask(u, 'fly script run Card', '1 Name PrivateData')
        # Reverse direction with a transaction staged across publication.
        start_copy(u, 1, n)
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db put row.1 returned', 'Staged.')
        ask(u, 'db delete row.2', 'Staged.')
        ask(u, 'fly script input Card 1 Second', '1 Name Second')
        require(progress(u).epoch == 1, 'Transaction did not span publication')
        wait_swap(u, 2)
        lines(u, 'get row.1', 'Key not found.')
        lines(u, 'get row.2', 'row.2 = EarlyTag')
        lines(u, 'commit', 'Done.')
    with guest(disk, password) as u:
        stats(u, n + 1, 2)
        lines(u, 'get row.1', 'row.1 = returned')
        lines(u, 'get row.2', 'Key not found.')
        lines(u, f'get row.{n}', 'Key not found.')
        lines(u, 'get pulse', 'pulse = ' + last)
        lines(u, 'get guard', 'guard = durable')
        lines(u, 'search EarlyTag', 'No matching keys.')
        ask(u, 'db search LateTag', f'row.{n-1} = LateTag')
        ask(u, 'db search Einkaufsliste', 'grocery = Buy bread and milk')
        ask(u, 'fly memory drink', 'drink = tea')
        ask(u, 'fly script run Card', '1 Name Second')
        ask(u, 'read Anchor.md', 'Concurrent')
    require(not limit or max(launch, peak) <= limit, f'Foreground peak exceeded {limit} ms')
    print(f'LUMADB BACKGROUND PASS | {n} rows, ongoing reads and writes, private state and restart')


def pipeline(disk, password, n):
    # Keep a burst of writes queued ahead of the next status probe. A
    # worker that needs an idle writer to publish can chase this tail forever.
    with guest(disk, password) as u:
        start_copy(u, 2, n)
        start = time.monotonic()
        report = start + 10
        written = 0
        while True:
            batch = [f'db put pulse Wave{written+i+1}' for i in range(60)]
            u.send(('\r'.join(batch + ['db maintenance']) + '\r').encode())
            for command in batch:
                u.until(command.encode() + b'\r\n', 15)
                answer = u.until(PROMPT, 15).decode()
                require('Saved #' in answer, f'{command!r} gave {answer!r}')
            written += len(batch)
            u.until(b'db maintenance\r\n', 15)
            job = decode_progress(u.until(PROMPT, 15).decode())
            if job.epoch == 3:
                break
            if time.monotonic() >= report:
                print(f'Queued writes {written} | {job}')
                report += 10
            require(job.epoch == 2 and job.phase in (1, 2), f'Unexpected worker state {job}')
            require(time.monotonic() - start < 300, f'Starved after {written} writes, {job}')
        elapsed = time.monotonic() - start
        lines(u, 'get pulse', f'pulse = Wave{written}')
        wait_swap(u, 3)
        worker_timing(u)
    with guest(disk, password) as u:
        stats(u, n + 1, 3)
        lines(u, 'get pulse', f'pulse = Wave{written}')
        ask(u, 'db search LateTag', f'row.{n-1} = LateTag')
    print(f'LUMADB PIPELINE PASS | published under {written} queued writes in {elapsed:.2f} s')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--writer', type=Path, help='Use a LUMADB_BENCH=1 ELF for large fixture creation')
    parser.add_argument('--rows', type=int, default=250000)
    parser.add_argument('--max-ms', type=int, default=0, help='Optional foreground response limit')
    parser.add_argument('--pipeline', action='store_true', help='Stress publication with queued writes')
    args = parser.parse_args()
    if not args.writer and (args.pipeline or args.max_ms):
        parser.error('Use --writer for pipeline and latency checks')
    if not 100000 <= args.rows <= 2000000 or args.max_ms < 0:
        parser.error('Choose 100000 to 2000000 rows and a nonnegative latency limit')
    with tempfile.TemporaryDirectory(prefix='lumadb-background-') as name:
        image = Path(name) / 'large.img'
        secret = secrets.token_hex(18)

        def password(_):
            return secret

        automatic(Path(name) / 'small.img', password)
        if args.writer:
            populate(image, password, args.writer.resolve(strict=True), args.rows)
            interrupted(image, password, args.rows)
            concurrent(image, password, args.rows, args.max_ms)
            if args.pipeline:
                pipeline(image, password, args.rows)
