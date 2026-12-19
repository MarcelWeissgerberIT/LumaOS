"""Reproduzierbare Tests für die LumaFS-RAM-Kopie und optional den macOS-Treiber."""
import argparse
from pathlib import Path
import plistlib
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
MIB = 1024 * 1024
BLOCK = 2 * MIB


def require(condition, reason):
    if not condition:
        raise SystemExit('FAIL ' + reason)


def run(action, path, denied=False):
    proc = subprocess.run([sys.executable, str(ROOT / 'volume.py'), action, str(path)],
                          capture_output=True, text=True, timeout=100)
    if denied:
        require(proc.returncode != 0 and 'LUMAFS IMPORT DENIED' in proc.stderr,
                'damaged image not rejected by the guest: ' + proc.stderr)
    else:
        require(proc.returncode == 0 and 'PASS' in proc.stdout, proc.stderr)


def inspect(index, data):
    require(len(index) == 144 and len(data) == 3 * BLOCK, 'file sizes')
    require(struct.unpack_from('<8sQQQ', index) == (b'LUMAFS01', 8 << 30, BLOCK, 3), 'header')
    for i, offset in enumerate((0, (4 << 30) + BLOCK, (8 << 30) - BLOCK)):
        logical, loc, s1, s2 = struct.unpack_from('<QQQQ', index, 48 + i*32)
        require(offset == logical and loc == BLOCK*i, 'offset mismatch')
        a = b = 0
        for j, (word,) in enumerate(struct.iter_unpack('<Q', data[loc:loc+BLOCK])):
            require(word == (64 << 30) + offset + 8*j + 0x3c003c003c003c00, 'incorrect word')
            a += word
            b += a
        require(a % 2**64 == s1 and b % 2**64 == s2, 'block sums')


def check_folder(folder):
    for name, size in [('MODEL.IDX', 144), ('WEIGHTS.BIN', 3*BLOCK), ('README.TXT', 140)]:
        path = folder / name
        require(not path.is_symlink() and path.is_file() and path.stat().st_size == size,
                'unexpected file: ' + name)
    index = (folder / 'MODEL.IDX').read_bytes()
    data = (folder / 'WEIGHTS.BIN').read_bytes()
    require('LumaFS' in (folder / 'README.TXT').read_text(), 'missing text')
    inspect(index, data)


def mac_check(path):
    # Nur das von diesem Test erzeugte Abbild einbinden, ausschließlich lesend.
    for mount in (False, True):
        flags = [] if mount else ['-nomount']
        result = subprocess.check_output(['hdiutil', 'attach', '-plist', '-readonly', '-nobrowse',
                                          *flags, '-imagekey', 'diskimage-class=CRawDiskImage', str(path)])
        entities = plistlib.loads(result)['system-entities']
        device = entities[0]['dev-entry']
        try:
            if not mount:
                subprocess.run(['/sbin/fsck_exfat', '-n', device], check=True, stdout=subprocess.PIPE)
                print('macOS fsck_exfat -n | PASS')
            else:
                folder = Path(next(e['mount-point'] for e in entities if 'mount-point' in e))
                check_folder(folder)
                print('macOS read-only mount | PASS | 3 files | 786432 words OK')
        finally:
            subprocess.run(['hdiutil', 'detach', device], check=True, stdout=subprocess.PIPE)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mac', action='store_true', help='Mit macOS schreibgeschützt prüfen')
    parser.add_argument('--mounted', type=Path, help='Bereits eingebundenes Beispiel lesen')
    args = parser.parse_args()
    if args.mounted is not None:
        if args.mac:
            parser.error('Bitte nur einen Prüfmodus auswählen')
        check_folder(args.mounted)
        print('Mounted LumaFS sample | PASS | 3 files | 786432 words OK')
        return
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / 'test.img'
        run('export', path)
        image = path.read_bytes()
        require(len(image) == 32 * MIB, 'image size')
        inspect(image[4*BLOCK:4*BLOCK + 144], image[BLOCK:4*BLOCK])
        run('check', path)
        require(image == path.read_bytes(), 'import modified input')
        print('LumaFS export and import | PASS | 32 MiB | 786432 words OK')
        if args.mac:
            mac_check(path)
        # Primär-/Reserve-Bootsektor, Bitmap, Block, Index und dessen Summen.
        for at in (3, 12*512+3, BLOCK-3*4096, 2*BLOCK+9, 4*BLOCK+56, 4*BLOCK+32):
            changed = bytearray(image)
            changed[at] ^= 1
            path.write_bytes(changed)
            run('check', path, denied=True)
        print('LumaFS rejection | PASS | 6 altered images rejected by kernel')


if __name__ == '__main__':
    main()
