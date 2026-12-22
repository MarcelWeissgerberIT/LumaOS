"""Headless ramfb, wallpaper, Pulse accounting and pointer checks."""
import os
from pathlib import Path
import secrets
import tempfile
import time

import boot
from guest import Guest
from desktop import expect_event
import launch
from test_account import LoginGuest, require

HINT = 0xc300d088
WIDTH, HEIGHT = 1360, 768
READY = 'READY desktop devices=0x2 apps=6 isolated=6'
PULSE_GUI = 0xce010000 + 6*4096 + 16
CANARY = 0x4c554d414642


def memory(vm, address):
    path = vm.tmp / 'word.bin'
    vm._qmp('pmemsave', val=address, size=8, filename=path.name)
    return int.from_bytes(path.read_bytes(), 'little')


def pages(size):
    return (size + 4095) & ~4095


def raster(vm, width, height, label=None):
    vm.WIDTH, vm.HEIGHT = width, height
    ppm = vm.snap()
    prefix = f'P6\n{width} {height}\n255\n'.encode()
    # Some QEMU screendump versions align each RGB row to four bytes.
    stride = (width*3 + 3) & ~3
    if stride > width*3 and len(ppm) == len(prefix) + stride*height:
        ppm = ppm[:len(prefix)] + b''.join(ppm[i:i+width*3]
                    for i in range(len(prefix), len(ppm), stride))
    require(ppm.startswith(prefix) and len(ppm) == len(prefix) + 3*width*height,
            f'Unexpected scanout {ppm[:22]!r} length {len(ppm)}, expected {width}x{height}')
    folder = os.environ.get('LUMA_ASPECT_SCREENSHOTS')
    if folder and label:
        (Path(folder) / (label + '.ppm')).write_bytes(ppm)
    return ppm[len(prefix):]


def check_frame(vm, width, height, label):
    rgb = raster(vm, width, height, label)
    left, top = (width - WIDTH)//2, (height - HEIGHT)//2
    # Check that wallpaper joins across both seams. Test clear areas away
    # from text, windows, dock, cursor and the top bar.
    def pixel(x, y):
        p = 3*(y*width + x)
        return rgb[p:p+3]

    if label.startswith("Desktop-"):
        # Verify the full logo in the captured guest frame itself. The
        # mark has opaque white pixels even on the evening wallpaper.
        mark = [pixel(x, y) for x in range(left+27, left+51) for y in range(top+19, top+43)]
        require(mark.count(bytes.fromhex('ffffff')) > 80, 'Missing or clipped LumaOS emblem')
    if top:
        stripe = [pixel(x, top - 1) for x in range(0, width, 16)]
        pairs = [(pixel(x, y-1), pixel(x, y))
                 for y in (top, top+HEIGHT) for x in range(0, width, 16)]
        check_margin(stripe, pairs)
    if left:
        stripe = [pixel(left - 1, y) for y in range(0, height, 8)]
        pairs = [(pixel(x-1, y), pixel(x, y))
                 for x in (left, left+WIDTH) for y in range(0, height, 8)]
        check_margin(stripe, pairs)


def check_margin(stripe, pairs):
    require(len(set(stripe)) > 8, 'Empty wallpaper margin')
    delta = sum(abs(a-b) for u, v in pairs for a, b in zip(u, v))
    require(delta < 3*len(pairs)*20, 'Visible discontinuity in wallpaper')


def wait_mode(vm, width, height, full):
    # The window event precedes the draw. Check the actual outermost
    # pixels, including the final scanout pixel on unusual strides.
    edge = bytes.fromhex('f7fbfc')
    end = time.monotonic() + 6
    while time.monotonic() < end:
        rgb = raster(vm, width, height)
        corners = (rgb[:3], rgb[width*3-3:width*3], rgb[-width*3:-width*3+3], rgb[-3:])
        if all((pixel == edge) == full for pixel in corners):
            return rgb
        time.sleep(.04)
    raise RuntimeError(f'Expected full={full} on {width}x{height}, got {corners} {vm.log()[-400:]}')


def fullscreen(vm, width, height, left, top):
    baseline = memory(vm, PULSE_GUI)
    expect_event(vm, lambda: vm.key('f9'), 'WM OPEN id=0x6')
    expect_event(vm, lambda: vm.click(left+827, top+126), 'WM WEB FULL')
    rgb = wait_mode(vm, width, height, True)
    require(memory(vm, PULSE_GUI) == baseline + pages(width*height*4), 'Missing full surface')
    # The body should cover the lower right, even outside desktop coordinates.
    p = ((height-75)*width+width-36)*3
    require(rgb[p:p+3] == b'\xff\xff\xff', 'Missing page area near lower right')
    raster(vm, width, height, f'Zunder-full-{width}x{height}')
    expect_event(vm, lambda: vm.click(width-400, 28), 'WM WEB WINDOW')
    wait_mode(vm, width, height, False)
    require(memory(vm, PULSE_GUI) == baseline, 'Full surface still allocated')
    # A maximized window preserves its own previous placement across F11.
    expect_event(vm, lambda: vm.click(left+1156, top+126), 'WM MAX')
    # A pointer in the wallpaper margin must reappear where it really is.
    vm._move(5, 5)
    expect_event(vm, lambda: vm.key('f11'), 'WM WEB FULL')
    wait_mode(vm, width, height, True)
    deadline = time.monotonic() + 2
    while True:
        rgb = raster(vm, width, height)
        arrow = b''.join(rgb[3*(y*width+5):3*(y*width+21)] for y in range(5, 26))
        if arrow.count(bytes.fromhex('142534')) >= 20:
            break
        require(time.monotonic() < deadline, 'Pointer jumped on entering full screen')
        time.sleep(.025)
    expect_event(vm, lambda: vm.key('f11'), 'WM WEB WINDOW')
    wait_mode(vm, width, height, False)
    expect_event(vm, lambda: vm.click(left+1218, top+94), 'WM MAX')
    expect_event(vm, lambda: vm.click(left+827, top+126), 'WM WEB FULL')
    expect_event(vm, lambda: vm.key('f2'), 'WM OPEN id=0x1')
    wait_mode(vm, width, height, False)
    require(memory(vm, PULSE_GUI) == baseline, 'Task switch leaked surface')
    require('APP STOP' not in vm.log() and 'FAIL ' not in vm.log(), 'Guest error')


def desktop(tmp, args, host, width, height):
    args += ['-global', 'virtio-mmio.force-legacy=false']
    if host:
        args += boot.flag(HINT, host[0] << 32 | host[1])
    end = 0xc6000000 + width*height*4
    require(end <= 0xc7000000, 'Scanout larger than reservation')
    guards = (end, 0xc7ffc000, 0xd9000000 + width*height*4)
    for address in guards:
        args += boot.flag(address, CANARY)
    left, top = (width-WIDTH)//2, (height-HEIGHT)//2
    if host and all(host):
        require(left >= 40 and top >= 21, 'Insufficient space around the desktop')
        w, h = host
        if w < 100000 and h < 100000:
            # At most one pixel of rounding on the extended axis.
            require(abs(width*h - height*w) <= max(w, h), 'Distorted display proportions')
    with Guest(args, tmp) as vm:
        vm.wait(READY)
        check_frame(vm, width, height, f'Desktop-{width}x{height}')
        surfaces = pages(width*height*4) + 3*pages(WIDTH*HEIGHT*4) + pages(170*96*4)
        textures = 2*pages(2720*1530*4) + pages(1344*756*3)
        require(memory(vm, PULSE_GUI) == surfaces + textures, 'Pulse graphics accounting')
        if left or top:
            # Drag a press from the wallpaper onto a tab. No click is due.
            offset = len(vm.log())
            for outside in [(left-1, top+31), (left+WIDTH, top+31),
                            (left+680, top-1), (left+610, top+HEIGHT)]:
                vm.click(*outside)
            vm.drag(left-1, top+31, left+680, top+31)
            require('WM ' not in vm.log()[offset:], 'Margin press reached the desktop')
        # Targets near opposite edges also catch scaling or lost offsets.
        vm.click(left+27, top+31)
        vm.wait('WM SEARCH', 5)
        vm.key('esc')
        vm.click(left+1334, top+31)
        vm.wait('WM OPEN id=0x2', 5)
        vm.click(left+736, top+50)
        vm.wait('WM SPACE id=0x3', 5)
        vm.click(left+610, top+752)
        vm.wait('WM OPEN id=0x4', 5)
        fullscreen(vm, width, height, left, top)
        for address in guards:
            require(memory(vm, address) == CANARY, 'Scanout or compositor overflow')
    print(f'ASPECT PASS | {host} → {width}x{height} | Pulse, margins, tabs, dock and Zunder full screen')


def account(tmp, args):
    password = secrets.token_hex(10)
    with launch.volume(tmp / 'private.img', expand=True, guest_login=True) as (image, salt, _, _):
        args += launch.drive(image) + boot.flag(0xc300c048, 1) + boot.flag(0xc300d078, 2)
        args += boot.flag(HINT, 2560 << 32 | 1664)
        with LoginGuest(args, tmp) as vm:
            vm.begin(salt)
            vm.until('ACCOUNT NAME')
            time.sleep(.25)
            check_frame(vm, 1440, 936, 'Setup-M4')
            left, top = 40, 84
            vm.type('Avery')
            vm.click(left+385, top+535)
            vm.until('ACCOUNT PASSWORD', 8)
            vm.type(password+'\n')
            vm.until('ACCOUNT REPEAT')
            vm.type(password+'\n')
            vm.until(READY)
            vm.click(197, 30)  # Wallpaper at the old unadjusted lock location.
            vm.key('f6')
            before = vm.until('WM SPACE id=0x2', 8)
            require(b'ACCOUNT LOCKED' not in before, 'Outside lock press')
            vm.click(left+197, top+30)
            vm.until('ACCOUNT LOCKED', 8)
            vm.until('ACCOUNT AUTH', 8)
            time.sleep(.25)
            check_frame(vm, 1440, 936, 'Lock-M4')
            vm.type(password)
            vm.click(left+385, top+535)
            vm.until('ACCOUNT OPEN', 30)
            vm.key('f9')
            vm.until('WM OPEN id=0x6', 8)
            vm.key('f11')
            vm.until('WM WEB FULL', 8)
            wait_mode(vm, 1440, 936, True)
            # The former lock target is now part of the browser. The
            # keyboard shortcut must still lock and restore the margins.
            vm.click(left+197, top+30)
            vm.key('f11')
            vm.until('WM WEB WINDOW', 8)
            wait_mode(vm, 1440, 936, False)
            vm.key('f11')
            vm.until('WM WEB FULL', 8)
            wait_mode(vm, 1440, 936, True)
            vm.chord('ctrl', 'shift', 'l')
            vm.until('ACCOUNT LOCKED', 8)
            vm.until('ACCOUNT AUTH', 8)
            wait_mode(vm, 1440, 936, False)
            check_frame(vm, 1440, 936, 'Lock-full-M4')
            vm.type(password+'\n')
            vm.until('ACCOUNT OPEN', 30)
            wait_mode(vm, 1440, 936, True)
    print('ASPECT LOGIN PASS | M4 geometry, enrollment, lock and unlock')


def main():
    with tempfile.TemporaryDirectory(prefix='luma-aspect-', dir='/tmp') as folder:
        tmp = Path(folder)
        args = boot.machine(tmp=tmp, language='de', accel=os.environ.get('LUMA_TEST_ACCEL', 'auto'))
        args += launch.graphics(tmp)
        for host, width, height in [
            (None, 1360, 768), ((2560, 1600), 1440, 900), ((1736, 1088), 1440, 902),
            ((1736, 1093), 1440, 906), ((3334, 2066), 1440, 892), ((1024, 768), 1440, 1080),
            ((1920, 1080), 1440, 810), ((1080, 1920), 1440, 2560),
            ((5120, 1440), 2880, 810), ((0, 800), 1360, 768),
            ((1, 0xffffffff), 1440, 2912), ((0xffffffff, 1), 5178, 810),
        ]:
            desktop(tmp, args.copy(), host, width, height)
        account(tmp, args.copy())


if __name__ == '__main__':
    main()
