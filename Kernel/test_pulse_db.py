"""Check Pulse's LumaDB accounting on an expanded, disposable ARM64 volume."""

from pathlib import Path
import re
import secrets
import tempfile

from test_db_growth import fill, guest, stats, wait_swap
from test_db_volume import expanded
from test_fly import ask
from test_system import require


def memory(u):
    reply = ask(u, 'pulse memory', 'RAM_KiB=', ' db=')
    counters = dict(re.findall(r'(\w+)=(\d+)', reply))
    db = int(counters['db'])
    require(db > 0 and db % 4 == 0, reply)
    return db, int(counters['RAM_KiB']) - db


def run(disk, password):
    with guest(disk, password, expand=True) as u:
        expanded(disk)
        empty, other = memory(u)
        require(empty < 128, 'Empty database charged unused arena capacity')
        ask(u, 'db begin', 'Transaction open.')
        ask(u, 'db put draft pending', 'Staged.')
        require(memory(u) == (empty + 4, other), 'Expected one staged page')
        ask(u, 'db rollback', 'Done.')
        require(memory(u) == (empty, other), 'Rollback retained the staged page')

        # Ten generations of the same sixteen keys. Only the newest
        # generation should survive the background bank swap.
        fill(u, 0, 160, 'row', recycle=True)
        stats(u, 16, 0, 160)
        full, rest = memory(u)
        require(empty + 80 <= full < 4096 and rest == other, 'Incorrect log or index growth')
        ask(u, 'db compact async', 'Done.')
        wait_swap(u, 1, timeout=15)
        stats(u, 16, 1, 16)
        compact, rest = memory(u)
        require(empty < compact < full and rest == other, 'Old bank was not reclaimed')

    with guest(disk, password, expand=True) as u:
        stats(u, 16, 1, 16)
        ask(u, 'db get row.15', 'row.15 = marker160')
        replay, _ = memory(u)
        # Replay reads sixteen additional 512-byte sectors ahead.
        require(replay == compact + 8, 'Unexpected index or read-ahead size after reboot')
    print(f'PULSE DB PASS | KiB empty={empty} populated={full} compact={compact} replay={replay}')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-pulse-db-') as name:
        secret = secrets.token_hex(18)
        run(Path(name) / 'db.img', lambda _: secret)
