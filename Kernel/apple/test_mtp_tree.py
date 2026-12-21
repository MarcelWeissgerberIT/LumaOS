"""J713 keyboard binding on an emulated ARM CPU. No physical peripheral access.

Public geometry and names from the redacted t8132-j713 ADT (lines 1073,
4392–4532) and the Aurora t8132.dtsi stream-0 links (lines 672–736).
The phandles, links and optional loader handover are synthetic.
"""
import struct

import test as board
from test import require


DOCK = (0x194b00000, 0x194b14000, 0x194b30000, 0x194b34000,
        0x194b28000, 0x194b2c000)
HANDOVER = struct.pack('<4Q', 1, 0x394b34000, 2048, 7)
NAMES = ('arm-io', 'dockchannel-mtp', 'mtp-transport', 'keyboard',
         'mtp', 'iop-mtp-nub', 'dart-mtp', 'mapper-mtp')
INVALID = (
    *(f'{action}-{name}' for action in ('disabled', 'duplicate', 'missing') for name in NAMES),
    *(f'compatible-{name}' for name in NAMES if name != 'keyboard'),
    *(f'frame-{i}' for i in range(len(DOCK))),
    'address-cells', 'size-cells', 'ranges-short', 'ranges-base', 'ranges-boundary',
    'ranges-overlap', 'irq', 'frame-size', 'reg-short', 'reg-extra',
    'mapper-stream', 'mapper-zero', 'mapper-duplicate', 'mtp-link', 'transport-link',
    'wrong-parent', 'wrong-dart', 'fifo-size',
)


def cell(n):
    return struct.pack('<I', n)


def make_tree(case='valid'):
    """Build the complete arm-io subtree, including unrelated siblings."""
    require(case == 'valid' or case in INVALID, f'unknown MTP fixture {case}')
    stream = cell(0 if case == 'mapper-zero' else 235)
    # The bus can contain unrelated ranges. Exactly one must cover each
    # required frame. End a short mapping one byte before the last byte.
    parent = 0x200004000 if case == 'ranges-base' else 0x200000000
    span = 0x194b34fff if case == 'ranges-boundary' else 0x3a0000000
    ranges = struct.pack('<6Q', 0, parent, span, 0x400000000, 0x400000000, 0x4074000)
    if case == 'ranges-overlap':
        ranges += struct.pack('<3Q', 0x194b34000, 0x394b34000, 0x1000)
    if case == 'ranges-short':
        ranges = ranges[:-1]
    frames = b''.join(struct.pack('<2Q', p + (0x4000 if case == f'frame-{i}' else 0),
                                  0x2000 if i == 3 and case == 'frame-size' else 0x1000)
                      for i, p in enumerate(DOCK))
    if case == 'reg-short':
        frames = frames[:-16]
    if case == 'reg-extra':
        frames += frames[:16]

    def branch(name, props, *children):
        if case == 'missing-' + name:
            return b''
        props['name'] = name.encode('ascii') + b'\0'
        if case == 'disabled-' + name:
            props['status'] = b'disabled\0'
        if case == 'compatible-' + name:
            props['compatible'] = b'other\0'
        children = [child for child in children if child]
        # Insert a sibling with the same name but without a second phandle.
        # This checks uniqueness independently of the mapper lookup.
        for child in NAMES[1:]:
            if case == 'duplicate-' + child and PARENT[child] == name:
                children.append(board.node({'name': child.encode('ascii') + b'\0'}))
        return board.node(props, *children)

    keyboard = branch('keyboard', {'device_type': b'keyboard\0'})
    transport = branch('mtp-transport', {
        'compatible': b'aht-hibernator\0',
        'iommu-parent': cell(234) if case == 'transport-link' else stream,
    }, b'' if case == 'wrong-parent' else keyboard)
    dock = branch('dockchannel-mtp', {
        'compatible': b'dockchannel,t8002\0', 'interrupt-parent': cell(157),
        'interrupts': cell(1092 if case == 'irq' else 1093),
        'channel-number': cell(0), 'fifo-size': cell(512 if case=='fifo-size' else 2048), 'reg': frames,
    }, transport, keyboard if case == 'wrong-parent' else b'')
    nub = branch('iop-mtp-nub', {'compatible': b'iop-nub,rtbuddy-v2\0'})
    mtp = branch('mtp', {
        'compatible': b'iop,ascwrap-v6\0', 'interrupt-parent': cell(157),
        'interrupts': struct.pack('<4I', 1114, 1113, 1116, 1115),
        'reg': struct.pack('<4Q', 0x194600000, 0x88000, 0x194050000, 0x4000),
        'iommu-parent': cell(234) if case == 'mtp-link' else stream,
    }, nub)
    mapper = branch('mapper-mtp', {
        'compatible': b'iommu-mapper\0', 'device_type': b'dart-mapper\0',
        'reg': cell(1 if case == 'mapper-stream' else 0), 'AAPL,phandle': stream,
    })
    dart = branch('dart-mtp', {
        'compatible': b'dart,t8110\0', 'AAPL,phandle': cell(234),
        'interrupt-parent': cell(157), 'interrupts': cell(1091),
        'reg': struct.pack('<6Q', 0x194800000, 0xc000, 0x194810000, 0x4000,
                           0x1882a4000, 0x4000),
    }, b'' if case == 'wrong-dart' else mapper)
    other = board.node({'name': b'aic\0', 'AAPL,phandle': cell(157)})
    if case == 'mapper-duplicate':
        other = board.node({'name': b'other\0', 'AAPL,phandle': stream})
    if case == 'wrong-dart':
        other = board.node({'name': b'dart-other\0'}, mapper)
    # Removing arm-io still leaves a structurally valid child of the root.
    if case == 'missing-arm-io':
        return other
    return branch('arm-io', {
        'compatible': b'arm-io,t8132\0', 'device_type': b't8132-io\0',
        '#address-cells': cell(1 if case == 'address-cells' else 2),
        '#size-cells': cell(1 if case == 'size-cells' else 2), 'ranges': ranges,
    }, other, dock, mtp, dart)


PARENT = {
    'dockchannel-mtp': 'arm-io', 'mtp-transport': 'dockchannel-mtp',
    'keyboard': 'mtp-transport', 'mtp': 'arm-io', 'iop-mtp-nub': 'mtp',
    'dart-mtp': 'arm-io', 'mapper-mtp': 'dart-mtp',
}


def fixture(case, handover=None):
    f = board.air_fixture(width=640, height=360, pitch=2560, depth=32,
                          mtp=make_tree(case), handover=handover)
    if case == 'duplicate-arm-io':
        tree = bytearray(f['tree'])
        tree.extend(board.node({'name': b'arm-io\0'}))
        count, = struct.unpack_from('<I', tree, 4)
        struct.pack_into('<I', tree, 4, count+1)
        args = bytearray(f['boot'])
        struct.pack_into('<I', args, 104, len(tree))
        f.update(tree=bytes(tree), boot=bytes(args))
    return f


def check(case, handover=None):
    result = board.run(fixture(case, handover))
    label = f"{case}, loader claim={handover is not None}"
    require(result['code'] == 0 and result['air'][-1] == 0x01828384,
            f"boot failed for {label}: {result['status']}")
    expected = 1 if case == 'valid' else 0
    require(result['mtp'] == (expected,) + (0,)*7,
            f"unexpected MTP state or MMIO activity for {label}: {result['mtp']}")


def main():
    check('valid')
    for case in INVALID:
        check(case)
        check(case, HANDOVER)
    print(f'APPLE MTP TREE PASS | valid J713, no handover | {len(INVALID)} invalid trees '
          'with and without loader claim | no MMIO')


if __name__ == '__main__':
    main()
