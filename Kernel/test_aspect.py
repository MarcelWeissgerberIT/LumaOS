"""Headless ramfb, wallpaper, Pulse accounting and pointer checks."""
import os
from pathlib import Path
import secrets
import tempfile
import time

import boot
from guest import Guest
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


def check_frame(vm, width, height, label):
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
    if folder:
        (Path(folder) / (label + '.ppm')).write_bytes(ppm)
    rgb = ppm[len(prefix):]
    left, top = (width - WIDTH)//2, (height - HEIGHT)//2
    # Check that wallpaper joins across both seams. Test clear areas away
    # from text, windows, dock, cursor and the top bar.
    def pixel(x, y):
        p = 3*(y*width + x)
        return rgb[p:p+3]

    if top:
        stripe = [pixel(x, top - 1) for x in range(0, width, 16)]
        pairs = [(pixel(x, y-1), pixel(x, y))
                 for y in (top, top+HEIGHT) for x in range(0, width, 16)]
    elif left:
        stripe = [pixel(left - 1, y) for y in range(0, height, 8)]
        pairs = [(pixel(x-1, y), pixel(x, y))
                 for x in (left, left+WIDTH) for y in range(0, height, 8)]
    else:
        return
    require(len(set(stripe)) > 8, 'Empty wallpaper margin')
    delta = sum(abs(a-b) for u, v in pairs for a, b in zip(u, v))
    require(delta < 3*len(pairs)*20, 'Visible discontinuity in wallpaper')


def desktop(tmp, args, host, width, height):
    args += ['-global', 'virtio-mmio.force-legacy=false']
    if host:
        args += boot.flag(HINT, host[0] << 32 | host[1])
    end = 0xc6000000 + width*height*4
    require(end <= 0xc7000000, 'Scanout larger than reservation')
    guards = (end, 0xc7ffc000)
    for address in guards:
        args += boot.flag(address, CANARY)
    left, top = (width-WIDTH)//2, (height-HEIGHT)//2
    with Guest(args, tmp) as vm:
        vm.wait(READY)
        check_frame(vm, width, height, f'Desktop-{width}x{height}')
        surfaces = pages(width*height*4) + 3*pages(WIDTH*HEIGHT*4) + pages(170*96*4)
        textures = 2*pages(2720*1530*4) + pages(1344*756*3)
        require(memory(vm, PULSE_GUI) == surfaces + textures, 'Pulse graphics accounting')
        if left or top:
            # Drag a press from the wallpaper onto a tab. No click is due.
            outside = (left-1, 31) if left else (680, top-1)
            offset = len(vm.log())
            vm.click(*outside)
            vm.drag(*outside, left+680, top+31)
            require('WM ' not in vm.log()[offset:], 'Margin press reached the desktop')
        # Targets near opposite edges also catch scaling or lost offsets.
        vm.click(left+736, top+50)
        vm.wait('WM SPACE id=0x3', 5)
        vm.click(left+610, top+752)
        vm.wait('WM OPEN id=0x4', 5)
        for address in guards:
            require(memory(vm, address) == CANARY, 'Scanout or compositor overflow')
    print(f'ASPECT PASS | {host} → {width}x{height} | Pulse, margins, tabs and dock')


def account(tmp, args):
    password = secrets.token_hex(10)
    with launch.volume(tmp / 'private.img', expand=True, guest_login=True) as (image, salt, _, _):
        args += launch.drive(image) + boot.flag(0xc300c048, 1) + boot.flag(0xc300d078, 2)
        args += boot.flag(HINT, 2560 << 32 | 1664)
        with LoginGuest(args, tmp) as vm:
            vm.begin(salt)
            vm.until('ACCOUNT NAME')
            time.sleep(.25)
            check_frame(vm, 1360, 884, 'Setup-M4')
            top = 58
            vm.type('Avery')
            vm.click(385, top+535)
            vm.until('ACCOUNT PASSWORD', 8)
            vm.type(password+'\n')
            vm.until('ACCOUNT REPEAT')
            vm.type(password+'\n')
            vm.until(READY)
            vm.click(197, 30)  # Wallpaper at the old unadjusted lock location.
            vm.key('f6')
            before = vm.until('WM SPACE id=0x2', 8)
            require(b'ACCOUNT LOCKED' not in before, 'Outside lock press')
            vm.click(197, top+30)
            vm.until('ACCOUNT LOCKED', 8)
            vm.until('ACCOUNT AUTH', 8)
            time.sleep(.25)
            check_frame(vm, 1360, 884, 'Lock-M4')
            vm.type(password)
            vm.click(385, top+535)
            vm.until('ACCOUNT OPEN', 30)
    print('ASPECT LOGIN PASS | M4 geometry, enrollment, lock and unlock')


def main():
    with tempfile.TemporaryDirectory(prefix='luma-aspect-', dir='/tmp') as folder:
        tmp = Path(folder)
        args = boot.machine(tmp=tmp, language='de', accel=os.environ.get('LUMA_TEST_ACCEL', 'auto'))
        args += launch.graphics(tmp)
        for host, width, height in [
            (None, 1360, 768), ((2560, 1600), 1360, 850), ((1736, 1088), 1360, 852),
            ((1920, 1080), 1366, 768), ((1080, 1920), 1360, 2418),
            ((5120, 1440), 2730, 768), ((0, 800), 1360, 768),
            ((1, 0xffffffff), 1360, 3084), ((0xffffffff, 1), 5460, 768),
        ]:
            desktop(tmp, args.copy(), host, width, height)
        account(tmp, args.copy())


if __name__ == '__main__':
    main()
