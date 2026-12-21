"""Exercise LumaDB through the offline ARM64 console on disposable LumaFS volumes."""
import argparse
from functools import partial
from pathlib import Path
import secrets
import subprocess
import tempfile
from unittest.mock import patch

import boot
import launch
from locales import compile as texts
from test_fly import PROMPT, ask, guest
from test_fly_storage import check_disk, console
from test_system import require
from test_vault import digest


# Absolute offsets in a launcher image, including its host-only header.
HEADS = launch.HEADER + 0x1000
RECORDS = launch.HEADER + 0x3000
END = launch.HEADER + 0x200000
SECTOR = 512
LIMIT = 2032  # Records per bank. LumaDB 1.1 starts in the first bank.


def lines(uart, command, *expected):
    reply = ask(uart, 'db ' + command).removesuffix(PROMPT.decode()).splitlines()
    require(reply == list(expected), f'{command!r}: expected {expected!r}, received {reply!r}')


def stats(uart, keys, records):
    reply = ask(uart, 'db stats', 'LumaDB 1.1').splitlines()
    require(f'Keys {keys}' in reply and f'Records {records}/{LIMIT}' in reply,
            f'Expected {keys} live keys and {records} records, received {reply!r}')


def image_prefix(disk):
    # Include the two LumaFS metadata banks after the LumaDB area.
    with disk.open('rb') as f:
        return f.read(launch.HEADER + (6 << 20))


def appended(disk, previous, sequence):
    current = image_prefix(disk)
    start = RECORDS + (sequence - 1) * SECTOR
    require(current[:HEADS] == previous[:HEADS], 'LumaFS header changed on a DB mutation')
    require(current[HEADS:RECORDS] != previous[HEADS:RECORDS], 'No head publication')
    require(current[RECORDS:start] == previous[RECORDS:start], 'Committed record rewritten')
    require(current[start:start + SECTOR] != previous[start:start + SECTOR], 'Missing record')
    require(current[start + SECTOR:] == previous[start + SECTOR:],
            'Later records or encrypted LumaFS metadata changed')
    return current


def journal(disk, password):
    key = 'project.Atlas-phase_1'
    with guest(disk, password) as u:
        ask(u, 'db', 'LumaDB 1.1', 'put', 'get', 'delete')
        ask(u, 'db help', 'LumaDB 1.1')
        stats(u, 0, 0)
        lines(u, 'list', 'No matching keys.')
        before = image_prefix(disk)
        for seq, text in enumerate(('Initial draft', 'Review pending', 'Review pending'), 1):
            lines(u, f'put {key} {text}', f'Saved #{seq}')
            lines(u, f'get {key}', f'{key} = {text}')
            before = appended(disk, before, seq)
        stats(u, 1, 3)
        lines(u, f'delete {key}', 'Deleted #4')
        before = appended(disk, before, 4)
        lines(u, f'get {key}', 'Key not found.')
        lines(u, 'list project.', 'No matching keys.')
        stats(u, 0, 4)
    check_disk(disk, False, key, 'Initial draft', 'Review pending')
    unchanged = digest(disk)
    # Rebuild from a tombstone. Reads and rejected operations cannot publish.
    with guest(disk, password) as u:
        stats(u, 0, 4)
        lines(u, f'get {key}', 'Key not found.')
        lines(u, f'delete {key}', 'Key not found.')
        lines(u, f'history {key}', '#4 Deleted', '#3 = Review pending', 'Next page 2')
        lines(u, f'history {key} 2', '#2 = Review pending', '#1 = Initial draft')
        lines(u, 'history unknown', 'Key not found.')
        ask(u, 'db get bad/key', 'Invalid key.')
        ask(u, 'db put ' + 'x'*33 + ' value', 'Invalid key.')
        ask(u, 'db put ok ' + 'x'*97, 'Invalid value.')
        ask(u, 'db put ok', 'Invalid value.')
        ask(u, 'db list * 0', 'Invalid page.')
        stats(u, 0, 4)
    require(digest(disk) == unchanged, 'Reads or rejected commands rewrote the volume')
    with guest(disk, password) as u:
        lines(u, f'put {key} Published', 'Saved #5')
        appended(disk, before, 5)
        lines(u, f'get {key}', f'{key} = Published')
        lines(u, f'history {key}', '#5 = Published', '#4 Deleted', 'Next page 2')
        stats(u, 1, 5)
    print('LUMADB LOG PASS | append-only sectors, duplicate values, tombstones, history, no-op reads')


def index(disk, password):
    # Each project key below starts at bucket 8191 of the 8192-entry FNV-1a
    # table. The probe chain wraps to zero and must survive a head deletion.
    a, b, c, d = ('project.265', 'project.9385', 'project.15887', 'project.16947')
    wide = 'K'*24
    value = '0123456789Ab'*8
    spaced = '  Ready  for review  '
    with guest(disk, password) as u:
        for i, key in enumerate((a, b, c, d), 1):
            lines(u, f'put {key} Status-{i}', f'Saved #{i}')
        ask(u, f'db delete {a} extra', 'LumaDB 1.1')
        lines(u, f'get {a}', f'{a} = Status-1')
        lines(u, f'delete {a}', 'Deleted #5')
        lines(u, f'get {d}', f'{d} = Status-4')
        lines(u, f'put {c} Updated', 'Saved #6')
        lines(u, f'put {a} Reopened', 'Saved #7')
        lines(u, f'put {b.upper()} Case-sensitive', 'Saved #8')
        lines(u, f'put {wide} {value}', 'Saved #9')  # Exactly 128 command bytes.
        lines(u, 'put ' + 'Z'*32 + ' ' + spaced, 'Saved #10')
        lines(u, 'put task.text fly remember marker ignored', 'Saved #11')
        lines(u, 'get task.text', 'task.text = fly remember marker ignored')
        ask(u, 'fly memory marker', 'No matching')
        stats(u, 8, 11)
    with guest(disk, password) as u:
        for key, text in [(a, 'Reopened'), (b, 'Status-2'), (c, 'Updated'), (d, 'Status-4'),
                          (b.upper(), 'Case-sensitive'), (wide, value), ('Z'*32, spaced)]:
            lines(u, f'get {key}', f'{key} = {text}')
        lines(u, 'list project.', b, d, c, a)
        lines(u, 'list PROJECT.', b.upper())
        lines(u, 'list', b, d, c, a, b.upper(), wide, 'Next page 2')
        lines(u, 'list * 2', 'Z'*32, 'task.text')
        lines(u, f'history {c}', '#6 = Updated', '#3 = Status-3')
        stats(u, 8, 11)
    print('LUMADB INDEX PASS | collision wrap, reboot, case, limits, literal values and pagination')


def localized(disk, password):
    table = texts.translations(texts.ROOT, 'agent')
    with guest(disk, password) as u:
        for i, code in enumerate(('de', 'fr', 'it', 'fi', 'zh', 'en')):
            words = {key: value.decode() for key, value in table[code].items()}
            ask(u, 'lang ' + code)
            ask(u, '/DB pUt Sample MiXeD', words['DB_SAVED'] + f' #{2*i + 1}')
            lines(u, 'get Sample', 'Sample = MiXeD')
            ask(u, 'db stats', words['DB_KEYS'] + ' 1', words['DB_RECORDS'] + f' {2*i + 1}/{LIMIT}')
            lines(u, 'delete Sample', words['DB_DELETED'] + f' #{2*i + 2}')
            lines(u, 'get Sample', words['DB_NOT_FOUND'])
    print('LUMADB LOCALES PASS | six languages and case-preserving data')


def diskless(tmp):
    args = boot.machine(tmp=tmp) + ['-display', 'none', '-serial', 'stdio']
    require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
    proc = subprocess.Popen(args, cwd=tmp, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = boot.Uart(proc)
        uart.until(b'READY h help')
        uart.send(b'o')
        uart.until(PROMPT)
        for command in ('put demo Local', 'get demo', 'stats'):
            lines(uart, command, 'LumaDB requires an encrypted LumaFS volume.')
    finally:
        boot.stop(proc)
    print('LUMADB DISKLESS PASS | no implicit volatile fallback')


def coexistence(disk, password, kernel):
    # Optionally prepare a real pre-DB volume. The ordinary suite exercises
    # the same path using a volume on which no DB mutation has taken place.
    machine = partial(boot.machine, kernel=kernel) if kernel else boot.machine
    with patch.object(boot, 'machine', machine):
        with guest(disk, password) as u:
            ask(u, 'note Board.md Markdown data', 'Note saved')
            if kernel:
                ask(u, 'fly remember drink Jasmine', 'Remembered')
            ask(u, 'fly script new Card form', 'Card.md')
            ask(u, 'fly script input Card 1 Linden', '1 Name Linden')
    before = image_prefix(disk)
    require(not any(before[HEADS:END]), 'Unused DB area should be empty')
    with guest(disk, password) as u:
        stats(u, 0, 0)
        lines(u, 'put Board.md Database data', 'Saved #1')
        appended(disk, before, 1)
        ask(u, 'read Board.md', 'Markdown data')
        if kernel:
            ask(u, 'fly memory drink', 'Jasmine')
        ask(u, 'fly script run Card', '1 Name Linden')
        lines(u, 'get Board.md', 'Board.md = Database data')
    before = image_prefix(disk)
    with guest(disk, password) as u:
        ask(u, 'fly script run Card', '1 Name Linden')
        ask(u, 'fly script input Card 2 Extra', '2 Note Extra')
    require(image_prefix(disk)[HEADS:END] == before[HEADS:END],
            'An unrelated LumaFS commit changed LumaDB')
    # This is the only mutation in the enlarged private copy. It must also
    # publish the new LumaFS format before the launcher installs the image.
    with console(disk, password, grow=True) as u:
        lines(u, 'get Board.md', 'Board.md = Database data')
        lines(u, 'put Board.md Large volume', 'Saved #2')
    check_disk(disk, True, 'Markdown data', 'Database data', 'Large volume', 'Linden')
    require(image_prefix(disk)[RECORDS:RECORDS + SECTOR] == before[RECORDS:RECORDS + SECTOR],
            'Growth replaced a previous DB record')
    with guest(disk, password) as u:
        ask(u, 'fly script run Card', '1 Name Linden', '2 Note Extra')
        lines(u, 'get Board.md', 'Board.md = Large volume')
        lines(u, 'history Board.md', '#2 = Large volume', '#1 = Database data')
        ask(u, 'read Board.md', 'Markdown data')
        stats(u, 1, 2)
    print('LUMADB GROW PASS | independent Notes, LumaFLY, window state and 256 to 512 MiB growth')


def capacity(disk, password):
    with guest(disk, password) as u:
        for i in range(1, LIMIT + 1):
            lines(u, f'put row.{i} Value-{i}', f'Saved #{i}')
        stats(u, LIMIT, LIMIT)
    before = digest(disk)
    with guest(disk, password) as u:
        for command in ('put overflow extra', 'put row.1 changed', 'delete row.1'):
            ask(u, 'db ' + command, 'LumaDB log full.')
        lines(u, 'get overflow', 'Key not found.')
        ask(u, 'fly remember drink MoonTea', 'LumaDB log full.')
        ask(u, 'fly memory drink', 'No matching memory')
        lines(u, 'compact delete absent', 'Key not found.')
        for i in (1, LIMIT // 2, LIMIT):
            lines(u, f'get row.{i}', f'row.{i} = Value-{i}')
        stats(u, LIMIT, LIMIT)
    require(digest(disk) == before, 'Full database allowed another write')
    with guest(disk, password) as u:
        lines(u, 'snapshot', 'Done.')
        ask(u, 'db compact delete row.1', 'Snapshot active.')
        lines(u, 'release', 'Done.')
        lines(u, 'compact delete row.1', 'Compacted.')
        stats(u, LIMIT-1, LIMIT-1)
        lines(u, 'get row.1', 'Key not found.')
        lines(u, 'put replacement new', f'Saved #{LIMIT}')
    with guest(disk, password) as u:
        stats(u, LIMIT, LIMIT)
        lines(u, 'get replacement', 'replacement = new')
        lines(u, f'get row.{LIMIT}', f'row.{LIMIT} = Value-{LIMIT}')
    print(f'LUMADB FULL PASS | {LIMIT} live keys, replay and non-destructive capacity refusal')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy-kernel', type=Path, help='Pre-LumaDB ELF with LumaScript windows')
    parser.add_argument('--full', action='store_true', help='Also fill every record with a distinct key')
    args = parser.parse_args()
    old = args.legacy_kernel.resolve(strict=True) if args.legacy_kernel else None
    with tempfile.TemporaryDirectory(prefix='lumadb-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)
        journal(tmp / 'journal.img', lambda _: secret)
        index(tmp / 'index.img', lambda _: secret)
        localized(tmp / 'locale.img', lambda _: secret)
        diskless(tmp)
        coexistence(tmp / 'growth.img', lambda _: secret, old)
        if args.full:
            capacity(tmp / 'capacity.img', lambda _: secret)
