"""Check the fixed Markdown note and optionally open disks created by an old kernel."""
import argparse
from functools import partial
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import desktop
from guest import Guest
import test_persistence as exfat
from test_persistence import require
import test_vault as vault


def blank(image, size):
    with image.open('xb') as disk:
        disk.truncate(size)


def fresh(tmp):
    image = tmp / 'vault.raw'
    key = secrets.token_bytes(32)
    blank(image, vault.SIZE)
    vault.run(image, key, b'p', 'STORAGE NEW', 'STORAGE SAVED note bytes=0xb')
    original = vault.digest(image)
    vault.run(image, key, b'onote NoTe.md Conflict\rexit\rp', 'STORAGE OPEN',
              'Could not create the item', 'STORAGE READ PASS note bytes=0xb')
    require(vault.digest(image) == original, 'Name conflict changed the volume')
    image.unlink()
    print('MARKDOWN VAULT PASS | fixed NOTE.MD survives restart and rejects a conflicting user file')


def classic(tmp, kernel):
    # Use the old Files app to create an actual user NOTE.MD alongside NOTE.TXT.
    image = tmp / 'disk.raw'
    blank(image, exfat.SIZE)
    with patch.object(exfat, 'KERNEL', kernel):
        exfat.boot(image, 'NEW', 'SAVED note bytes=0xb')
    (tmp / 'screen.raw').write_bytes(desktop.pixels.raster(desktop.PNG))
    args = desktop.machine(image)
    args[args.index('-kernel') + 1] = str(kernel)
    with Guest(args, tmp) as vm:
        vm.wait('READY desktop')
        vm.key('f4')
        vm.wait('WM OPEN id=0x4')
        vm.key('n')
        vm.type('NOTE.MD')
        desktop.file_action(vm, 'ret', 6)
        vm.key('down')
        desktop.file_action(vm, 'ret', 5)
        vm.type('ExistingUserFile')
        desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), 'WM SAVED bytes=0x10')
    raw = image.read_bytes()
    require(raw[exfat.STATE:exfat.STATE+8] == b'LUMAST04', 'Expected a legacy disk')
    exfat.boot(image, 'OPEN', 'READ PASS note bytes=0xb')
    require(image.read_bytes() == raw, 'Reading the legacy disk changed it')
    # Saving the fixed note with the new kernel must keep the original
    # volume profile and leave the unrelated note readable by both kernels.
    with Guest(desktop.machine(image), tmp) as vm:
        vm.wait('READY desktop')
        vm.key('f2')
        vm.wait('WM OPEN id=0x1')
        vm.type('!')
        desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), 'WM SAVED bytes=0xc')
    edited = image.read_bytes()
    require(edited[exfat.NOTE:exfat.NOTE+12] == exfat.SAMPLE + b'!', 'Legacy save')
    require(edited[exfat.INDEX:] == raw[exfat.INDEX:], 'Legacy save changed user files')
    with patch.object(exfat, 'KERNEL', kernel):
        exfat.boot(image, 'OPEN', 'READ existing note preserved')
    for marker in (b'LUMAMD01', b'LUMAST05', bytes(8)):
        changed = bytearray(raw)
        changed[exfat.STATE:exfat.STATE+8] = marker
        exfat.unchanged(image, changed)
    image.write_bytes(raw)
    print('LEGACY EXFAT PASS | old note, user NOTE.MD, inconsistent headers rejected')
    return image


def encrypted(tmp, kernel, source):
    image = tmp / 'vault.raw'
    key = secrets.token_bytes(32)
    blank(image, vault.SIZE)
    with patch.object(boot, 'machine', partial(boot.machine, kernel=kernel)):
        vault.run(image, key, b'ponote NOTE.MD ExistingUserFile\rexit\r',
                  'STORAGE NEW', 'STORAGE SAVED note bytes=0xb', 'Note saved')
    for migrate in (False, True):
        if migrate:
            image.unlink()
            blank(image, vault.SIZE)
        before = vault.digest(source)
        expected = 'VAULT IMPORT PASS' if migrate else 'STORAGE OPEN'
        vault.run(image, key, b'poread NOTE.MD\rnote Fresh.md NewFile\rexit\r', expected,
                  'STORAGE READ PASS note bytes=0xb', 'ExistingUserFile', 'Note saved', migrate=migrate)
        require(vault.digest(source) == before, 'Changed source disk')
        original = vault.digest(image)
        vault.run(image, key, b'poread NOTE.MD\rread Fresh.md\rexit\r', 'STORAGE OPEN',
                  'STORAGE READ PASS note bytes=0xb', 'ExistingUserFile', 'NewFile')
        require(vault.digest(image) == original, 'Reading the vault changed it')
    print('LEGACY VAULT PASS | encrypted disk and classic import, both notes survive a new write')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy-kernel', type=Path, help='Pre-Markdown kernel.elf (e.g. 222920c)')
    kernel = parser.parse_args().legacy_kernel
    with tempfile.TemporaryDirectory(prefix='lumafs-markdown-') as name:
        tmp = Path(name)
        fresh(tmp)
        if kernel:
            kernel = kernel.resolve(strict=True)
            encrypted(tmp, kernel, classic(tmp, kernel))


if __name__ == '__main__':
    main()
