"""Upgrade one disposable encrypted disk through the LumaDB milestones."""
import argparse
from contextlib import contextmanager
from functools import partial
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import launch
from test_fly import guest, ask
from test_lumadb import lines
from test_vault import digest
from test_system import require


def upgrade(disk, password, kernels):
    @contextmanager
    def stage(version):
        kernel = kernels.get(version)
        target = partial(boot.machine, kernel=kernel) if kernel else boot.machine
        with patch.object(boot, 'machine', target), guest(disk, password) as u:
            ask(u, 'db stats', 'LumaDB ' + version)
            yield u

    with stage('0.1') as u:
        ask(u, 'note Anchor.md Original', 'Note saved')
        ask(u, 'fly remember editor Vim', 'Remembered')
        lines(u, 'put state draft', 'Saved #1')
        lines(u, 'put grocery Buy bread and milk', 'Saved #2')
    with stage('0.2') as u:
        lines(u, 'snapshot', 'Done.')
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db put state ready', 'Staged.')
        ask(u, 'db put status new', 'Staged.')
        lines(u, 'commit', 'Done.')
    with stage('0.3') as u:
        lines(u, 'at state', 'state = draft')
        ask(u, 'fly script new Card form db', '[LumaDB]')
        ask(u, 'fly script input Card 1 Linden', '1 Name Linden')
    with stage('0.4') as u:
        ask(u, 'fly memory editor', 'editor = Vim')
        ask(u, 'fly remember drink coffee', 'Remembered')
        lines(u, 'changes 0 4', 'No changes.')
        ask(u, 'note New.md Updated', 'Note saved')
    with stage('0.5') as u:
        ask(u, 'db search Einkaufsliste', 'grocery = Buy bread and milk')
        ask(u, 'fly recall Getraenk', 'drink = coffee')
        ask(u, 'fly recall Texteditor', 'editor = Vim')
    if '1.0' in kernels:
        with stage('1.0') as u:
            lines(u, 'at state', 'state = draft')
    if '1.1' in kernels:
        with patch.object(launch, 'volume', partial(launch.volume, expand=True)), stage('1.1') as u:
            lines(u, 'at state', 'state = draft')
            ask(u, 'db stats', 'Maximum 2097152')
    with patch.object(launch, 'volume', partial(launch.volume, expand=True)), stage('1.2') as u:
        ask(u, 'db stats', 'Maximum 2097152')
        lines(u, 'history state', '#3 = ready', '#1 = draft')
        lines(u, 'at state', 'state = draft')
        lines(u, 'at status', 'Key not found.')
        lines(u, 'release', 'Done.')
        lines(u, 'compact', 'Compacted.')
    before = digest(disk)
    with stage('1.2') as u:
        lines(u, 'list', 'grocery', 'state', 'status')
        lines(u, 'get state', 'state = ready')
        ask(u, 'db search Einkaufsliste', 'grocery = Buy bread and milk')
        ask(u, 'fly recall Getraenk', 'drink = coffee')
        ask(u, 'fly memory editor', 'editor = Vim')
        ask(u, 'fly script run Card', '1 Name Linden')
        ask(u, 'read Anchor.md', 'Original')
        ask(u, 'read New.md', 'Updated')
    require(digest(disk) == before, 'Read-only reboot changed the upgraded volume')
    print('LUMADB UPGRADE PASS | 0.1 through 1.2, snapshot, app, facts, search, files and compaction')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    versions = ('0.1', '0.2', '0.3', '0.4', '0.5')
    parser.add_argument('--v10', type=Path, help='Also open the previous volume in the 1.0 kernel')
    parser.add_argument('--v11', type=Path, help='Upgrade the test image in the 1.1 kernel')
    parser.add_argument('kernels', type=Path, nargs=5, help='ELFs in order from 0.1 through 0.5')
    args = parser.parse_args()
    targets = {v: p.resolve(strict=True) for v, p in zip(versions, args.kernels)}
    if args.v11:
        targets['1.1'] = args.v11.resolve(strict=True)
    if args.v10:
        targets['1.0'] = args.v10.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix='lumadb-upgrade-') as name:
        secret = secrets.token_hex(18)
        upgrade(Path(name) / 'disk.img', lambda _: secret, targets)
