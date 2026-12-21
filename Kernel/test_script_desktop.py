"""Drive LumaScript entirely through the offline ARM64 desktop, then check the disk."""
from pathlib import Path
import secrets
import tempfile
import time
from unittest.mock import patch

import boot
import desktop
from guest import Guest
import launch
from test_fly import FRIDAY, ask, guest
from test_system import require


def exercise(vm):
    def click(x, y):
        vm.click(133 + x, 129 + y)

    def send(action):
        desktop.expect_event(vm, action, 'WM AGENT op=0x2e')

    def blocked():
        size = len(vm.log())
        vm.key('ret')
        time.sleep(.15)
        require('WM AGENT' not in vm.log()[size:], 'Unexpected submission')

    def value(condition):
        # Wait for the next compositor frame, including the green digits.
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            area = desktop.crop(desktop.capture(vm), 133 + 250, 129 + 249, 120, 32)
            if area.count(bytes.fromhex('006e65')) > 10 and condition(area):
                return area
            time.sleep(.04)
        raise RuntimeError('Counter display did not update')

    desktop.expect_event(vm, lambda: vm.click(540, 720), 'WM OPEN id=0x5')
    click(371, 136)
    blocked()
    vm.type('Focus x')
    blocked()
    vm.key('backspace')
    vm.key('backspace')
    click(437, 417)
    vm.key('backspace')
    vm.type('0')
    blocked()
    vm.key('backspace')
    vm.type('3')
    send(lambda: click(501, 483))
    before = value(lambda area: True)
    send(lambda: click(121, 406))
    value(lambda area: area != before)
    send(lambda: vm.key('3'))
    value(lambda area: area == before)

    # Reject underflow. Back returns to the previous, still usable controls.
    send(lambda: vm.key('2'))
    vm.key('esc')
    value(lambda area: area == before)
    send(lambda: vm.key('1'))
    value(lambda area: area != before)
    desktop.expect_event(vm, lambda: click(112, 482), 'WM LOAD bytes=')
    vm.type('# Edited\n')
    desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), 'WM SAVED bytes=')
    desktop.expect_event(vm, lambda: vm.key('f5'), 'WM OPEN id=0x5')
    vm.key('esc')
    send(lambda: click(321, 483))  # Open the existing Markdown source.
    value(lambda area: area == before)
    vm.key('t', 'ctrl')
    vm.type('fly script run Focus')
    send(lambda: vm.key('ret'))
    value(lambda area: area == before)

    vm.key('esc')
    vm.key('esc')
    vm.key('s')  # Shortcut in Tasks
    click(456, 178)
    vm.type('Stretch')
    click(416, 421)
    vm.key('backspace')
    vm.key('backspace')
    vm.type('17')
    send(lambda: click(525, 483))
    blocked()  # Confirmation needs an explicit click on Schedule.
    send(lambda: click(461, 483))
    vm.key('esc')
    for _ in range(len('Stretch')):
        vm.key('backspace')
    vm.type('Preview')
    send(lambda: click(525, 483))
    vm.key('esc')
    # Open a Text app from the library. Pressing its two buttons toggles
    # the visible status without executing any of the displayed text.
    send(lambda: click(366, 81))
    send(lambda: click(158, 214))
    ready = value(lambda area: True)
    send(lambda: vm.key('1'))
    value(lambda area: area != ready)
    send(lambda: vm.key('2'))
    value(lambda area: area == ready)
    # The seventh entry is the still unconfirmed automation.
    vm.key('t', 'ctrl')
    vm.type('fly script list')
    send(lambda: vm.key('ret'))
    vm.key('right')
    send(lambda: click(152, 214))
    blocked()
    vm.key('esc')
    for marker in ('APP STOP', 'WM DENIED', 'BROWSER HTTP', 'Stretch', 'Focus'):
        require(marker not in vm.log(), 'App failure, leak or unexpected network request')


def run(tmp, disk, password):
    with guest(disk, password) as uart:
        ask(uart, 'fly script new Office status', 'Office.md')
        for i in range(3):
            ask(uart, f'fly script new Points{i} counter', f'Points{i}.md')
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
        ask(uart, 'list', 'Focus.md', 'Stretch.md', 'Preview.md')
        ask(uart, 'read Focus.md', '```lumascript', 'button "+3" add n 3')
        ask(uart, 'read Stretch.md', 'every 17m', 'remind "Stretch"')
        agenda = ask(uart, 'fly agenda', 'Stretch')
        require('Preview' not in agenda, 'Opening a preview started an automation')
    result = tmp / 'export.md'
    launch.start(launch.options().parse_args(['--export-file', 'Focus.md', '--to', str(result)]),
                 disk, password)
    require(result.read_text().endswith('# Edited\n'), 'Edit did not reopen the script in Notes')
    print('LUMASCRIPT DESKTOP PASS | studio, buttons, range error, Notes, preview, library, Text, reboot')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumascript-desktop-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        run(tmp, tmp / 'studio.img', lambda _: secret)
