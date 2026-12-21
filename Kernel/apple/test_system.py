"""Start the J713 RAM system without a virtual drive or other OS services."""
import json
import os
import struct
import tempfile
from pathlib import Path

import test as board
from test import require
from test_air import check_scene, check_clock, compare_rgb
from test_mtp import exercise
from test_mtp_tree import make_tree, HANDOVER

IMAGE = board.IMAGE.with_name('LumaSystem.macho')
INIT = IMAGE.with_name('init.bin')
HOME = IMAGE.with_name('home.bin')
MIB = 1 << 20
PAGE = 16384
DISK = 32 * MIB
ROOT = 2 * MIB - 4096


def system_data():
    raw = IMAGE.read_bytes()
    _, offset = board.parse(raw)
    return offset, len(raw)


def fixture(**opts):
    return board.air_fixture(system_data=system_data(), **opts)


def volume(f, data, capture=False):
    """Decode exFAT independently of the guest and verify the actual contents."""
    require(len(data) == DISK and data[3:11] == b'EXFAT   ', 'volume signature')
    require(struct.unpack_from('<Q', data, 72)[0] * 512 == DISK, 'sector count')
    require(data[12*512+3:12*512+11] == b'EXFAT   ', 'backup boot sector')
    require(data[106:108] == bytes(2), 'dirty volume')
    files = {}
    next_cluster = 5
    for i in range(4):
        at = ROOT + 96 + i*96
        require(data[at:at+2] == b'\x85\x02' and data[at+32] == 0xc0
                and data[at+64] == 0xc1, 'entry set')
        name = data[at+66:at+66+2*data[at+35]].decode('utf-16le')
        first, length = struct.unpack_from('<IQ', data, at+52)
        require(first == next_cluster and 0 < length <= PAGE and name not in files,
                'directory order, file length or duplicate')
        next_cluster += (length + 4095) // 4096
        start = 2*MIB + (first-5)*4096
        files[name] = data[start:start+length]
    require(data[ROOT+480] == 0, 'unexpected extra file')
    lang = os.environ.get('LUMA_LANG', 'en')
    catalog = Path(__file__).resolve().parents[1] / 'locales' / lang / 'boot.json'
    title = json.loads(catalog.read_text())['AIR_SYSTEM'].encode()
    report = f"# LumaOS\n\n- RAM {f['ram'] >> 30} GiB\n- LumaFS RAM disk 32 MiB\n".encode()
    require(files == {'INIT.BIN': INIT.read_bytes(), 'SYSTEM.MD': b'# '+title+b'\n',
                      'HOME.BIN': HOME.read_bytes(), 'BOOT.MD': report}, f'unexpected volume contents {list(files)}')
    if capture:
        for name in ('BOOT.MD', 'SYSTEM.MD'):
            IMAGE.with_name(name).write_bytes(files[name])
    return len(title)


def boot(f, el, seconds=0, capture=False):
    def inspect(address, dump):
        disk, size, code, count, n, trace = struct.unpack('<6Q', dump(address+576, 48))
        require(disk == f['base'] + IMAGE.stat().st_size - DISK and size == DISK,
                f'incorrect volume placement {disk:#x} {size}')
        require(address < code < disk and code % PAGE == 0, 'init page alignment')
        require(count == INIT.stat().st_size and 0 < count <= PAGE, 'program length')
        require(dump(code, PAGE) == INIT.read_bytes() + bytes(PAGE-count), 'reloaded init')
        require(trace == 0x08090a0b, 'init sequence')
        ctx = struct.unpack('<38Q', dump(address+4096, 304))
        require(ctx[0] == 4 and ctx[35] >> 26 == 0x15 and ctx[35] & 65535 == 11
                and 0 < ctx[32] - (1 << 45) < count, 'init did not enter EL0')
        home, length, sizes, frames = struct.unpack('<4Q', dump(address+624, 32))
        require(home == code + PAGE and length == HOME.stat().st_size, 'HOME page')
        require(dump(home, PAGE) == HOME.read_bytes() + bytes(PAGE-length), 'reloaded HOME')
        ctx = struct.unpack('<38Q', dump(address+5120, 304))
        tick, _, label = struct.unpack('<3Q', dump(address+176, 24))
        require(sizes == ((f['ram'] >> 30) << 32) + 32, 'RAM and storage')
        require(ctx[0] == label and ctx[1] == tick == frames and frames >= seconds+1
                and ctx[35] >> 26 == 0x15 and ctx[35] & 65535 == 13
                and 0 < ctx[32] - (1 << 45) < length, 'foreground EL0 frame')
        require(volume(f, dump(disk, size), capture) == n, 'wrong title length')

    result = board.run(f, el=el, seconds=seconds, image_path=IMAGE, inspect=inspect)
    require(result['code'] == 0 and result['air'][-1] == 0x01828384, str(result['status']))
    if f['depth'] == 32:
        check_scene(f, result['pixels'], home=True)
        scale = min(4, f['width']//640, f['height']//360)
        y = f['height']//2 + 27*scale
        caption = result['pixels'][y*f['pitch']:(y+22*scale)*f['pitch']]
        require(caption.count(struct.pack('<I', 0x86efd2)) > 8, 'missing RAM caption')
    check_clock(f, result['snapshots'])
    print(f"APPLE SYSTEM PASS | EL{el} | {f['ram'] >> 30} GiB | LumaFS 32 MiB | "
          "EL0 INIT.BIN → HOME.BIN | SYSTEM.MD + BOOT.MD | active frames")
    return result


def rejections():
    base = fixture(width=640, height=360, pitch=2560)
    offset, end = system_data()
    ram = base['base'] + end - DISK

    def unchanged(address, dump):
        require(dump(address+576, 48) == bytes(48), 'unexpected system report')
        require(dump(ram, DISK) == bytes(DISK), 'rejected image formatted RAM')

    for problem in ('missing', 'base', 'truncated', 'overlong', 'carveout', 'overflow'):
        tree = bytearray(base['tree'])
        hit = tree.index(b'Kernel-DATA\0')
        where = base['base'] + offset
        span = end - offset
        if problem == 'missing':
            tree[hit] = ord('X')
        elif problem in ('carveout', 'overflow'):
            pos = tree.index(b'SEPFW\0') + 36
            target = ram if problem == 'carveout' else (1 << 64)-PAGE
            struct.pack_into('<QQ', tree, pos, target, 2 * PAGE)
        else:
            if problem == 'base':
                where += PAGE
            elif problem == 'truncated':
                span -= PAGE
            else:
                span += PAGE
            struct.pack_into('<QQ', tree, hit+36, where, span)
        result = board.run(dict(base, tree=bytes(tree)), image_path=IMAGE, inspect=unchanged)
        require(result['code'] == 0xb01, f"{problem} {result['status']}")
    for executable in (INIT, HOME):
        with tempfile.TemporaryDirectory() as tmp:
            broken = Path(tmp)/'damaged.macho'
            blob = bytearray(IMAGE.read_bytes())
            payload = executable.read_bytes()
            require(blob.count(payload) == 1, 'unique embedded program')
            blob[blob.index(payload)] ^= 1
            broken.write_bytes(blob)
            result = board.run(base, image_path=broken, inspect=unchanged)
            require(result['code'] == 0xb02, 'damaged embedded program accepted')
    print('APPLE SYSTEM NEGATIVE PASS | 6 invalid maps + damaged init and HOME | RAM and display unchanged')


def main():
    panel = fixture(depth=32)
    result = boot(panel, 2, seconds=1, capture=True)
    board.capture_air(IMAGE.with_name('System.png'), panel, result['pixels'])
    small = dict(ram=24 << 30, width=640, height=360, pitch=2560, slide=0x1ffc000)
    rgb30 = boot(fixture(depth=30, **small), 1)
    rgb32 = boot(fixture(depth=32, **small), 1)
    compare_rgb(small, rgb30['pixels'], rgb32['pixels'])
    rejections()
    exercise(fixture(depth=32, mtp=make_tree(), handover=HANDOVER), 'live',
             image_path=IMAGE, capture='System-Keyboard.png')


if __name__ == '__main__':
    main()
