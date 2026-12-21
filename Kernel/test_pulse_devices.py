"""Verify the read-only Devices view on the production ARM64 desktop."""
from pathlib import Path
import secrets
import tempfile

import boot
import desktop
from guest import Guest
import launch
from test_pulse import wait_frame
from test_system import require


def devices(rgb, origin=(200, 72), size=(960, 600)):
    """Require the RAM gauge, both absent accelerators and four idle plots.

    Check just the graph bodies so the colored labels alone cannot pass.
    """
    x, y = origin
    w, h = size
    compact = w == 560
    chip = (w - 72) // 4
    ram = w - 72 - 2 * chip
    gauge = desktop.crop(rgb, x + 38, y + (167 if compact else 205), ram - 28, 7)
    if bytes.fromhex('4863cf') not in gauge or gauge.count(bytes.fromhex('dce7ed')) < ram:
        return False
    for left in (36 + ram, 48 + ram + chip):
        tile = desktop.crop(rgb, x + left, y + 118, chip, 54)
        if tile.count(bytes.fromhex('93a7b3')) < 18:
            return False
    left = x + 36
    top = y + (270 if compact else 336)
    width = (w - 60) // 2 - 24
    height = 19 if compact else (h - 322) // 2 - 72
    for i, color in enumerate(('008778', '4863cf', '904bb8', 'b45b15')):
        region = desktop.crop(rgb, left + i % 2 * (width + 36),
                              top + i // 2 * (height + (51 if compact else 82)), width, height)
        if region.count(bytes.fromhex(color)) < width // 2:
            return False
    return True


def exercise(vm):
    desktop.expect_event(vm, lambda: vm.key('p', 'ctrl'), 'WM PULSE')
    vm.key('3')  # Select Help, which would permit both controls on History.
    selected = bytes.fromhex('d8f2ed')
    wait_frame(vm, lambda f: desktop.crop(f, 228, 451, 904, 27).count(selected) > 9000)
    vm.key('g')
    wait_frame(vm, devices)

    # Neither a stale selection nor clicks under the old process table
    # or its buttons may turn the graphs into process controls.
    for key in ('3', 's', 'r', 'ret'):
        vm.key(key)
    for x, y in ((300, 463), (932, 642), (1070, 642)):
        vm.click(x, y)
    vm.key('d')
    wait_frame(vm, lambda f: desktop.crop(f, 224, 190, 450, 64).count(bytes.fromhex('e7f0ff')) > 9000)
    vm.click(490, 349)
    wait_frame(vm, devices)
    vm.key('f11')
    wait_frame(vm, lambda f: devices(f, (70, 68), (1220, 607)))
    vm.key('f11')
    wait_frame(vm, devices)
    vm.key('h')
    vm.key('esc')
    vm.key('f5')
    vm.type('pulse hardware')
    desktop.expect_event(vm, lambda: vm.key('ret'), 'WM PULSE')
    wait_frame(vm, devices)
    desktop.expect_event(vm, lambda: vm.drag(1150, 660, 750, 450), 'WM RESIZE w=0x230 h=0x186')
    wait_frame(vm, lambda f: devices(f, size=(560, 390)))
    vm.click(274, 296)
    wait_frame(vm, lambda f: desktop.crop(f, 410, 229, 138, 33).count(bytes.fromhex('4863cf')) > 45)
    vm.key('g')
    wait_frame(vm, lambda f: devices(f, size=(560, 390)))
    desktop.expect_event(vm, lambda: vm.key('f1'), 'WM OPEN id=0x3')
    log = vm.log()
    for bad in ('WM PULSE ARM', 'WM PULSE STOP', 'WM PULSE START', 'WM PULSE RESTART',
                'WM PULSE DENIED', 'APP STOP', 'WM DENIED', 'BROWSER HTTP'):
        require(bad not in log, f'Unexpected event on read-only Devices view: {bad}')


def run(tmp):
    password = secrets.token_hex(18)
    with launch.volume(tmp / 'private.img', lambda _: password) as (actual, key, _, _):
        ctrl = tmp / 'control.raw'
        ctrl.write_bytes(key + secrets.token_bytes(16))
        args = boot.machine(tmp=tmp, network=True) + launch.graphics(tmp)
        # A real VirtIO NIC with no route from this test to the outside.
        args[args.index('-netdev') + 1] = 'user,id=internet,ipv6=off,restrict=on'
        args += launch.drive(actual) + boot.blob(0xc300c008, ctrl)
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            exercise(vm)
    print('PULSE DEVICES PASS | guest RAM, device availability, 4 plots, G, mouse, resize, maximize, no controls')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-devices-') as name:
        run(Path(name))
