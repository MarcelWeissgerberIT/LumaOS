"""Verify durable LumaScript state on disposable, offline ARM64 guests."""
import argparse
from functools import partial
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import desktop
from guest import Guest
import launch
from test_fly import DAY, FRIDAY, PROMPT, ask, guest
from test_fly_storage import check_disk, console, machine
from test_lumascript import block, install, value
from test_system import require
from test_vault import digest, toggle


COUNT = block('''app "Reading log"
state pages: Int = 7
show "Pages" pages
when pages >= 11 "On target"
button "Read" add pages 4
button "Undo" sub pages 10''')
MODE = block('''app "Availability"
state mode: Text = "Ready"
show "Desk" mode
when mode == "Away" "Back at noon"
button "Break" set mode "Away"
button "Return" set mode "Ready"''')
COUNTDOWN = block('''app "Countdown"
state left: Int = 1
show "Left" left
when left <= 0 "Complete"
button "Finish" sub left 1''')


def files(disk, password):
    # Keep one node, free another for reuse and change a third in Notes.
    tmp = disk.parent
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = machine(tmp, actual) + boot.blob(0xc300c008, control) + launch.graphics(tmp)
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            desktop.expect_event(vm, lambda: vm.key('f4'), 'WM OPEN id=0x4')

            def select(name):
                vm.key('f')
                vm.type(name)
                vm.key('ret')

            select('Read.md')
            vm.key('r')
            vm.type('Renamed.md')
            desktop.file_action(vm, 'ret', 8)
            select('Twin.md')
            vm.key('delete')
            desktop.file_action(vm, 'ret', 12)
            select('Mode.md')
            desktop.file_action(vm, 'ret', 5)
            vm.type('# Changed\n')
            desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), 'WM SAVED bytes=')


def persistence(disk, password):
    install(disk, password, 'Read', COUNT)
    install(disk, password, 'Twin', COUNT)
    install(disk, password, 'Mode', MODE)
    install(disk, password, 'Countdown', COUNTDOWN)
    with guest(disk, password) as u:
        ask(u, 'fly remember drink tea', 'Remembered')
        value(u, 'run Read', 'Pages', 7)
        ask(u, 'fly script press Read 2', 'L10')
        value(u, 'press Read 1', 'Pages', 11)
        value(u, 'run Twin', 'Pages', 7)
        value(u, 'press Twin 1', 'Pages', 11)
        value(u, 'press Twin 1', 'Pages', 15)
        value(u, 'run Mode', 'Desk', 'Ready')
        value(u, 'press Mode 1', 'Desk', 'Away')
        require('Complete' not in value(u, 'run Countdown', 'Left', 1), 'Premature condition')
        require('Complete' in value(u, 'press Countdown 1', 'Left', 0), 'Missing condition')
        ask(u, 'fly script new Pause reminder 25', 'Preview')
        ask(u, 'fly script reset Pause')
        ask(u, 'fly agenda', 'No tasks')
    check_disk(disk, False, 'Reading log', 'Back at noon', 'Mode.md')
    before = digest(disk)
    with guest(disk, password) as u:
        ask(u, 'fly script press Read 1', 'Open this script again')
        ask(u, 'fly script check Read', 'Valid')
        ask(u, 'fly script list', 'Read.md', 'Twin.md', 'Mode.md')
        ask(u, 'fly script press Read 4', 'buttons')
        require('On target' in value(u, 'run Read', 'Pages', 11), 'Lost the Int condition')
        require('Back at noon' in value(u, 'run Mode', 'Desk', 'Away'), 'Lost the Text condition')
        require('Complete' in value(u, 'run Countdown', 'Left', 0), 'Lost the countdown at zero')
        value(u, 'run Twin', 'Pages', 15)
    require(before == digest(disk), 'Read-only operations rewrote the volume')
    print('SCRIPT STATE PASS | Int, Text, conditions, isolation, check and reload without writes')

    files(disk, password)
    install(disk, password, 'Twin', COUNT)
    with guest(disk, password) as u:
        value(u, 'run Renamed', 'Pages', 11)
        value(u, 'run Mode', 'Desk', 'Ready')
        value(u, 'press Mode 1', 'Desk', 'Away')
        value(u, 'run Twin', 'Pages', 7)
        value(u, 'press Twin 1', 'Pages', 11)
        value(u, 'press Twin 2', 'Pages', 1)
        ask(u, 'fly script press Twin 2', 'L10')
    print('SCRIPT IDENTITY PASS | rename, changed Markdown, deleted and recreated identical node')

    with console(disk, password, grow=True) as u:
        value(u, 'run Renamed', 'Pages', 11)
        value(u, 'run Mode', 'Desk', 'Away')
        value(u, 'run Twin', 'Pages', 1)
        value(u, 'press Twin 1', 'Pages', 5)
    check_disk(disk, True, 'Reading log', 'Back at noon', 'Mode.md')
    with guest(disk, password) as u:
        ask(u, 'fly memory drink', 'tea')
        ask(u, 'fly forget all', 'Tasks are unchanged')
        value(u, 'run Twin', 'Pages', 5)
        value(u, 'run Mode', 'Desk', 'Away')
        value(u, 'run Renamed', 'Pages', 11)
        value(u, 'reset Renamed', 'Pages', 7)
        value(u, 'reset Mode', 'Desk', 'Ready')
    with guest(disk, password) as u:
        value(u, 'run Mode', 'Desk', 'Ready')
        value(u, 'run Renamed', 'Pages', 7)
        value(u, 'run Twin', 'Pages', 5)
    print('SCRIPT GROW PASS | 256 to 512 MiB, nonzero lifetime, independent memory, reset')

    # Simulate a changed device between opening an app and pressing its
    # button. The guest must refuse to publish either disk or UI changes.
    before = digest(disk)
    with guest(disk, password) as u:
        value(u, 'run Twin', 'Pages', 5)
        toggle(disk, launch.HEADER + 24)
        try:
            result = ask(u, 'fly script press Twin 1', 'STORAGE DENIED')
            require('Pages' not in result, 'Published an unsaved app value')
        finally:
            toggle(disk, launch.HEADER + 24)
    require(before == digest(disk), 'Guest wrote to a changed volume')
    with guest(disk, password) as u:
        value(u, 'run Twin', 'Pages', 5)
    print('SCRIPT REFUSAL PASS | changed device rejected, prior value intact')


def rollover(disk, password):
    daily = COUNT.replace('show ', 'reset daily\nshow ')
    install(disk, password, 'Today', daily)
    install(disk, password, 'Desk', MODE.replace('show ', 'reset daily\nshow '))
    install(disk, password, 'AllTime', COUNT)
    install(disk, password, 'Twice', daily.replace('show ', 'reset daily\nshow '))
    install(disk, password, 'Invalid', daily.replace('reset daily', 'reset 09:00'))
    with guest(disk, password) as u:
        ask(u, 'fly script check Twice', 'L11')
        ask(u, 'fly script check Invalid', 'L08')
        value(u, 'run AllTime', 'Pages', 7)
        value(u, 'press AllTime 1', 'Pages', 11)
        value(u, 'run Desk', 'Desk', 'Ready')
        value(u, 'press Desk 1', 'Desk', 'Away')
        value(u, 'run Today', 'Pages', 7)
        value(u, 'press Today 1', 'Pages', 11)
    with guest(disk, password, stamp=0) as u:
        # A missing boot clock must not reset a progress tracker.
        value(u, 'run Today', 'Pages', 11)
        value(u, 'press Today 1', 'Pages', 15)
    # 23:00 UTC is midnight in this guest. Use its own reminder to
    # observe the transition while the app stays open across midnight.
    midnight = FRIDAY + 15 * 3600
    with guest(disk, password, stamp=midnight - 10, zone=3600) as u:
        ask(u, 'fly daily 00:00 Midnight', 'Scheduled')
        value(u, 'run Today', 'Pages', 15)
        u.until(b'LumaFLY  /  Due tasks', 20)
        u.until(PROMPT)
        value(u, 'press Today 1', 'Pages', 11)
        ask(u, 'fly cancel 1', 'removed')
    with guest(disk, password, stamp=midnight + 120, zone=3600) as u:
        value(u, 'run Today', 'Pages', 11)
        value(u, 'run Desk', 'Desk', 'Ready')
        value(u, 'run AllTime', 'Pages', 11)
    with guest(disk, password, stamp=midnight + DAY + 120, zone=3600) as u:
        value(u, 'run Today', 'Pages', 7)
        value(u, 'run AllTime', 'Pages', 11)
        ask(u, 'fly agenda', 'No tasks')
    print('SCRIPT DAILY PASS | missing clock, open across local midnight, next boot, opt-in only')


def upgrade(kernel, disk, password):
    with patch.object(boot, 'machine', partial(boot.machine, kernel=kernel)):
        with guest(disk, password) as u:
            ask(u, 'fly script new Earlier counter 4', 'Earlier.md')
            value(u, 'press Earlier 1', 'Count', 4)
            ask(u, 'fly remember drink tea', 'Remembered')
    with guest(disk, password) as u:
        ask(u, 'fly memory drink', 'tea')
        value(u, 'run Earlier', 'Count', 0)
        value(u, 'press Earlier 1', 'Count', 4)
    with guest(disk, password) as u:
        value(u, 'run Earlier', 'Count', 4)
    print('SCRIPT UPGRADE PASS | earlier LumaScript volume starts with an empty state table')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--legacy-kernel', type=Path, help='ELF from the first LumaScript release')
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='lumascript-state-') as name:
        root = Path(name)
        secret = secrets.token_hex(18)
        persistence(root / 'state.img', lambda _: secret)
        rollover(root / 'daily.img', lambda _: secret)
        if options.legacy_kernel:
            upgrade(options.legacy_kernel.resolve(strict=True), root / 'old.img', lambda _: secret)
