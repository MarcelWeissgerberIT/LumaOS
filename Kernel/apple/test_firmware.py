"""Validate DRAM size selection in the Apple Mach-O using synthetic boot_args."""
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


def main():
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


if __name__ == '__main__':
    main()
