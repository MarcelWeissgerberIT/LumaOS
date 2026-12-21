"""Create and operate local LumaScript apps through the offline desktop."""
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
from test_fly import DAY, FRIDAY, ask, guest
from test_lumascript import value
from test_system import require


def exercise(vm):
    def click(x, y):
        vm.click(133 + x, 129 + y)

    def send(action):
        desktop.expect_event(vm, action, 'WM AGENT op=0x2e')

    def blocked(action):
        previous = len(vm.log())
        action()
        time.sleep(.15)
        require('WM AGENT' not in vm.log()[previous:], 'Unexpected submission')

    def number(accept):
        # A screendump can catch a half-painted digit during a redraw.
        last = None
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            area = desktop.crop(desktop.capture(vm), 133 + 220, 129 + 249, 120, 32)
            if area == last and area.count(bytes.fromhex('006e65')) > 10 and accept(area):
                return area
            last = area
            time.sleep(.07)
        raise RuntimeError('No matching value painted by the app')

    desktop.expect_event(vm, lambda: vm.click(540, 720), 'WM OPEN id=0x5')
    desktop.expect_event(vm, lambda: vm.drag(740, 642, 679, 506), 'WM RESIZE w=0x230 h=0x20c')
    vm.key('s')
    click(413, 135)
    blocked(lambda: click(448, 480))
    vm.type('I need a water tracker, 8 glasses per day')
    blocked(lambda: vm.key('ret'))  # Move to the name field.
    vm.type('Drink')
    send(lambda: vm.key('ret'))  # Occupied name. Keep the whole draft.
    vm.key('esc')
    vm.key('ret')
    vm.type('s')
    send(lambda: click(448, 480))
    zero = number(lambda area: True)
    send(lambda: vm.key('1'))
    one = number(lambda area: area != zero)
    # A double click or an Enter key must not clear the stored value.
    click(438, 480)
    blocked(lambda: click(438, 480))
    blocked(lambda: vm.key('ret'))
    vm.key('esc')
    number(lambda area: area == one)
    click(438, 480)
    send(lambda: click(150, 335))
    number(lambda area: area == zero)
    send(lambda: vm.key('1'))
    number(lambda area: area == one)

    # Picking an example fills the prompt, then creating the automation
    # shows a preview. Neither operation grants permission to schedule it.
    vm.key('esc')
    vm.key('f7')
    # A description that did not fit must not be sent as a shorter one.
    click(180, 325)
    vm.type('W' * 59)
    blocked(lambda: click(448, 480))
    blocked(lambda: click(413, 325))
    vm.key('ret')
    for _ in 'Drinks':
        vm.key('backspace')
    vm.type('Breaks')
    send(lambda: vm.key('ret'))
    blocked(lambda: vm.key('ret'))
    vm.key('esc')
    for marker in ('APP STOP', 'WM DENIED', 'BROWSER HTTP', 'glasses', 'Drinks', 'Breaks'):
        require(marker not in vm.log(), 'App failure, leak or unexpected network request')


def run(tmp, disk, password):
    with guest(disk, password) as uart:
        ask(uart, 'fly script new Drink status', 'Drink.md')
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        # Match the local day of the two console boots for a daily counter.
        with patch.object(boot, 'wall_clock', return_value=(FRIDAY, 3600)):
            args = (boot.machine(tmp=tmp, language='en') + launch.drive(actual)
                    + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none',
                'Expected offline guest')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            exercise(vm)
    with guest(disk, password) as uart:
        ask(uart, 'read Drink.md', ': Text')
        source = ask(uart, 'read Drinks.md', '```lumascript', ': Int', '>= 8 ', 'reset daily')
        label = re.search(r'show "([^"]+)"', source)
        require(label, 'Missing label in generated app')
        value(uart, 'run Drinks', label[1], 1)
        ask(uart, 'read Breaks.md', 'automation "', 'every 25m', 'remind "')
        ask(uart, 'fly agenda', 'No tasks')
    with guest(disk, password, FRIDAY + DAY) as uart:
        value(uart, 'run Drinks', label[1], 0)
    print('SCRIPT AI DESKTOP PASS | free input, revision, example, preview, reset, persistence')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumascript-ai-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        run(tmp, tmp / 'studio.img', lambda _: secret)
