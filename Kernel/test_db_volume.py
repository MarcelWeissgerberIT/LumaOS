"""Sparse disk publication and upgrades in offline ARM64 guests."""
import argparse
from contextlib import contextmanager
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import launch
from llm.gguf_fixture import fixture
from test_fly import PROMPT, ask
from test_lumadb import RECORDS
from test_system import require
from test_vault import digest, toggle


@contextmanager
def console(actual, key, kernel=boot.KERNEL):
    args = boot.machine(tmp=actual.parent, kernel=kernel) + launch.drive(actual) + ['-display', 'none']
    require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline test')
    with launch.running(args, actual.parent, key) as u:
        u.until(b'READY h help')
        u.send(b'o')
        u.until(PROMPT)
        yield u


def expanded(disk):
    info = disk.stat()
    require(info.st_size == launch.EXPANDED_VAULT + launch.HEADER, 'Incorrect disk geometry')
    require(info.st_mode & 0o077 == 0, 'Non-private disk')
    with disk.open('rb') as src:
        prefix = src.read(launch.HEADER + 8)
    require(prefix[40:48] == launch.DB_MARK and prefix[launch.HEADER:] == b'LVAULT07',
            'Missing published host marker or guest upgrade')
    require(boot.flag(launch.DB_UPGRADE, 1)[1] not in launch.drive(disk), 'Repeated upgrade')
    return info.st_blocks * 512


def refused(disk, password):
    before = disk.stat()
    original = digest(disk)
    try:
        with launch.volume(disk, password, expand=True) as (actual, key, _, _):
            with console(actual, key):
                raise RuntimeError('Guest accepted invalid upgrade')
    except ValueError as exc:
        require('abgewiesen' in str(exc), f'Unexpected refusal: {exc}')
    require(disk.stat().st_ino == before.st_ino and digest(disk) == original,
            'Failed migration replaced or modified the source')
    require(not actual.exists(), 'Temporary image survived a rejected upgrade')


def migrate(disk, password, previous, large):
    with launch.volume(disk, password, large=large) as (actual, key, _, publish):
        with console(actual, key, previous) as u:
            publish()
            ask(u, 'note Anchor.md Original', 'Note saved')
            ask(u, 'db put state draft', 'Saved #1')
            ask(u, 'db snapshot', 'Done.')
            ask(u, 'db put state ready', 'Saved #2')
            ask(u, 'fly remember editor Vim', 'Remembered')

    before = disk.stat()
    refused(disk, lambda _: secrets.token_hex(18))
    # Check committed data and the legacy tail beyond read-ahead.
    for pos in (RECORDS + 91, RECORDS + 100 * 512 + 91):
        toggle(disk, pos)
        try:
            refused(disk, password)
        finally:
            toggle(disk, pos)

    # No user writes during migration. The old 256 MiB filesystem header
    # still has to be converted before the private copy can replace it.
    with launch.volume(disk, password, expand=True) as (actual, key, new, publish):
        require(not new and actual != disk, 'Expected a private working copy')
        flags = launch.drive(actual)
        require(boot.flag(launch.DB_UPGRADE, 1)[1] in flags, 'Missing migration flag')
        require((boot.flag(0xc300c058, 1)[1] in flags) == (not large), 'Incorrect migration source')
        with console(actual, key) as u:
            ask(u, 'db get state', 'state = ready')
            ask(u, 'db at state', 'state = draft')
            ask(u, 'fly memory editor', 'editor = Vim')
            ask(u, 'read Anchor.md', 'Original')
            require(disk.stat().st_ino == before.st_ino, 'Migration published early')
            publish()
    require(disk.stat().st_ino != before.st_ino, 'Working copy was not published')
    allocated = expanded(disk)
    with launch.volume(disk, password) as (actual, key, _, _):
        with console(actual, key) as u:
            ask(u, 'db at state', 'state = draft')
            ask(u, 'db release', 'Done.')
            ask(u, 'db put state live', 'Saved')
            ask(u, 'read Anchor.md', 'Original')
    print(f'DB DISK UPGRADE PASS | {512 if large else 256} MiB, refusal, snapshot, restart, '
          f'{allocated} allocated bytes')


def fresh(disk, password):
    def session(uart, terminal):
        require(terminal, 'Expected the console')
        uart.until(PROMPT)
        ask(uart, 'db put state fresh', 'Saved #1')
        ask(uart, 'db get state', 'state = fresh')

    with patch.object(launch, 'relay', side_effect=session) as relay:
        launch.start(launch.options(True).parse_args(['--language', 'en']), disk, password)
        relay.assert_called_once()
    allocated = expanded(disk)

    # Transfers reopen an expanded volume without changing its layout.
    source = disk.parent / 'Sample.md'
    source.write_text('# A document\n')
    copy = disk.parent / 'Export.md'
    for opts in (['--import-file', str(source)], ['--export-file', source.name, '--to', str(copy)]):
        launch.start(launch.options().parse_args(opts), disk, password)
    require(source.read_bytes() == copy.read_bytes(), 'File changed during transfer')

    # Exercise simultaneous model and storage DMA using synthetic weights.
    model = disk.parent / 'sample.gguf'
    model.write_bytes(fixture()[0])
    with launch.volume(disk, password) as (actual, key, _, _):
        args = boot.machine(model, 2, tmp=disk.parent) + launch.drive(actual) + ['-display', 'none']
        with launch.running(args, disk.parent, key) as u:
            u.until(b'READY h help')
            u.send(b'o')
            u.until(PROMPT)
            ask(u, 'db get state', 'state = fresh')
            ask(u, 'ask Hi', 'gelb gelb')
            ask(u, 'db put state model', 'Saved')
            ask(u, 'db get state', 'state = model')

    # A truncated copy of an expanded file must not masquerade as 512 MiB.
    with disk.open('r+b') as dst:
        dst.truncate(launch.LARGE_VAULT + launch.HEADER)
    try:
        with launch.volume(disk, password):
            raise RuntimeError('Accepted a truncated database volume')
    except ValueError as exc:
        require('LumaFS-Kopf' in str(exc), f'Unexpected truncation error: {exc}')
    print(f'DB DISK NEW PASS | automatic expansion, transfer, GGUF, truncation, '
          f'{allocated} allocated bytes')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--v10', type=Path, help='Use a LumaDB 1.0 kernel to prepare both legacy images')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumadb-volume-') as name:
        root = Path(name)
        secret = secrets.token_hex(18)
        previous = args.v10.resolve(strict=True) if args.v10 else boot.KERNEL
        fresh(root / 'new.img', lambda _: secret)
        for large in (False, True):
            migrate(root / 'old-{}.img'.format(large), lambda _: secret, previous, large)
