"""Verify Lumafly on disposable encrypted volumes through the real desktop and console."""
from contextlib import contextmanager
import mmap
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import boot
import desktop
from guest import Guest
import launch
from test_agent_dialog import ask
from test_system import require


def machine(tmp, actual, days=0):
    # Keep deadlines deterministic across restarts without changing the host clock.
    with patch.object(boot, 'wall_clock', return_value=(1800000000 + days * 86400, 0)):
        args = boot.machine(tmp=tmp) + launch.drive(actual)
    require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
    return args


@contextmanager
def console(disk, password, grow=False, days=0):
    with launch.volume(disk, password, large=grow) as (actual, key, _, publish):
        args = machine(disk.parent, actual, days) + ['-display', 'none']
        if grow:
            # Use the same private working copy and explicit migration flag as app installation.
            require(actual != disk and disk.stat().st_size == launch.HEADER + launch.VAULT,
                    'Expected a private copy of a 256 MiB volume')
            args += boot.flag(0xc300c058, 1)
        with launch.running(args, disk.parent, key) as uart:
            uart.until(b'READY h help')
            uart.send(b'o')
            uart.until(b'Luma > ')
            yield uart
        publish()


def replace_project(disk, password, new_text):
    # The allocator assigns the first free slot. Deleting the only child
    # and then its parent lets us reuse both IDs, names and file types.
    tmp = disk.parent
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = machine(tmp, actual) + boot.blob(0xc300c008, control) + launch.graphics(tmp)
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            desktop.expect_event(vm, lambda: vm.key('f4'), 'WM OPEN id=0x4')

            def select_project():
                vm.key('f')
                vm.type('Orbit')
                vm.key('ret')

            select_project()
            desktop.file_action(vm, 'ret', 5)
            vm.key('delete')
            desktop.file_action(vm, 'ret', 12)
            desktop.file_action(vm, 'backspace', 13)
            select_project()
            vm.key('delete')
            desktop.file_action(vm, 'ret', 12)
            vm.key('o')
            vm.type('Orbit')
            desktop.file_action(vm, 'ret', 7)
            select_project()
            desktop.file_action(vm, 'ret', 5)
            vm.key('n')
            vm.type('Plan.txt')
            desktop.file_action(vm, 'ret', 6)
            desktop.file_action(vm, 'ret', 5)
            vm.type(new_text)
            desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), f'WM SAVED bytes={len(new_text):#x}')
            require(new_text not in vm.log(), 'Private document text leaked into the desktop log')


def check_disk(disk, large, *markers):
    size = launch.LARGE_VAULT if large else launch.VAULT
    require(disk.stat().st_size == launch.HEADER + size, 'Unexpected disk size')
    with disk.open('rb') as src, mmap.mmap(src.fileno(), 0, access=mmap.ACCESS_READ) as image:
        expected = b'LVAULT07' if large else b'LVAULT06'
        require(image[launch.HEADER:launch.HEADER + 8] == expected, 'Unexpected vault format')
        for marker in markers:
            require(image.find(marker.encode('ascii')) == -1, 'Plaintext on the guest volume')


def test_storage(tmp):
    disk = tmp / 'fly.img'
    secret = secrets.token_hex(18)
    fact = 'tea-' + secrets.token_hex(10)
    reminder = 'Water-' + secrets.token_hex(10)

    def password(new):
        return secret

    with console(disk, password) as uart:
        ask(uart, 'create a project Orbit', 'Project created', 'Orbit/Plan.txt')
        ask(uart, 'fly remember drink ' + fact, 'Remembered locally')
        ask(uart, 'fly backup 1d Orbit', 'Orbit')
        ask(uart, 'fly every 1w ' + reminder, reminder)
        ask(uart, 'list', '1 entry', 'Orbit/')
        for name in ('Lumafly', 'LUMA.SYS', '../Lumafly'):
            ask(uart, 'read ' + name, 'Item not found')
    check_disk(disk, False, fact, reminder)
    with console(disk, password) as uart:
        ask(uart, 'show the project', 'Active project', 'Orbit')
        ask(uart, 'fly project', 'Orbit')
        ask(uart, 'fly memory drink', fact)
        ask(uart, 'fly agenda 1', 'Orbit')

    replace_project(disk, password, 'Second')
    with console(disk, password) as uart:
        ask(uart, 'show the project', 'Choose a project')
        ask(uart, 'fly project', 'Nothing saved yet')
        ask(uart, 'fly project 1', 'No matching memory')
        ask(uart, 'fly run 1', 'Check the backup target or disk')
        ask(uart, 'list', '1 entry', 'Orbit/')
        ask(uart, 'read Orbit/Plan.txt', 'Second')
        ask(uart, 'fly cancel 1', 'Task removed')
        ask(uart, 'fly auto off', 'Recent project memory is off')
        ask(uart, 'use project Orbit', 'Active project')
        ask(uart, 'fly backup 1d Orbit', 'Orbit')
    print('FLY STORAGE PASS | encrypted facts, private paths, manual backup rejects reused ID')

    with console(disk, password, grow=True) as uart:
        ask(uart, 'fly auto', 'memory is off')
        ask(uart, 'show the project', 'Choose a project')
        ask(uart, 'fly memory drink', fact)
        ask(uart, 'fly agenda 1', 'Orbit')
        ask(uart, 'fly agenda 2', reminder)
        # A nonzero lifetime must migrate with the scheduled target.
        ask(uart, 'fly run 1', 'Fly-001')
        ask(uart, 'read Fly-001/Plan.txt', 'Second')
        ask(uart, 'use project Orbit', 'Active project')
    check_disk(disk, True, fact, reminder, 'Fly-001')
    with console(disk, password) as uart:
        ask(uart, 'fly auto', 'memory is off')
        ask(uart, 'show the project', 'Choose a project')
        ask(uart, 'fly memory drink', fact)
        ask(uart, 'fly agenda 2', reminder)
        ask(uart, 'fly auto on', 'Recent project memory is on')
        ask(uart, 'use project Orbit', 'Active project')
    print('FLY GROW PASS | preferences, memories, tasks and target lifetime survive 256 to 512 MiB')

    replace_project(disk, password, 'Third')
    with console(disk, password, days=2) as uart:
        ask(uart, 'show the project', 'Choose a project')
        ask(uart, 'fly project', 'Nothing saved yet')
        ask(uart, 'fly agenda 1', 'Check the backup target or disk', 'Runs 1', 'Fly-001')
        ask(uart, 'list', '2 entries', 'Orbit/', 'Fly-001/')
        ask(uart, 'read Orbit/Plan.txt', 'Third')
        ask(uart, 'read Fly-001/Plan.txt', 'Second')
        ask(uart, 'fly forget all', 'Tasks are unchanged')
        ask(uart, 'fly memory drink', 'No matching memory')
        ask(uart, 'fly agenda 2', reminder)
        ask(uart, 'fly cancel 1', 'Task removed')
        ask(uart, 'fly cancel 2', 'Task removed')
    with console(disk, password, days=2) as uart:
        ask(uart, 'fly agenda', 'No tasks yet')
        ask(uart, 'fly memory drink', 'No matching memory')
        ask(uart, 'list', '2 entries', 'Orbit/', 'Fly-001/')
    print('FLY RESTART PASS | no stale scheduled copy, separate memory and task deletion')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumafly-storage-') as name:
        test_storage(Path(name))
