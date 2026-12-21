"""LumaDB commit boundaries and bank swaps on an offline ARM64 volume."""
import argparse
from functools import partial
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
from test_fly import guest, ask
from test_lumadb import HEADS, RECORDS, END, lines, stats, image_prefix
from test_lumadb_crash import inject
from test_system import require


def test(disk, password, earlier):
    scratch = disk.with_name('empty.img')
    with guest(scratch, password) as u:
        lines(u, 'snapshot', 'Done.')
    image = bytearray(image_prefix(scratch)[:END])
    image[HEADS + 100:RECORDS] = bytes(RECORDS - HEADS - 100)
    inject(scratch, image)
    with guest(scratch, password) as u:
        ask(u, 'db stats', 'Recovered')
        lines(u, 'snapshot', 'Done.')
    with patch.object(boot, 'machine', partial(boot.machine, kernel=earlier) if earlier else boot.machine):
        with guest(disk, password) as u:
            lines(u, 'put K before', 'Saved #1')
            lines(u, 'put Q old', 'Saved #2')
    with guest(disk, password) as u:
        lines(u, 'snapshot', 'Done.')
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db put K cancelled', 'Staged.')
        lines(u, 'rollback', 'Done.')
        lines(u, 'get K', 'K = before')
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db put K after', 'Staged.')
        ask(u, 'db delete Q', 'Staged.')
        ask(u, 'db put New data', 'Staged.')
        lines(u, 'get K', 'K = before')
        lines(u, 'get New', 'Key not found.')
        pre = image_prefix(disk)
        lines(u, 'commit', 'Done.')
        post = image_prefix(disk)
        lines(u, 'get K', 'K = after')
        lines(u, 'at K', 'K = before')
        lines(u, 'at Q', 'Q = old')
        lines(u, 'at New', 'Key not found.')
        ask(u, 'db compact', 'Snapshot active.')
    # All sectors arrived, neither publication point did.
    pending = bytearray(post[:END])
    pending[HEADS:RECORDS] = pre[HEADS:RECORDS]
    inject(disk, pending)
    with guest(disk, password) as u:
        stats(u, 2, 2)
        lines(u, 'get K', 'K = before')
        lines(u, 'get Q', 'Q = old')
        lines(u, 'get New', 'Key not found.')
    inject(disk, post[:END])
    with guest(disk, password) as u:
        lines(u, 'get K', 'K = after')
        lines(u, 'get Q', 'Key not found.')
        lines(u, 'get New', 'New = data')
        lines(u, 'at Q', 'Q = old')
        lines(u, 'release', 'Done.')
        pre = image_prefix(disk)
        lines(u, 'compact', 'Compacted.')
        post = image_prefix(disk)
        stats(u, 2, 2)
        lines(u, 'history K', '#1 = after')
    require(pre[RECORDS:RECORDS+5*512] == post[RECORDS:RECORDS+5*512], 'Source bank modified')
    # Never publish an incomplete copy. Then test a single new head against
    # a valid old one with a greater record count.
    pending = bytearray(post[:END])
    pending[HEADS:RECORDS] = pre[HEADS:RECORDS]
    inject(disk, pending)
    with guest(disk, password) as u:
        stats(u, 2, 5)
    pending[HEADS:HEADS+512] = post[HEADS:HEADS+512]
    inject(disk, pending)
    with guest(disk, password) as u:
        stats(u, 2, 2)
        ask(u, 'db stats', 'Epoch 1', 'Recovered')
        lines(u, 'get K', 'K = after')
        lines(u, 'delete K', 'Deleted #3')
        lines(u, 'delete New', 'Deleted #4')
        lines(u, 'compact', 'Compacted.')
        lines(u, 'snapshot', 'Done.')
        lines(u, 'begin', 'Transaction open.')
        for i in range(16):
            ask(u, f'db put k{i} v{i}', 'Staged.')
        ask(u, 'db put extra bad', '16 different keys')
        lines(u, 'commit', 'Done.')
        lines(u, 'at k0', 'Key not found.')
        lines(u, 'release', 'Done.')
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db delete k0', 'Staged.')
    with guest(disk, password) as u:
        stats(u, 16, 16)
        lines(u, 'get k0', 'k0 = v0')
        lines(u, 'get k15', 'k15 = v15')
        lines(u, 'get extra', 'Key not found.')
        ask(u, 'db stats', 'Epoch 2')
    print('TRANSACTION PASS | snapshot reboot, abort, 16 changes, unpublished batch and two bank swaps')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--v01', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumadb-transactions-') as name:
        secret = secrets.token_hex(18)
        test(Path(name)/'test.img', lambda _: secret, args.v01.resolve() if args.v01 else None)
