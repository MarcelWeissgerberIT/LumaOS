"""Extend a saved app and operate its fields and list in an offline ARM64 desktop."""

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
from test_lumascript import block, install, value
from test_system import require


def exercise(vm):
    def expect(marker, action):
        desktop.expect_event(vm, action, marker)

    def blocked(action):
        start = len(vm.log())
        action()
        time.sleep(.15)
        log = vm.log()[start:]
        for marker in ('WM AGENT', 'WM SCRIPT ACTION', 'WM CLOSE'):
            require(marker not in log, f'Unexpected operation {log}')

    def action(op, trigger, failed=0):
        expect(f'WM SCRIPT ACTION id=0x7 op={op:#x} failed={failed:#x}', trigger)

    def studio(x, y):
        vm.click(133 + x, 129 + y)

    def window(x, y):
        vm.click(706 + x, 82 + y)

    expect('WM OPEN id=0x5', lambda: vm.click(540, 720))
    vm.key('s')
    vm.type('Board')
    studio(320, 132)  # Extend app
    studio(175, 330)  # Add a list
    expect('WM AGENT op=0x2e', lambda: studio(497, 483))
    blocked(lambda: studio(497, 483))  # Double click and Enter cannot approve.
    blocked(lambda: vm.key('ret'))
    expect('WM OPEN id=0x7', lambda: studio(120, 483))

    # The copy keeps the original counter and gains an input and a list.
    action(80, lambda: window(72, 534))
    action(80, lambda: vm.key('ret'), failed=1)  # Empty entry
    vm.key('esc')
    vm.type('W' * 25)
    blocked(lambda: vm.key('ret'))  # Never persist a truncated input
    for _ in range(24):
        vm.key('backspace')
    for item in ('Tea', 'Coffee', 'Rice', 'Nuts', 'Bread', 'Beans', 'Oats', 'Milk'):
        vm.type(item)
        action(80, lambda: vm.key('ret'))
    vm.type('Apple')
    action(80, lambda: vm.key('ret'), failed=1)  # Full list
    vm.key('esc')
    window(510, 257)  # First page
    action(82, lambda: window(520, 301))  # Remove Tea, preserve the Apple draft
    action(80, lambda: window(525, 534))  # Fourth button appends the draft
    window(379, 86)  # Confirm reset
    blocked(lambda: vm.key('ret'))
    vm.key('esc')
    expect('WM CLOSE id=0x7', lambda: vm.key('esc'))

    # Save both fields together, including an edited numeric value.
    vm.key('t', 'ctrl')
    vm.type('fly script run Survey')
    expect('WM OPEN id=0x7', lambda: vm.key('ret'))
    vm.type('Alice')
    vm.key('down')
    vm.key('backspace')
    vm.type('3a')
    blocked(lambda: vm.key('s', 'ctrl'))
    vm.key('backspace')
    vm.type('42')
    action(81, lambda: vm.key('s', 'ctrl'))
    window(415, 160)
    vm.type(' Draft')
    blocked(lambda: window(589, 27))  # X needs explicit approval when dirty.
    blocked(lambda: vm.key('ret'))
    vm.key('esc')
    blocked(lambda: vm.key('esc'))
    expect('WM CLOSE id=0x7', lambda: window(150, 480))

    for marker in ('APP STOP', 'WM DENIED', 'BROWSER HTTP', 'Alice', 'Survey', 'Board', 'Apple'):
        require(marker not in vm.log(), 'Renderer failure, unexpected network access or log leak')


def run(tmp, disk, password):
    install(disk, password, 'Survey', block('''window "Survey"
state user: Text = ""
state score: Int = 0
field "Name" user
field "Score" score'''))
    with guest(disk, password) as uart:
        ask(uart, 'fly script new Board counter 2', 'Board.md')
        value(uart, 'press Board 1', 'Count', 2)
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
        original = ask(uart, 'read Board.md', 'app "Board"')
        require('append' not in original, 'Extending changed the original')
        value(uart, 'run Board', 'Count', 2)
        ask(uart, 'read Board-2.md', 'window "Board"')
        ask(uart, 'fly script run Board-2', 'Count 4', 'List 8')
        rows = ask(uart, 'fly script rows Board-2', '1 Coffee', '7 Milk', '8 Apple')
        require('Tea' not in rows, 'Removed item came back')
        form = ask(uart, 'fly script run Survey', 'Name Alice', 'Score 42')
        require('Draft' not in form, 'Discarded draft was saved')
    print('SCRIPT EXTEND DESKTOP PASS | copy, preview, fields, 8 rows, drafts, discard, reboot')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumascript-extend-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        run(tmp, tmp / 'studio.img', lambda _: secret)
