"""Use the LumaFLY form and controls, then check their effects after reboot."""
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

    def dashboard():
        desktop.expect_event(vm, lambda: vm.click(540, 720), 'WM OPEN id=0x5')

    def submit(x, y):
        desktop.expect_event(vm, lambda: click(x, y), 'WM AGENT op=0x2a')

    def invalid():
        offset = len(vm.log())
        vm.key('ret')
        time.sleep(.15)
        require('WM AGENT' not in vm.log()[offset:], 'Invalid workflow reached the agent')

    def show(x, y):
        offset = len(vm.log())
        desktop.expect_event(vm, lambda: click(x, y), 'WM FLOW READY')
        return vm.log()[offset:]

    dashboard()
    click(516, 134)  # New workflow, no active project
    invalid()
    vm.type('Aurora web')
    invalid()        # A project token cannot become an option.
    for _ in range(4):
        vm.key('backspace')
    # Preview must not launch any app. Return with the project still present.
    offset = len(vm.log())
    submit(343, 482)
    vm.key('esc')
    require('WM FLOW' not in vm.log()[offset:], 'Preview changed windows')
    require('WM FLOW WEB' not in show(522, 483), 'Unexpected Web request on setup')
    # The active project is now prefilled. Extend the default review
    # with a local page, backup and reminder, then schedule for weekdays.
    dashboard()
    vm.key('esc')
    click(516, 134)
    for x in (94, 244, 510):
        click(x, 281)
    click(534, 410)
    click(455, 364)
    for _ in range(2):
        vm.key('backspace')
    vm.type('60')
    invalid()
    for _ in range(2):
        vm.key('backspace')
    vm.type('15')
    submit(522, 483)
    vm.key('esc')
    # Pause, resume, then run early. Opening a result never reruns it.
    for _ in range(2):
        click(204, 201)
        submit(387, 483)
        vm.key('esc')
    click(204, 201)
    require('WM FLOW WEB' in show(271, 483), 'Run did not load the local Web report')
    dashboard()
    vm.key('esc')
    click(204, 201)
    require('WM FLOW WEB' in show(487, 399), 'Could not reopen the last output')
    dashboard()
    vm.key('esc')
    # One-shot handoff with the form's 5-minute preset.
    click(516, 134)
    click(487, 143)
    click(516, 281)  # Follow-up
    click(547, 232)  # Only when there is open work
    click(234, 419)
    submit(522, 483)
    for marker in ('APP STOP', 'WM DENIED', 'Aurora', 'BROWSER HTTP'):
        require(marker not in vm.log(), 'App failure, leaked project text or network request')


def run(tmp, disk, password):
    with launch.volume(disk, password) as (actual, key, _, publish):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        with patch.object(boot, 'wall_clock', return_value=(FRIDAY, 3600)):
            args = (boot.machine(tmp=tmp) + launch.drive(actual)
                    + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            publish()
            exercise(vm)
    with guest(disk, password, stamp=FRIDAY + 30) as uart:
        ask(uart, 'fly agenda 1', 'Scheduled', 'Aurora handoff', 'Weekdays 09:15',
            'Runs 1', 'Fly-001.html', 'Backup Fly-001', '30m')
        ask(uart, 'fly agenda 2', 'Aurora/Fly-001.txt')
        later = ask(uart, 'fly agenda 3', 'Scheduled', 'Aurora handoff', 'Runs 0', 'If open tasks remain')
        require('In 5m' in later or 'In 6m' in later, 'Unexpected one-shot delay')
        entries = ask(uart, 'list Aurora', 'Plan.txt', 'Fly-001.txt', 'Fly-001.html')
        require('Fly-002' not in entries, 'Opening a result reran the workflow')
    print('FLOW UI PASS | validation, preview, setup, active project, options, time, controls, reopen, restart')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumafly-form-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        run(tmp, tmp / 'flow.img', lambda _: secret)
