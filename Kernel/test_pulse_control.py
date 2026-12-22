"""Use the production desktop and its own process controls in an offline ARM64 guest."""

from pathlib import Path
import re
import secrets
import tempfile
import time

import boot
import desktop
from test_fly import ask, guest
from test_lumascript import value
from test_markdown_desktop import show
from test_pulse import wait_frame
from test_pulse_restart import graphical
from test_system import require


def exercise(vm):
    def key(code, marker, mod=None):
        desktop.expect_event(vm, lambda: vm.key(code, mod), marker)

    def pulse():
        key('p', 'WM PULSE\n', 'ctrl')

    def click(x, y):
        vm.click(200 + x, 72 + y)  # Relative to the default 960×600 Pulse window.

    def select(index):
        click(100, 338 + 27 * (index - 1))

    def record(action, role, send):
        offset = len(vm.log())
        send()
        pattern = rf'WM PULSE {action} id={role:#x} serial=(0x[0-9a-f]+) free=(0x[0-9a-f]+)\n'
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            log = vm.log()[offset:]
            match = re.search(pattern, log)
            if match:
                # The kernel ignores confirmation until it has displayed the
                # dialog. Check the action-specific badge before proceeding.
                if action.startswith('ARM '):
                    badge = bytes.fromhex('ffe6de' if action == 'ARM STOP' else 'd9f4ed')
                    wait_frame(vm, lambda rgb: desktop.crop(rgb, 472, 329, 38, 38).count(badge) > 160)
                return int(match[1], 16), int(match[2], 16)
            if 'APP STOP' in log or 'FATAL' in log or 'FAIL ' in log:
                break
            time.sleep(.025)
        raise RuntimeError(f'Missing {action} for role {role}\n{vm.log()[-640:]}')

    def stop(index, role, pages):
        select(index)
        serial, free = record('ARM STOP', role, lambda: click(732, 570))
        ended, more = record('STOP', role, lambda: click(587, 413))
        require(ended == serial and more == free + pages, f'Wrong release for role {role}')
        return serial, free

    def restart(index, role, pages=0):
        # A stopped instance must be selected again. Live restarts should
        # leave the free list unchanged, regardless of the window type.
        vm.key(str(index))
        serial, free = record('ARM RESTART', role, lambda: vm.key('r'))
        new, left = record('RESTARTED', role, lambda: vm.key('ret'))
        require(new > serial and left == free - pages, f'Wrong restart for role {role}')
        return new, left

    # Keep an unsaved edit and a cursor in the middle of the document.
    key('f4', 'WM OPEN id=0x4')
    show(vm, 'Draft.md')
    vm.type('Stash')
    vm.key('left')
    pulse()
    offset = len(vm.log())
    select(2)  # The System process hosts Pulse and is protected.
    vm.key('r')
    vm.key('s')
    select(1)  # A dirty Notes instance must refuse Stop.
    vm.key('s')
    key('f2', 'WM OPEN id=0x1')
    require('WM PULSE ARM' not in vm.log()[offset:], 'A protected action reached confirmation')
    pulse()
    notes, initial = restart(1, 1)
    key('f2', 'WM OPEN id=0x1')
    vm.type('Z')
    key('s', 'WM SAVED bytes=0xa', 'ctrl')
    pulse()

    # Cancel explicitly, then navigate away from another confirmation.
    # Returning to Pulse must require a new confirmation for that serial.
    select(1)
    armed = record('ARM STOP', 1, lambda: click(732, 570))
    require(armed == (notes, initial), 'Restarted Notes was replaced before confirmation')
    desktop.expect_event(vm, lambda: click(373, 413), 'WM PULSE CANCEL')
    select(1)
    record('ARM STOP', 1, lambda: vm.key('s'))
    key('f1', 'WM OPEN id=0x3')
    pulse()
    vm.key('ret')
    key('f2', 'WM OPEN id=0x1')
    require('WM PULSE STOP' not in vm.log(), 'Confirmation survived cancel or focus loss')
    pulse()

    # A displayed request expires even without further input. Enter must
    # no longer apply the old request after that point.
    select(1)
    record('ARM STOP', 1, lambda: vm.key('s'))
    offset = len(vm.log())
    deadline = time.monotonic() + 20
    while 'WM PULSE CANCEL' not in vm.log()[offset:]:
        require(time.monotonic() < deadline, 'Pending action did not expire')
        time.sleep(.1)
    vm.key('ret')
    select(1)
    record('ARM STOP', 1, lambda: vm.key('s'))
    key('esc', 'WM PULSE CANCEL')
    require('WM PULSE STOP' not in vm.log(), 'Expired request changed the app')

    # Closing via Pulse really releases memory, unlike hiding a window.
    ended, free = stop(1, 1, 28)
    require((ended, free) == (notes, initial), 'Unexpected Notes target')
    serial, returned = record('START', 1, lambda: vm.key('f2'))
    require(serial > ended and returned == initial, 'Notes shortcut did not restore its allocation')
    pulse()
    # Help, Files, Luma and Web. Web uses window 6 but role 10 and a
    # larger address space. All must leave Pulse available for restart.
    for row, role, pages in ((3, 3, 28), (4, 4, 28), (5, 5, 28), (6, 10, 1591)):
        ended, free = stop(row, role, pages)
        serial, returned = restart(row, role, pages)
        require(serial > ended and returned == free, f'Allocation changed for role {role}')
    key('f9', 'WM OPEN id=0x6')

    # Opening Count also creates a transient planner. The script slot is
    # the eighth role in this session. Its detached window is number 7.
    key('f5', 'WM OPEN id=0x5')
    vm.type('fly script open Count')
    key('ret', 'WM OPEN id=0x7')
    action = 'WM SCRIPT ACTION id=0x7 op=0x50 failed=0x0'
    key('1', action)
    pulse()
    ended, free = stop(8, 12, 28)
    serial, returned = restart(8, 12, 28)
    require(serial > ended and returned == free, 'Script slot was not recreated')
    key('esc', 'WM CLOSE id=0x2')
    key('1', action)
    log = vm.log()
    require(log.count('WM SAVED') == 1 and log.count(action) == 2, 'Unexpected action replay')
    require(log.count('WM PULSE STOP id=') == 6 and log.count('WM PULSE RESTARTED id=') == 6,
            'Unexpected number of manual actions')
    for bad in ('APP STOP', 'WM DENIED', 'BROWSER HTTP', 'Draft.md', 'Stash', 'Count.md'):
        require(bad not in log, 'Desktop failure, unexpected network activity or log disclosure')


def run(tmp, disk, password):
    with guest(disk, password) as uart:
        ask(uart, 'note Draft.md Seed', 'Note saved')
        ask(uart, 'fly script new Count counter 1', 'Count.md')
        label = re.search(r'show "([^"]+)"', ask(uart, 'read Count.md', 'state '))[1]
    with graphical(tmp, disk, password, boot.KERNEL) as vm:
        exercise(vm)
    with guest(disk, password) as uart:
        ask(uart, 'read Draft.md', 'SeedStasZh')
        value(uart, 'run Count', label, 2)
    print('PULSE CONTROL PASS | protected System, draft, cancel, expiry, stop, restart, frames, built-ins, script, reboot')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-control-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)
        run(tmp, tmp / 'test.img', lambda _: secret)
