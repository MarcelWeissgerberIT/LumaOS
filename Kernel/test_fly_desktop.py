"""Drive the real LumaFLY dashboard, then inspect the saved records after a cold boot."""
from pathlib import Path
import secrets
import tempfile
import time

import boot
import desktop
from guest import Guest
from locales import compile as texts
import launch
from test_system import require

MEMORY_KEY = 'preferred_colour'
MEMORY_VALUE = 'Violet Blue ' * 6 + 'Sapphire'


def exercise(vm):
    def click(x, y):
        # Coordinates inside the default 620 x 526 Luma window.
        vm.click(133 + x, 129 + y)

    def submit(action):
        desktop.expect_event(vm, action, 'WM AGENT op=0x2a')

    def blocked_enter():
        count = vm.log().count('WM AGENT op=0x2a')
        vm.key('ret')
        time.sleep(.15)
        require(vm.log().count('WM AGENT op=0x2a') == count, 'Invalid fields sent to LumaFLY')

    # Preserve both the last question and the displayed reply under the dashboard.
    vm.type('status')
    desktop.expect_event(vm, lambda: vm.key('ret'), 'WM AGENT op=0x15')
    time.sleep(.25)
    frame = desktop.capture(vm)
    original = desktop.crop(frame, 174, 231, 470, 215)

    def check_chat():
        deadline = time.monotonic() + 5
        while original != desktop.crop(desktop.capture(vm), 174, 231, 470, 215):
            require(time.monotonic() < deadline, 'LumaFLY lost the chat on return')
            time.sleep(.05)

    # Sample the unhovered bird before its 48px dock tile enlarges.
    # Require the blue background, silver wing and turquoise plumage.
    tile = desktop.crop(frame, 520, 697, 40, 40)
    pixels = list(zip(tile[::3], tile[1::3], tile[2::3]))
    require(sum(r < 45 and g < 95 and b > g + 35 for r, g, b in pixels) > 400
            and sum(min(r, g, b) > 155 for r, g, b in pixels) > 80
            and sum(g > 165 and b > 165 and r + 45 < g for r, g, b in pixels) > 25,
            'Missing LumaFLY bird in the dock')

    def check_tab(left):
        deadline = time.monotonic() + 5
        while True:
            tab = desktop.crop(desktop.capture(vm), 133 + left, 129 + 67, 117, 36)
            if tab.count(bytes.fromhex('006e65')) > 1500:
                return
            require(time.monotonic() < deadline, 'Expected active LumaFLY tab')
            time.sleep(.05)

    # Both launchers use Luma's existing window. A second bird click must
    # leave the panel interactive, so switch from Tasks to Memory afterwards.
    desktop.expect_event(vm, lambda: vm.click(540, 720), 'WM OPEN id=0x5')
    check_tab(247)
    desktop.expect_event(vm, lambda: vm.click(540, 720), 'WM OPEN id=0x5')
    click(425, 82)
    vm._move(904, 531)
    check_tab(368)
    desktop.expect_event(vm, lambda: vm.click(470, 720), 'WM OPEN id=0x5')
    check_chat()
    click(516, 73)
    click(425, 82)   # Memory
    # The longest supported key and value must fit in one command.
    for name, value in ((MEMORY_KEY, MEMORY_VALUE), ('sample', 'RemoveMe')):
        click(492, 483)
        vm.type(name)
        vm.key('ret')
        vm.type(value)
        if name == 'sample':
            click(120, 194)
            vm.type(' x')
            blocked_enter()  # A second word in a key must never become part of the value.
            vm.key('backspace')
            vm.key('backspace')
        submit(lambda: vm.key('ret'))
        vm.key('esc')

    click(174, 294)  # Second memory
    click(526, 481)  # Removing an entry requires a second click.
    submit(lambda: click(526, 481))
    vm.key('esc')
    click(305, 83)   # Tasks
    click(314, 482)  # Repeat
    click(555, 333)  # Weekdays at 09:00
    vm.type('ReviewCalendar')
    click(65, 332)
    vm.key('backspace')
    vm.key('backspace')
    vm.type(' 0')
    blocked_enter()
    vm.key('backspace')
    vm.key('backspace')
    vm.type('00')
    submit(lambda: click(518, 482))
    vm.key('esc')
    click(168, 201)
    submit(lambda: click(398, 482))  # Pause, retaining the schedule
    vm.key('esc')
    click(314, 482)
    vm.type('Annual Review')
    click(65, 332)
    vm.type(' x')
    blocked_enter()
    for _ in range(4):
        vm.key('backspace')
    vm.type('525600m')
    submit(lambda: vm.key('ret'))
    vm.key('esc')
    click(513, 482)
    vm.type('   ')
    blocked_enter()  # A blank path cannot request a backup of the active project.
    vm.key('esc')
    vm.key('t', 'ctrl')
    check_chat()
    # A partial prompt is also preserved across a shortcut round trip.
    vm.type('stat')
    vm.key('t', 'ctrl')
    vm.key('esc')
    vm.type('us')
    desktop.expect_event(vm, lambda: vm.key('ret'), 'WM AGENT op=0x15')
    # Learn from direct chat input. The first task and first fact are manual,
    # so the badges must follow the actual slot indices in both views.
    for phrase in ('My favorite editor is Helix', 'I review my inbox every day at 09:00'):
        vm.type(phrase)
        submit(lambda: vm.key('ret'))
    vm.key('t', 'ctrl')

    def check_badge(x, y, manual=False):
        deadline = time.monotonic() + 5
        while True:
            image = desktop.capture(vm)
            def badge(at):
                rgb = desktop.crop(image, 133 + x, 129 + at, 120, 26)
                return rgb.count(bytes.fromhex('e4f3f0')) > 600
            if badge(y) and not (manual and badge(177)):
                return
            require(time.monotonic() < deadline, 'Missing or misplaced learning badge')
            time.sleep(.05)

    check_badge(428, 367, manual=True)
    click(180, 388)
    check_badge(44, 343)
    vm.key('esc')
    click(425, 82)
    check_badge(428, 272, manual=True)
    click(180, 294)
    check_badge(44, 343)
    vm.key('esc')
    # Cancelling must not dispatch the pending preference change.
    count = vm.log().count('WM AGENT op=0x2a')
    click(315, 482)
    vm.key('esc')
    check_badge(428, 272)
    require(vm.log().count('WM AGENT op=0x2a') == count, 'Learning toggled without confirmation')
    # Disabling history also disables learning. Turn both back on via
    # learning, then stop only learning and verify persistence after boot.
    for x in (110, 315, 315):
        click(x, 482)
        submit(lambda: click(515, 482))
        vm.key('esc')
        check_badge(428, 272)
    for item in ('APP STOP', 'WM DENIED', 'ReviewCalendar', 'Violet Blue', 'RemoveMe', 'Annual Review',
                 'Helix', 'inbox'):
        require(item not in vm.log(), 'Dashboard failure or private text in diagnostics')


def run(tmp, disk, password):
    with launch.volume(disk, password) as (actual, key, _, publish):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp) + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        require('-netdev' not in args and '-nic' in args, 'Unexpected network device')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            publish()
            exercise(vm)
    with launch.volume(disk, password) as (actual, key, _, _):
        args = boot.machine(tmp=tmp) + launch.drive(actual) + ['-display', 'none']
        with launch.running(args, tmp, key) as uart:
            uart.until(b'READY h help')
            uart.send(b'o')
            uart.until(b'Luma > ')
            uart.send(b'fly memory\r')
            memories = uart.until(b'Luma > ')
            expected = f'{MEMORY_KEY} = {MEMORY_VALUE}'.encode('ascii')
            require(expected in memories and b'RemoveMe' not in memories,
                    'The memory list did not survive reboot')
            uart.send(b'fly agenda 1\r')
            task = uart.until(b'Luma > ')
            require(all(word in task for word in (b'Paused', b'ReviewCalendar', b'Weekdays 09:00')),
                    'The paused weekday task was not restored')
            uart.send(b'fly agenda 2\r')
            routine = uart.until(b'Luma > ')
            require(b'Annual Review' in routine and b'Every 365d' in routine,
                    'The six-digit duration or task label changed')
            uart.send(b'fly memory editor\r')
            require(b'editor = Helix' in uart.until(b'Luma > '), 'Learned preference lost')
            uart.send(b'fly agenda 3\r')
            require(b'Paused' in uart.until(b'Luma > '), 'Learned routine was not paused')
            messages = texts.translations(texts.ROOT, 'fly')['en']
            for cmd, state in ((b'fly auto\r', 'AUTO_ON'), (b'fly learn\r', 'LEARN_OFF')):
                uart.send(cmd)
                require(messages[state] in uart.until(b'Luma > '), 'Incorrect setting after restart')
    print('LUMAFLY DESKTOP PASS | bird dock, retained chat, memory, removal, pause, learned badges, controls, restart')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumafly-desktop-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        run(tmp, tmp / 'dashboard.img', lambda _: secret)
