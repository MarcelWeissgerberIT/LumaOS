"""Resume the public change stream on a disposable offline guest."""
from pathlib import Path
import secrets
import tempfile

from test_fly import guest, ask
from test_lumadb import lines
from test_system import require
from test_vault import digest


def test(disk, password):
    with guest(disk, password) as u:
        lines(u, 'cursor', 'db changes 0 0')
        lines(u, 'changes', 'No changes.')
        lines(u, 'begin', 'Transaction open.')
        for name in 'abcde':
            ask(u, 'db put ' + name + ' ready', 'Staged.')
        lines(u, 'changes 0 0', 'No changes.')
        lines(u, 'commit', 'Done.')
        lines(u, 'changes', '#1 put a', '#2 put b', '#3 put c', '#4 put d', 'db changes 0 4')
        lines(u, 'delete a', 'Deleted #6')
        ask(u, 'fly remember private Hidden', 'Remembered')
        ask(u, 'fly script new Card form db', 'Card.md')
        ask(u, 'fly script input Card 1 PrivateInput', 'PrivateInput')
        lines(u, 'cursor', 'db changes 0 18')
        lines(u, 'put a back', 'Saved #19')
    before = digest(disk)
    with guest(disk, password) as u:
        lines(u, 'changes 0 4', '#5 put e', '#6 delete a', '#19 put a', 'db changes 0 19')
        lines(u, 'changes 0 19', 'No changes.')
        for wrong in ('1 0', '0 20', '0 -1', '0', '0 1 1', '18446744073709551616 0'):
            ask(u, 'db changes ' + wrong, 'Invalid or expired cursor')
    require(digest(disk) == before, 'Polling wrote to the guest disk')
    with guest(disk, password) as u:
        lines(u, 'compact', 'Compacted.')
        ask(u, 'db changes 0 1', 'Invalid or expired cursor')
        lines(u, 'changes', '#1 put b', '#2 put c', '#3 put d', '#4 put e', 'db changes 1 4')
        lines(u, 'changes 1 4', '#17 put a', 'db changes 1 17')
    print('LUMADB STREAM PASS | committed events, privacy, restart, pagination and cursor expiry')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumadb-changes-') as name:
        secret = secrets.token_hex(18)
        test(Path(name)/'events.img', lambda _: secret)
