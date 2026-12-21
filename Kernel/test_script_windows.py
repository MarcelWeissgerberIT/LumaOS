"""Manage two independent native LumaScript windows in a disposable ARM64 guest."""

from pathlib import Path
import re
import secrets
import tempfile
import time
from unittest.mock import patch

import boot
import desktop
from guest import Guest
import launch
from test_fly import FRIDAY, ask, guest
from test_lumascript import value
from test_system import require


def exercise(vm):
    def expect(marker, action):
        desktop.expect_event(vm, action, marker)

    def launch_app(name, marker, *, from_studio=False):
        expect('WM OPEN id=0x5', lambda: vm.key('f5'))
        if from_studio:
            vm.key('t', 'ctrl')
        vm.type(f'fly script open {name}')
        expect(marker, lambda: vm.key('ret'))

    def press(slot, action, op=80, failed=0):
        expect(f'WM SCRIPT ACTION id={slot:#x} op={op:#x} failed={failed:#x}', action)

    # Open a classic inline app, then detach it with the Window button.
    vm.type('fly script run Pine')
    expect('WM AGENT op=0x2e', lambda: vm.key('ret'))
    expect('WM OPEN id=0x7', lambda: vm.click(133 + 373, 129 + 84))
    launch_app('Maple', 'WM OPEN id=0x8', from_studio=True)

    # Both titles must be visible simultaneously, outside the Studio.
    end = time.monotonic() + 5
    while time.monotonic() < end:
        frame = desktop.capture(vm)
        left = desktop.crop(frame, 34 + 57, 82 + 14, 110, 30)
        right = desktop.crop(frame, 706 + 57, 82 + 14, 110, 30)
        if left.count(bytes.fromhex('182f3c')) > 10 and right.count(bytes.fromhex('506573')) > 10:
            break
        time.sleep(.04)
    else:
        raise RuntimeError('Missing active and inactive script titles')

    # Raising an existing app consumes no slot. The third must be rejected
    # without evicting either app. Closing LumaFLY leaves both running.
    launch_app('Pine', 'WM OPEN id=0x7')
    launch_app('Cedar', 'WM SCRIPT FULL')
    expect('WM CLOSE id=0x5', lambda: vm.key('esc'))
    press(7, lambda: vm.key('1'))
    press(8, lambda: vm.click(34 + 100, 82 + 536))
    expect('WM OPEN id=0x7', lambda: vm.key('tab'))
    press(7, lambda: vm.key('1'))

    # The desktop order and keyboard focus are per workspace.
    expect('WM SPACE id=0x2', lambda: vm.key('f6'))
    offset = len(vm.log())
    vm.key('1')
    expect('WM SPACE id=0x3', lambda: vm.key('f6'))
    expect('WM SPACE id=0x1', lambda: vm.key('f6'))
    require('WM SCRIPT ACTION' not in vm.log()[offset:], 'Input sent to a hidden workspace')

    # Shrink to the minimum size, move by the header, then snap right and close.
    expect('WM RESIZE w=0x230 h=0x20c', lambda: vm.drag(1314, 650, 1220, 568))
    expect('WM MOVE x=0x276 y=0x6e', lambda: vm.drag(806, 109, 730, 137))
    expect('WM SNAP x=0x2b2', lambda: vm.click(630 + 560 - 111, 110 + 27))
    expect('WM CLOSE id=0x7', lambda: vm.click(690 + 648 - 31, 68 + 27))
    press(8, lambda: vm.key('1'))

    # Reuse the released address space. Editing this app's Markdown source in
    # Notes invalidates the previous binding, even with its renderer still live.
    launch_app('Cedar', 'WM OPEN id=0x7')
    press(7, lambda: vm.click(706 + 255, 82 + 82), op=84)
    vm.type('# Changed\n')
    expect('WM SAVED bytes=', lambda: vm.key('s', 'ctrl'))
    expect('WM CLOSE id=0x1', lambda: vm.key('esc'))
    press(7, lambda: vm.key('1'), failed=1)
    launch_app('Cedar', 'WM OPEN id=0x7')
    press(7, lambda: vm.key('1'))
    for marker in ('APP STOP', 'WM DENIED', 'BROWSER HTTP', 'Pine', 'Maple', 'Cedar', 'Changed'):
        require(marker not in vm.log(), 'Renderer failure, unexpected network activity or log leak')


def run(tmp, disk, password):
    labels = {}
    with guest(disk, password) as uart:
        for name, step in [('Pine', 2), ('Maple', 3), ('Cedar', 5)]:
            ask(uart, f'fly script new {name} counter {step}', f'{name}.md')
            source = ask(uart, f'read {name}.md', 'state ', ': Int = 0')
            labels[name] = re.search(r'show "([^"]+)"', source)[1]
    with launch.volume(disk, password) as (actual, key, _, publish):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        with patch.object(boot, 'wall_clock', return_value=(FRIDAY, 3600)):
            args = (boot.machine(tmp=tmp, language='en') + launch.drive(actual)
                    + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none',
                'Expected offline guest')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            publish()
            exercise(vm)
    with guest(disk, password) as uart:
        for name, expected in [('Pine', 4), ('Maple', 6), ('Cedar', 5)]:
            value(uart, f'run {name}', labels[name], expected)
    exported = tmp / 'export.md'
    launch.start(launch.options().parse_args(['--export-file', 'Cedar.md', '--to', str(exported)]),
                 disk, password)
    require(exported.read_text().endswith('# Changed\n'), 'Source edit did not persist')
    print('SCRIPT WINDOWS PASS | detach, focus, two slots, drag, resize, snap, workspace, stale, reboot')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumascript-windows-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        run(tmp, tmp / 'windows.img', lambda _: secret)
