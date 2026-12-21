"""Restart real offline guests after kill, and replay deterministic torn-sector images."""
from pathlib import Path
import os
import secrets
import tempfile

import boot
import launch
from test_fly import PROMPT, ask, guest
from test_system import require
from test_vault import digest
from test_lumadb import HEADS, RECORDS, SECTOR, lines

A = HEADS
B = HEADS + 4096
SECOND = RECORDS + SECTOR


def stop_after_ack(disk, password):
    with launch.volume(disk, password) as (actual, key, _, publish):
        args = boot.machine(tmp=disk.parent) + launch.drive(actual) + ['-display', 'none']
        with launch.running(args, disk.parent, key) as u:
            u.until(b'READY h help')
            publish()
            u.send(b'o')
            u.until(PROMPT)
            ask(u, 'note Keep.md Independent', 'Note saved')
            lines(u, 'put state first', 'Saved #1')
            # No exit command, QEMU monitor shutdown or guest cleanup.
            u.p.kill()
            require(u.p.wait(timeout=10) < 0, 'Expected abrupt QEMU termination')
    with guest(disk, password) as u:
        lines(u, 'get state', 'state = first')
        ask(u, 'read Keep.md', 'Independent')
    print('LUMADB KILL PASS | fully acknowledged data recovered without shutdown')


def region(disk):
    with disk.open('rb') as f:
        return f.read(SECOND + SECTOR)


def inject(disk, data):
    with disk.open('r+b') as f:
        f.seek(A)
        f.write(data[A:])
        f.flush()
        os.fsync(f.fileno())


def crash_cuts(disk, password):
    stop_after_ack(disk, password)
    before = region(disk)
    with guest(disk, password) as u:
        lines(u, 'put state second', 'Saved #2')
    after = region(disk)
    # With matching heads, the next publication following a boot uses A first.
    # Recreate exact cuts from real encrypted sectors without decoding them.
    for record, a, b, expected in [(129, 0, 0, 'first'), (512, 0, 0, 'first'),
                                    (512, 207, 0, 'first'), (512, 512, 0, 'second'),
                                    (512, 512, 252, 'second')]:
        image = bytearray(before)
        for pos, n in [(SECOND, record), (A, a), (B, b)]:
            image[pos:pos+n] = after[pos:pos+n]
        inject(disk, image)
        prior = digest(disk)
        with guest(disk, password) as u:
            ask(u, 'db stats', 'Recovered')
            lines(u, 'get state', 'state = ' + expected)
        require(digest(disk) == prior, 'Read-only recovery changed the disk')
    print('LUMADB CUTS PASS | partial record, no head, torn first, old peer, torn peer')

    # A committed record that no longer validates must never be treated as
    # an uncommitted tail. The normal LumaFS namespace stays available.
    for broken in (RECORDS + 91, SECOND + 505, (A + 47, B + 51)):
        image = bytearray(after)
        for pos in broken if isinstance(broken, tuple) else (broken,):
            image[pos] ^= 1
        inject(disk, image)
        prior = digest(disk)
        with guest(disk, password) as u:
            ask(u, 'db get state', 'LumaDB log damaged.')
            ask(u, 'db put state unsafe', 'LumaDB log damaged.')
            ask(u, 'read Keep.md', 'Independent')
        require(digest(disk) == prior, 'Damaged log was overwritten')
    # Reuse only the unpublished slot. The original prefix remains intact.
    image = bytearray(before)
    image[SECOND:SECOND+157] = after[SECOND:SECOND+157]
    inject(disk, image)
    with guest(disk, password) as u:
        lines(u, 'put state replaced', 'Saved #2')
    with guest(disk, password) as u:
        lines(u, 'history state', '#2 = replaced', '#1 = first')
    require(region(disk)[RECORDS:SECOND] == before[RECORDS:SECOND], 'Changed the valid prefix')
    print('LUMADB INTEGRITY PASS | failed closed on damage, reused interrupted tail after restart')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumadb-recovery-') as name:
        secret = secrets.token_hex(18)
        crash_cuts(Path(name) / 'crash.img', lambda _: secret)
