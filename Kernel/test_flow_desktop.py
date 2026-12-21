"""Use real ARM64 app IPC, then inspect the saved documents on a second boot."""
from pathlib import Path
import secrets
import tempfile
import time

import boot
import desktop
from guest import Guest
import launch
from test_fly import ask, guest
from test_system import require


def exercise(vm):
    def key(name, event, modifier=None):
        desktop.expect_event(vm, lambda: vm.key(name, modifier), event)

    def request(goal, partial=False):
        key('f5', 'WM OPEN id=0x5')
        vm.type(f'fly flow Aurora {goal}')
        before = len(vm.log())
        key('ret', 'WM FLOW PARTIAL' if partial else 'WM FLOW READY')
        log = vm.log()[before:]
        require('WM AGENT op=0x2a' in log, 'Flow did not run through LumaFLY')
        if not partial:
            require('WM CLOSE id=0x5' in log, 'Launcher left visible behind the workspace')
            require('WM SNAP x=0x16' in log and 'WM SNAP x=0x2b2' in log
                    and 'WM OPEN id=0x4' in log and 'WM OPEN id=0x1' in log
                    and 'WM LOAD bytes=' in log, 'Missing side-by-side project and note')
        return log

    request('start')
    # A shorter fence within the example must not activate its TODO.
    vm.type('````\n```\nTODO: Example\n````\n- [ ] Publish draft\n')
    key('s', 'WM SAVED bytes=', 'ctrl')
    key('f9', 'WM OPEN id=0x6')
    vm.type('luma://models')  # The unsubmitted address must survive the new tab.
    log = request('handoff')
    require('WM FLOW WEB' in log and 'WM OPEN id=0x6' in log
            and 'BROWSER HTTP' not in vm.log(), 'Expected a local document in Web')
    vm.key('f', 'ctrl')
    vm.type('Aurora')
    deadline = time.monotonic() + 5
    while True:
        page = desktop.crop(desktop.capture(vm), 48, 222, 590, 380)
        if bytes.fromhex('ffdf8d') * 6 in page:
            break
        require(time.monotonic() < deadline, 'Project title missing from the rendered report')
        time.sleep(.04)
    vm.key('f', 'ctrl')
    vm.key('w', 'ctrl')
    key('ret', 'BROWSER HTTP status=0x8')

    # Fill the tab bar and leave live edits in all three apps.
    vm.key('t', 'ctrl')
    vm.key('t', 'ctrl')
    vm.type('luma://help')
    key('f2', 'WM OPEN id=0x1')
    vm.type('Unpublished\n')
    key('f4', 'WM OPEN id=0x4')
    vm.key('o')
    vm.type('Drafts')
    log = request('handoff', partial=True)
    for app in ('FILES', 'NOTES', 'WEB'):
        require('WM FLOW KEEP ' + app in log, f'Lost unfinished work in {app}')
    require('WM LOAD' not in log and 'WM OPEN id=0x5' in log, 'Missing partial receipt')
    key('f9', 'WM OPEN id=0x6')
    key('ret', 'BROWSER HTTP status=0x8')
    key('f2', 'WM OPEN id=0x1')
    key('s', 'WM SAVED bytes=', 'ctrl')
    key('f4', 'WM OPEN id=0x4')
    desktop.file_action(vm, 'ret', 7)
    require('WM FLOW WEB' not in request('review'), 'Unexpected browser action')

    def select(filename):
        vm.key('f')
        vm.type(filename)
        vm.key('ret')

    # LumaFS orders rows by node ID. Free a lower ID so publishing a
    # review shifts Keep.md one row while its confirmation is pending.
    key('f4', 'WM OPEN id=0x4')
    for filename in ('Hole.md', 'Keep.md'):
        vm.key('n')
        vm.type(filename)
        desktop.file_action(vm, 'ret', 6)
    for remove, hole in ((True, 'Hole.md'), (False, 'Fly-004.md')):
        select(hole)
        vm.key('delete')
        desktop.file_action(vm, 'ret', 12)
        select('Keep.md')
        vm.key('delete' if remove else 'r')
        if not remove:
            vm.type('Changed.md')
        require('WM FLOW KEEP FILES' in request('review', partial=True),
                'Project publication interrupted Files')
        key('f4', 'WM OPEN id=0x4')
        before = len(vm.log())
        desktop.file_action(vm, 'ret', 12 if remove else 8, 2)
        require('WM FS STALE' in vm.log()[before:], 'Retargeted file operation')
    select('Keep.md')
    vm.key('r')
    vm.type('Ready.md')
    desktop.file_action(vm, 'ret', 8)

    for private in ('Aurora', 'Unpublished', 'Drafts', 'APP STOP', 'WM DENIED'):
        require(private not in vm.log(), 'App failure or private content in the desktop log')


def run(tmp, disk, password):
    with launch.volume(disk, password) as (actual, key, _, publish):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp) + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none',
                'Unexpected network device')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            publish()
            exercise(vm)
    with guest(disk, password) as uart:
        files = ask(uart, 'list Aurora', 'Drafts/', 'Fly-001.html', 'Fly-002.html',
                    'Fly-003.md', 'Fly-004.md', 'Ready.md')
        require('Changed.md' not in files and 'Keep.md' not in files, 'Wrong file renamed')
        plan = ask(uart, 'read Aurora/Plan.md', '# Project Aurora', '## Next steps', '- [ ] Publish draft')
        require(plan.index('## Next steps') < plan.index('- [ ] Publish draft') < plan.index('## Open questions'),
                'The editor should place new tasks in the empty next steps section')
        review = ask(uart, 'read Fly-001/Fly-001.md', '- [ ] Publish draft  (Plan.md L10)')
        require('Example' not in review, 'Fenced source became a task')
        ask(uart, 'read Aurora/Fly-001.md', 'Unpublished')
        ask(uart, 'read Fly-001/Plan.md', '- [ ] Publish draft')
    print('FLOW DESKTOP PASS | Files, Notes, local Web, draft protection, full tabs, stale rows, restart')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumafly-flow-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        run(tmp, tmp / 'flow.img', lambda _: secret)
