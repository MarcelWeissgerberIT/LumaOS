"""Exercise both spill banks, power cuts and automatic compaction on ARM64."""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import re
import secrets
import tempfile
import time

import boot
import launch
from test_db_volume import console, expanded
from test_fly import PROMPT, ask
from test_lumadb import HEADS, RECORDS, SECTOR, lines
from test_system import require
from test_vault import toggle


INITIAL = 2032
SPILL = launch.HEADER + launch.LARGE_VAULT
OTHER = SPILL + (1 << 30)


@contextmanager
def guest(disk, password, kernel=None, expand=True):
    with launch.volume(disk, password, large=True, expand=expand) as (actual, key, _, publish):
        with console(actual, key, kernel or boot.KERNEL) as u:
            publish()
            yield u


def stats(u, keys, epoch, records=None, capacity=None):
    reply = ask(u, 'db stats', 'LumaDB 1.2')
    fields = reply.splitlines()
    require(f'Keys {keys}' in fields and f'Epoch {epoch}' in fields, reply)
    m = re.search(r'Records (\d+)/(\d+)', reply)
    require(m, reply)
    n, limit = map(int, m.groups())
    require(keys <= n <= limit, reply)
    if records is not None:
        require(n == records, reply)
    if capacity is not None:
        require(limit == capacity, reply)
    return n


def fill(u, start, end, prefix, recycle=False):
    # Pipeline a single transaction through the real UART. Check the echo
    # and result of every operation, including the final short batch.
    for pos in range(start, end, 16):
        size = min(16, end - pos)
        batch = ['db begin']
        for i in range(size):
            key = i if recycle else pos + i + 1
            batch.append(f'db put {prefix}.{key} marker{pos+i+1}')
        batch.append('db commit')
        u.send(('\r'.join(batch) + '\r').encode())
        for cmd, expected in zip(batch, ['Transaction open.'] + ['Staged.'] * size + ['Done.']):
            u.until(cmd.encode() + b'\r\n', 15)
            reply = u.until(PROMPT, 15).decode()
            require(expected in reply, f'{cmd!r} gave {reply!r}')


def read(disk, offset, length):
    with disk.open('rb') as src:
        src.seek(offset)
        data = src.read(length)
    require(len(data) == length, 'Short read on the test volume')
    return data


def heads(disk):
    return read(disk, HEADS, RECORDS - HEADS)


def replace_heads(disk, data):
    # Only use ciphertext obtained from this same stopped, temporary guest.
    with disk.open('r+b') as dst:
        dst.seek(HEADS)
        dst.write(data)
        dst.flush()
        os.fsync(dst.fileno())


def seed(disk, password, earlier):
    with guest(disk, password, earlier, expand=False) as u:
        ask(u, 'db stats', 'LumaDB 1.0' if earlier else 'LumaDB 1.2')
        ask(u, 'note Anchor.md Original', 'Note saved')
        lines(u, 'put state before', 'Saved #1')
        lines(u, 'snapshot', 'Done.')
        lines(u, 'put state after', 'Saved #2')
        lines(u, 'put gone vanished', 'Saved #3')
        lines(u, 'delete gone', 'Deleted #4')
        ask(u, 'fly remember drink coffee', 'Remembered')
        ask(u, 'fly script new Card form db', '[LumaDB]')
        ask(u, 'fly script input Card 1 Linden', '1 Name Linden')
        ask(u, 'db stats', 'Keys 1', 'Records 16/2032')
        fill(u, 16, 2024, 'cycle', recycle=True)
        ask(u, 'db stats', 'Keys 17', 'Records 2024/2032')
    require(disk.stat().st_size == SPILL, 'Expected legacy 512 MiB image')


def grow(disk, password):
    old = heads(disk)
    prefix = read(disk, RECORDS, 2024 * SECTOR)
    with guest(disk, password) as u:
        stats(u, 17, 0, 2024, INITIAL)
        lines(u, 'at state', 'state = before')
        lines(u, 'get state', 'state = after')
        lines(u, 'cursor', 'db changes 0 2024')
        ask(u, 'db search marker2024', 'cycle.7 = marker2024')
        # Half of this one batch lands inside the legacy bank. The rest
        # requires the first extension. The snapshot pins all old versions.
        fill(u, 2024, 2040, 'spill')
        stats(u, 33, 0, 2040, 4096)
        ask(u, 'db search marker2033', 'spill.2033 = marker2033')
        ask(u, 'db search marker2024', 'cycle.7 = marker2024')
        ask(u, 'db changes 0 2024', '#2025 put spill.2025', 'db changes 0 2028')
        lines(u, 'at spill.2033', 'Key not found.')
        ask(u, 'db compact', 'Snapshot active.')
    require(read(disk, RECORDS, len(prefix)) == prefix, 'Growth rewrote the committed prefix')
    spill = read(disk, SPILL, 8 * SECTOR)
    require(any(spill) and b'marker2033' not in spill, 'Missing encrypted spill records')
    print(f'LUMADB SPILL | {expanded(disk)} allocated bytes for {disk.stat().st_size} logical bytes')
    return old, heads(disk)


def cuts(disk, password, old, new):
    # Simulate the points between flushing data, the first head and the
    # second. Both halves of the boundary transaction must agree at boot.
    for length, committed in [(0, False), (170, False), (SECTOR, True)]:
        replace_heads(disk, new[:length] + old[length:])
        before = disk.stat().st_mtime_ns
        with guest(disk, password) as u:
            if committed:
                stats(u, 33, 0, 2040, 4096)
            else:
                stats(u, 17, 0, 2024, INITIAL)
            for i in (2025, 2032, 2033, 2040):
                lines(u, f'get spill.{i}', f'spill.{i} = marker{i}' if committed else 'Key not found.')
            lines(u, 'at state', 'state = before')
        require(disk.stat().st_mtime_ns == before, 'Recovery wrote to the test disk')
    replace_heads(disk, new)
    toggle(disk, SPILL + 91)
    try:
        with guest(disk, password) as u:
            ask(u, 'db get state', 'LumaDB log damaged.')
            ask(u, 'db put state unsafe', 'LumaDB log damaged.')
            ask(u, 'read Anchor.md', 'Original')
    finally:
        toggle(disk, SPILL + 91)
    print('LUMADB GROWTH PASS | pinned snapshot, split batch, torn publication and damaged spill')


def wait_swap(u, epoch, timeout=300):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        reply = ask(u, 'db maintenance', 'phase=')
        if 'phase=0 ' in reply and f'epoch={epoch}' in reply.splitlines()[0].split():
            return
        time.sleep(.01)
    raise RuntimeError(f'Background swap did not finish: {reply}')


def reclaim(disk, password):
    with guest(disk, password) as u:
        fill(u, 2040, 4096, 'cycle', recycle=True)
        stats(u, 33, 0, 4096, 4096)
        lines(u, 'at state', 'state = before')
    old = heads(disk)
    original = read(disk, SPILL, (4096 - INITIAL) * SECTOR)
    with guest(disk, password) as u:
        # Releasing the snapshot schedules reclamation. A private save
        # and a staged public transaction must survive either timing.
        lines(u, 'release', 'Done.')
        ask(u, 'db search marker2040', 'spill.2040 = marker2040')
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db put pending approved', 'Staged.')
        ask(u, 'db delete spill.2040', 'Staged.')
        ask(u, 'fly remember drink tea', 'updated')
        wait_swap(u, 1)
        require(stats(u, 33, 1) < 50, 'Obsolete history survived automatic compaction')
        ask(u, 'db changes 0 1', 'Invalid or expired cursor')
        lines(u, 'get pending', 'Key not found.')
        lines(u, 'get spill.2040', 'spill.2040 = marker2040')
        lines(u, 'commit', 'Done.')
        lines(u, 'search marker2040', 'No matching keys.')
        ask(u, 'db search marker2033', 'spill.2033 = marker2033')
    require(read(disk, SPILL, len(original)) == original, 'The swap changed its source bank')
    new = heads(disk)
    replace_heads(disk, old)
    with guest(disk, password) as u:
        stats(u, 33, 0, 4096, 4096)
        lines(u, 'get pending', 'Key not found.')
        lines(u, 'get spill.2040', 'spill.2040 = marker2040')
        ask(u, 'fly memory drink', 'drink = coffee')
    replace_heads(disk, new)
    with guest(disk, password) as u:
        n = stats(u, 33, 1)
        lines(u, 'get pending', 'pending = approved')
        lines(u, 'get spill.2040', 'Key not found.')
        lines(u, 'get gone', 'Key not found.')
        lines(u, 'history gone', 'Key not found.')
        ask(u, 'fly memory drink', 'drink = tea')
        ask(u, 'fly script run Card', '1 Name Linden')
        # A mostly live bank grows again without a pin. Check retrieval
        # on each side of the new allocation boundary after growth.
        fill(u, n, 4104, 'fresh')
        stats(u, 33 + 4104 - n, 1, 4104, 8192)
        for i in (512, 2032, 2033, 4096, 4097, 4104):
            lines(u, f'get fresh.{i}', f'fresh.{i} = marker{i}')
        ask(u, 'db search marker4104', 'fresh.4104 = marker4104')
    require(any(read(disk, OTHER, SECTOR)), 'Missing alternate-bank spill')
    with guest(disk, password) as u:
        lines(u, 'get fresh.4104', 'fresh.4104 = marker4104')
        lines(u, 'compact', 'Compacted.')
    with guest(disk, password) as u:
        stats(u, 33 + 4104 - n, 2)
        lines(u, 'get state', 'state = after')
        lines(u, 'get fresh.4104', 'fresh.4104 = marker4104')
        lines(u, 'get spill.2040', 'Key not found.')
        ask(u, 'db search marker4104', 'fresh.4104 = marker4104')
        answer = ask(u, 'db search marker2040', 'fresh.2040 = marker2040')
        require('spill.2040' not in answer, 'Search exposed a removed entry after sequence reuse')
        ask(u, 'fly memory drink', 'drink = tea')
        ask(u, 'fly script run Card', '1 Name Linden')
        ask(u, 'read Anchor.md', 'Original')
    print('LUMADB AUTO PASS | active transaction, private state, stale cursor and both spill banks')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--v10', type=Path, help='Use a 1.0 ELF for the initial 512 MiB volume')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumadb-growth-') as name:
        disk = Path(name) / 'growth.img'
        secret = secrets.token_hex(18)

        def password(_):
            return secret

        seed(disk, password, args.v10.resolve(strict=True) if args.v10 else None)
        old, new = grow(disk, password)
        cuts(disk, password, old, new)
        reclaim(disk, password)
