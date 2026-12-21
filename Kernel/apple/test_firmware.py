"""Exercise Apple Mach-O handoff bounds using synthetic boot_args and ADTs."""
import argparse
import struct

import test as board
from test import require


def prop(tree, name):
    key = struct.pack('<32s', name)
    require(tree.count(key) == 1, f'expected a unique {name!r} field')
    return tree.index(key)


def fixture(revision, *, size='absent', actual=None, span=16384, wrong_pointer=False,
            missing_base=False, wrong_layout=False):
    f = board.air_fixture(width=640, height=360, pitch=2560, depth=32)
    boot, tree = bytearray(f['boot']), bytearray(f['tree'])
    struct.pack_into('<H', boot, 0, revision)
    # Clear the default revision 3 size before filling the requested layout.
    # Place a plausible but incorrect value in the flags slot.
    boot[112:] = bytes(len(boot)-112)
    offset = {1: 376, 2: 728, 3: 1144}.get(revision, 1144)
    if wrong_layout:
        offset = 728 if revision == 3 else 1144
    struct.pack_into('<QQ', boot, offset-8, 24 << 30,
                     f['ram'] if actual is None else actual)
    pos = prop(tree, b'dram-size')
    if size == 'absent':
        # Keep the ADT length and other offsets fixed.
        struct.pack_into('<32s', tree, pos, b'unused-size')
    elif size == 'malformed':
        struct.pack_into('<I', tree, pos+32, 7)  # same padded length
    elif size == 'zero':
        struct.pack_into('<Q', tree, pos+36, 0)
    else:
        require(size == 'present', 'unknown size case')
    if missing_base:
        struct.pack_into('<32s', tree, prop(tree, b'dram-base'), b'unused-base')
    entry = prop(tree, b'BootArgs')+36
    struct.pack_into('<QQ', tree, entry, f['args'] + (8 if wrong_pointer else 0), span)
    f.update(boot=bytes(boot), tree=bytes(tree))
    return f


def dram():
    for revision, options in [
        (1, dict(size='present', span=108, actual=0)),
        (3, dict(size='present', span=108, actual=0)),
        (2, dict(span=736)), (3, dict(span=1152)), (3, dict()),
    ]:
        f = fixture(revision, **options)
        r = board.run(f)
        require(r['code'] == 0 and r['status'][7] == f['ram']
                and r['air'][-1] == 0x01828384, f'{revision} {options} {r["status"]}')

    rejected = [
        (1, {}), (2, dict(span=735)), (3, dict(span=1151)),
        (2, dict(wrong_layout=True)), (3, dict(wrong_layout=True)),
        (3, dict(size='malformed')), (3, dict(size='zero')),
        (3, dict(missing_base=True)), (3, dict(wrong_pointer=True)),
        (3, dict(span=0x4001)), (3, dict(span=(1 << 64)-1)),
        (3, dict(actual=0)), (3, dict(actual=8 << 30)),
        (3, dict(actual=(16 << 30)+1)), (3, dict(actual=1 << 42)),
        (4, {}),
    ]
    for revision, options in rejected:
        r = board.run(fixture(revision, **options))
        require(r['code'] == (2 if revision == 4 else 6)
                and not any(r['pixels']) and not any(r['air']),
                f'{revision} {options} {r["status"]}')
    print(f'APPLE DRAM PASS | explicit ADT and boot_args RV2/RV3 | '
          f'5 accepted, {len(rejected)} rejected before display')


def mapped(image, system, case):
    """Derive physical ranges from the packaged load commands, independently of image.ld."""
    page = 16384
    _, data = board.parse(image)
    f = board.air_fixture(width=640, height=360, pitch=2688, depth=32,
                          slide=0x1ffc000 if case == 'offset' else 0x800000,
                          system_data=(data, len(image)) if system else None)
    pair = struct.Struct('<QQ').pack
    cell = struct.Struct('<I').pack
    # J713 reports two address cells and two size cells. All test addresses
    # are synthetic, including the redacted 16-byte VRAM reservation.
    root = {'name': b'device-tree\0', 'model': b'Mac16,12\0', 'target-type': b'J713\0',
            'platform-name': b't8132'+bytes(27), '#address-cells': cell(2), '#size-cells': cell(2)}
    chosen = {'name': b'chosen\0', 'board-id': cell(44), 'chip-id': cell(0x8132),
              'dram-base': struct.pack('<Q', board.HIGH)}
    memory = {'name': b'memory-map\0', 'DeviceTree': pair(f['tree_pa'], page),
              'BootArgs': pair(f['args'], page), 'MemoryMapReserved-0': pair(0, 0)}
    start = f['base']
    for pos in range(32 + 288, 32 + 576, 72):
        name, _, size, offset = struct.unpack_from('<16s3Q', image, pos + 8)
        name = 'Kernel-' + name.rstrip(b'\0').decode('ascii')
        memory[name] = pair(start + offset + int(case == name), size)
    if case in ('offset', 'header-short'):
        del memory['Kernel-_HDR']
        memory['Kernel-mach_header'] = pair(start, 607 if case == 'header-short' else 608)
    if case == 'text-overlap':
        memory['Other'] = pair(start + page - 1, 2)
    if case == 'rodata-overlap':
        memory['Other'] = pair(start + data - 8, 8)
    if case == 'text-short':
        memory['Kernel-TEXT'] = memory['Kernel-TEXT'][:-1]

    size = f['pitch'] * f['height']
    mapped_size = (size + page - 1) & -page
    require(size < mapped_size, 'a page-padding check requires a partial page')
    fb = f['fb']
    vram = {'name': b'vram\0', 'reg': pair(fb, mapped_size)}
    if case == 'offset':
        vram.update(reg=pair(fb - page, mapped_size + page), status=b'okay\0')
    if case == 'disabled':
        vram['status'] = b'disabled\0'
    if case == 'missing':
        del vram['reg']
    if case == 'cells':
        root['#size-cells'] = cell(1)
    if case == 'short':
        vram['reg'] = pair(fb, size)
    if case == 'malformed':
        vram['reg'] = pair(fb, mapped_size)[:-4]
    if case == 'conflict':
        vram['reg'] = pair(fb + page, mapped_size)
    if case == 'overflow':
        vram['reg'] = pair(fb, (1 << 64) - 1)
    if case == 'outside':
        vram['reg'] = pair(fb, board.HIGH + f['ram'] - fb + 1)
    nodes = [board.node(vram)] * (2 if case == 'duplicate' else 1)
    tree = board.node(root, board.node(chosen, board.node(memory)), *nodes)
    boot = bytearray(f['boot'])
    struct.pack_into('<I', boot, 104, len(tree))
    f.update(boot=bytes(boot), tree=tree)
    return f


def reservations(system):
    path = board.IMAGE.with_name('LumaSystem.macho') if system else board.IMAGE
    image = path.read_bytes()
    groups = {0: ('exact', 'offset'),
              5: ('duplicate',),
              7: ('disabled', 'missing', 'cells', 'short', 'malformed', 'conflict', 'overflow', 'outside'),
              0xb01: ('Kernel-_HDR', 'Kernel-TEXT', 'Kernel-RODA', 'Kernel-DATA', 'header-short',
                      'text-overlap', 'rodata-overlap', 'text-short')}
    for expected, cases in groups.items():
        for case in cases:
            f = mapped(image, system, case)
            r = board.run(f, el=1 if case == 'offset' else 2, image_path=path)
            require(r['code'] == expected, f'{case} {r["status"]}')
            if expected:
                require(not any(r['air']) and not any(r['pixels']), f'{case} drew prematurely')
            else:
                require(r['status'][7] == f['ram'] and r['air'][-1] == 0x01828384, case)
    print(f'APPLE MAP PASS | {path.name} | relocated Mach-O + VRAM | '
          f'{len(groups[0])} accepted, {sum(map(len, groups.values())) - len(groups[0])} rejected')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--system', action='store_true', help='check the maps of LumaSystem.macho')
    args = parser.parse_args()
    if not args.system:
        dram()
    reservations(args.system)
