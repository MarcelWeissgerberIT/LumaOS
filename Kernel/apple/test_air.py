"""Run the shipping Mach-O on the simulated J713 handoff. No attached disks."""
import struct
import test as board
from test import require


def boot(f, el, seconds=0):
    r = board.run(f, el=el, seconds=seconds)
    state = r['status']
    expected = (0, el, 0x20003, 6, 0, board.HIGH, f['ram'], f['depth'])
    require(state[1:9] == expected and state[10:12] == (16384, 1024), str(state))
    # First draw with translation off. The remaining three must use the MMU.
    require(r['air'] == (0x2c8132, f['width'], f['height'], f['pitch'], 0x01828384),
            str(r['air']))
    require(not any(r['handoff']), 'N1 handoff on J713')
    kind, midr, affinity, mmfr0, hz, before, after, delta = r['cpu']
    require((kind, midr, affinity) == (1, 0xf0510, 0), 'TCG CPU identity')
    require(1 <= (mmfr0 >> 20) & 15 <= 2 and 3 <= mmfr0 & 15 <= 7, 'translation granules')
    require(1000 <= hz <= 0xffffffff and delta > 0, 'timer')
    require(before & 1 == 0 and after == before | 0x80018, 'EL1 WXN and stack checks')
    require(not any(r['mtp']), 'unexpected keyboard without transport')
    print(f"APPLE AIR PASS | EL{el} | {f['ram'] >> 30} GiB profile | "
          f"{f['width']}x{f['height']} pitch={f['pitch']} RGB{f['depth']} | "
          "physical addressing, MMU, IPC, EL0 | guard and padding unchanged")
    return r


def check_scene(f, frame, *, home=False):
    """Check independent pixel landmarks in XRGB8888, including all four segments."""
    width, height, pitch = f['width'], f['height'], f['pitch']
    s = min(width//640, height//360, 4)
    cx, cy = width//2, height//2
    word = struct.Struct('<I').unpack_from

    def pixel(x, y):
        return word(frame, pitch*y+4*x)[0]

    for y in range(height):
        row = frame[y*pitch:y*pitch+width*4]
        require(not any(row[3::4]), f'row {y} has unwritten or non-XRGB pixels')
    require(pixel(0, 0) == 0x061325 and pixel(cx-25*s, cy-56*s) == 0x86efd2, 'sky or logo')
    require(pixel(cx, 29*s) == 0x283744, 'simulation label missing')
    if home:
        overview = frame[(cy+52*s)*pitch:(cy+76*s)*pitch]
        require(overview.count(struct.pack('<I', 0xf3fffc)) > 8, 'missing device label')
        require(struct.pack('<I', 0x86efd2) not in overview, 'boot progress still visible')
        return
    for i in range(4):
        x, y = cx+(46*i-90)*s, cy+66*s
        require(pixel(x-1, y) != 0x86efd2 and pixel(x+42*s, y) != 0x86efd2, 'segment edge')
        require(all(pixel(x+j, y) == 0x86efd2 for j in range(42*s)), 'missing progress')


def check_clock(f, snapshots):
    pitch = f['pitch']
    s = min(f['width']//640, f['height']//360, 4)
    top = f['height']//2+80*s
    left = (f['width']//2-60*s)*4
    previous = None
    stamp = -1
    for seconds, frame in snapshots:
        require(seconds > stamp, 'clock stalled')
        if previous is not None:
            require(previous != frame, 'uptime did not repaint')
            before, after = top*pitch, (top+22*s)*pitch
            require(previous[:before] == frame[:before] and previous[after:] == frame[after:],
                    'clock changed unrelated rows')
            for pos in range(before, after, pitch):
                right = pos+left+120*s*4
                require(previous[pos:pos+left] == frame[pos:pos+left]
                        and previous[right:pos+pitch] == frame[right:pos+pitch], 'clock overflow')
        stamp, previous = seconds, frame


def compare_rgb(f, rgb30, rgb32):
    """Verify all 10-bit channels against the corresponding 8-bit source."""
    for y in range(f['height']):
        start = y*f['pitch']
        end = start+4*f['width']
        words = struct.iter_unpack('<I', rgb32[start:end])
        expected = [((c & 255) << 2) | ((c & 65280) << 4) | ((c & 16711680) << 6)
                    for (c,) in words]
        require(rgb30[start:end] == struct.pack(f"<{f['width']}I", *expected),
                f'30/32-bit difference in row {y}')


def main():
    panel = board.air_fixture(depth=32)
    result = boot(panel, el=2, seconds=2)
    check_scene(panel, result['pixels'])
    check_clock(panel, result['snapshots'])
    other = boot(board.air_fixture(depth=30, slide=0x1ffc000), el=1)
    require(result['snapshots'][0][0] == other['snapshots'][0][0] == 0, 'first clock sample')
    compare_rgb(panel, other['pixels'], result['pixels'])
    print('APPLE AIR DISPLAY PASS | 4,259,840 pixels | RGB30 vs RGB32 | live clock region')
    board.capture_air(board.IMAGE.with_name('Air.png'), panel, result['snapshots'][-1][1])
    # Firmware may expose different geometry and row padding from the panel.
    for width, height, pad in [(640, 360, 0), (1365, 769, 12), (1920, 1080, 256)]:
        f = board.air_fixture(width=width, height=height, pitch=width*4+pad,
                              depth=32, ram=24 << 30)
        check_scene(f, boot(f, el=1)['pixels'])
    board.test_air_rejections()
    incompatible = board.run(board.air_fixture(width=640, height=360, pitch=2560),
                             cpu='neoverse-n1')
    require(incompatible['code'] == 10 and not any(incompatible['pixels']),
            'foreign CPU accepted for J713')
    print('APPLE AIR CPU PASS | EL1 protection and timer readback | foreign CPU rejected')


if __name__ == '__main__':
    main()
