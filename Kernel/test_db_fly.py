"""Private LumaFLY batches on disposable, offline ARM64 guests."""
import argparse
from functools import partial
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
from test_fly import ask, guest
from test_fly_storage import check_disk
from test_lumadb import END, HEADS, RECORDS, SECTOR, image_prefix, lines
from test_system import require
from test_vault import digest


def restore(disk, offset, data):
    # Only called with the guest stopped. All bytes come from the same
    # disposable volume before or after a real transaction.
    with disk.open('r+b') as f:
        f.seek(offset)
        f.write(data)


def private_batch(disk, password):
    with guest(disk, password) as u:
        ask(u, 'note Anchor.md Kept', 'Note saved')
        ask(u, 'db stats', 'Keys 0', 'Records 0/')
        empty = image_prefix(disk)
        ask(u, 'fly remember drink MoonTea', 'Remembered')
        ask(u, 'db stats', 'Keys 0', 'Records 11/')
        lines(u, 'list', 'No matching keys.')
        lines(u, 'changes', 'No changes.')
        lines(u, 'history drink', 'Key not found.')
    first = image_prefix(disk)
    end = RECORDS + 11 * SECTOR
    require(first[:HEADS] == empty[:HEADS] and first[end:] == empty[end:],
            'Initial memory batch rewrote unrelated records or the vault')
    # Crash in the middle of the initial batch, before the head publication.
    cut = RECORDS + 5 * SECTOR + 129
    restore(disk, HEADS, empty[HEADS:RECORDS] + first[RECORDS:cut] + empty[cut:end])
    before = digest(disk)
    with guest(disk, password) as u:
        ask(u, 'db stats', 'Records 0/', 'Recovered')
        ask(u, 'fly memory drink', 'No matching')
        ask(u, 'read Anchor.md', 'Kept')
    require(digest(disk) == before, 'Replaying a partial memory batch wrote to disk')
    restore(disk, HEADS, first[HEADS:end])
    with guest(disk, password) as u:
        ask(u, 'fly memory drink', 'drink = MoonTea')
        lines(u, 'begin', 'Transaction open.')
        ask(u, 'db put drink Staged', 'Staged')
        ask(u, 'fly remember drink Moontea', 'updated')
        lines(u, 'rollback', 'Done.')
        lines(u, 'get drink', 'Key not found.')
        ask(u, 'db stats', 'Records 12/')
        delta = image_prefix(disk)
        require(first[RECORDS:end] == delta[RECORDS:end]
                and first[end:end + SECTOR] != delta[end:end + SECTOR]
                and first[end + SECTOR:] == delta[end + SECTOR:],
                'Expected a single new record for a one-byte change')
        ask(u, 'fly remember drink Moontea', 'updated')
        require(image_prefix(disk) == delta, 'A no-op appended a record')
        ask(u, 'My favorite editor is Helix.', 'editor = Helix')
        ask(u, 'fly every 1w MoonTask', 'MoonTask')
        ask(u, 'fly why', 'editor = Helix')
        lines(u, 'changes', 'No changes.')
        before_forget = image_prefix(disk)
        ask(u, 'fly forget editor', 'skip this item')
    after_forget = image_prefix(disk)
    check_disk(disk, False, 'MoonTea', 'Moontea', 'MoonTask', 'Helix')
    # All new slots on disk, still the old heads. Fact, attribution and
    # exclusion must be read from one generation, never mixed.
    restore(disk, HEADS, before_forget[HEADS:RECORDS])
    with guest(disk, password) as u:
        ask(u, 'db stats', 'Recovered')
        ask(u, 'fly memory editor', 'editor = Helix')
        ask(u, 'fly why', 'editor = Helix')
    restore(disk, HEADS, after_forget[HEADS:RECORDS])
    with guest(disk, password) as u:
        ask(u, 'fly memory editor', 'No matching')
        ask(u, 'fly why', 'Nothing learned')
        ask(u, 'My favorite editor is Vim', 'Excluded')
        ask(u, 'fly memory drink', 'drink = Moontea')
        lines(u, 'get drink', 'Key not found.')
        ask(u, 'db put drink Public', 'Saved')
        lines(u, 'get drink', 'drink = Public')
        changes = ask(u, 'db changes', 'put drink')
        require(changes.count('#') == 1, 'Private entries exposed in the change stream')
        ask(u, 'fly memory drink', 'drink = Moontea')
        ask(u, 'fly forget all', 'Tasks are unchanged')
        lines(u, 'compact', 'Compacted.')
    before = digest(disk)
    with guest(disk, password) as u:
        ask(u, 'db stats', 'Keys 1', 'Records 12/')
        lines(u, 'get drink', 'drink = Public')
        lines(u, 'list', 'drink')
        ask(u, 'fly memory', 'Nothing saved')
        ask(u, 'My favorite editor is Vim', 'Excluded')
        ask(u, 'fly agenda 1', 'MoonTask')
        ask(u, 'read Anchor.md', 'Kept')
    require(digest(disk) == before, 'Read-only operations rewrote the volume')
    print('LUMADB FLY PASS | atomic deltas, journal isolation, forgetting and compaction')


def migrate(disk, password, kernel):
    with patch.object(boot, 'machine', partial(boot.machine, kernel=kernel)):
        with guest(disk, password) as u:
            ask(u, 'create a project Orbit', 'Project created')
            ask(u, 'fly remember drink LegacyTea', 'Remembered')
            ask(u, 'My favorite editor is Vim', 'editor = Vim')
            ask(u, 'fly every 1w LegacyTask', 'LegacyTask')
    original = image_prefix(disk)
    require(not any(original[HEADS:END]), 'Use a kernel from before LumaDB integration')
    before = digest(disk)
    with guest(disk, password) as u:
        ask(u, 'fly project', 'Orbit')
        ask(u, 'fly memory drink', 'drink = LegacyTea')
        ask(u, 'fly why', 'editor = Vim')
        ask(u, 'fly agenda 1', 'LegacyTask')
        ask(u, 'db stats', 'Records 0/')
    require(digest(disk) == before, 'Reading old LumaFLY data migrated the volume')
    with guest(disk, password) as u:
        ask(u, 'fly forget drink', 'removed')
        ask(u, 'db stats', 'Records 11/')
    with guest(disk, password) as u:
        ask(u, 'fly project', 'Orbit')
        ask(u, 'fly memory drink', 'No matching')
        ask(u, 'fly why', 'editor = Vim')
        ask(u, 'fly agenda 1', 'LegacyTask')
        ask(u, 'note Current.md Kept', 'Note saved')
    # The next file commit retires the legacy page. Losing the whole DB
    # region afterwards must not make the deleted legacy fact visible.
    restore(disk, HEADS, original[HEADS:END])
    before = digest(disk)
    with guest(disk, password) as u:
        ask(u, 'db stats', 'Records 0/')
        ask(u, 'fly memory drink', 'db stats')
        ask(u, 'read Current.md', 'Kept')
    require(digest(disk) == before, 'Unavailable private state overwrote the volume')
    print('LUMADB FLY MIGRATION PASS | pre-DB volume, lazy conversion and retired legacy state')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy-kernel', type=Path, help='Pre-LumaDB ELF with LumaFLY')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumadb-fly-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)
        private_batch(tmp / 'private.img', lambda _: secret)
        if args.legacy_kernel:
            migrate(tmp / 'legacy.img', lambda _: secret, args.legacy_kernel.resolve(strict=True))
