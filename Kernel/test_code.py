"""Luma Code on a private ARM64 desktop. Host Git only reads the exported bundle."""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import tempfile
import time

import boot
import desktop
from guest import Guest
import launch
from test_fly import ask, guest
from test_fly_storage import check_disk
from test_lumascript import value
from test_system import require


X, Y, W, H = 628, 164, 644, 468
RUN, STATUS, COMMIT, LOG, DIFF, EXPORT, RESTORE = range(57, 64)
FIRST = '# Indigo\n'
SECOND = FIRST + '- One\n'
MESSAGES = ['Begin palette', 'Add one shade']


@contextmanager
def session(disk, password, note, *, language='en', accel='tcg'):
    with tempfile.TemporaryDirectory(dir=disk.parent) as name:
        tmp = Path(name)
        with launch.volume(disk, password) as (actual, key, _, publish):
            control = tmp / 'test.raw'
            control.write_bytes(key + secrets.token_bytes(16))
            args = (boot.machine(tmp=tmp, language=language, accel=accel) + launch.drive(actual)
                    + boot.blob(0xc300c008, control) + launch.graphics(tmp))
            require('-netdev' not in args and args[args.index('-nic') + 1] == 'none',
                    'Expected offline guest')
            with Guest(args, tmp) as vm:
                vm.wait('READY desktop')
                require(f'WM LOAD bytes={len(note):#x}' in vm.log().splitlines(),
                        'Unexpected built-in note length on boot')
                publish()
                yield vm
                for text in ['APP STOP', 'WM DENIED', 'BROWSER HTTP', 'Indigo', *MESSAGES]:
                    require(text not in vm.log(), 'Unexpected fault, network request or UART leak')


def click(vm, x, y):
    vm.click(X + x, Y + y)


def op(vm, code, action, status=1):
    desktop.expect_event(vm, action, f'WM CODE op={code:#x} status={status:#x}')


def git_view(vm):
    op(vm, STATUS, lambda: click(vm, W - 170, 76))


def tab(vm, code):
    index = (STATUS, DIFF, LOG, EXPORT).index(code)
    op(vm, code, lambda: click(vm, 24 + (W - 48) * (2 * index + 1) // 8, 120))


def save(vm, text):
    desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), f'WM SAVED bytes={len(text):#x}')


def commit(vm, index):
    click(vm, 110, H - 44)
    vm.type(MESSAGES[index])
    submit = (lambda: vm.key('ret')) if index == 0 else (lambda: click(vm, W - 100, H - 44))
    op(vm, COMMIT, submit)


def source(vm, expected=None):
    # Compare only the first two source rows. Leave the gutter, status bar
    # and pointer out of the crop. UART events can precede the next frame.
    end = time.monotonic() + 5
    previous = None
    while time.monotonic() < end:
        area = desktop.crop(desktop.capture(vm), X + 90, Y + 140, 290, 46)
        if previous == area and (expected is None or area == expected):
            return area
        previous = area
        time.sleep(.06)
    raise RuntimeError('Source did not match the saved revision')


def addition(vm):
    # Check that Diff actually renders an insertion in the first result row.
    tab(vm, DIFF)
    end = time.monotonic() + 5
    while time.monotonic() < end:
        row = desktop.crop(desktop.capture(vm), X + 40, Y + 174, 280, 20)
        if row.count(bytes.fromhex('e2f5ee')) > 4000 and row.count(bytes.fromhex('00776d')) > 10:
            return
        time.sleep(.04)
    raise RuntimeError('No visible insertion in Diff')


def history(vm):
    desktop.expect_event(vm, lambda: vm.key('f2'), 'WM OPEN id=0x1')
    click(vm, W - 210, 76)
    vm.type(FIRST)
    save(vm, FIRST)
    original = source(vm)
    git_view(vm)
    commit(vm, 0)
    click(vm, W - 280, 76)
    vm.type(SECOND[len(FIRST):])
    save(vm, SECOND)
    changed = source(vm)
    require(original != changed, 'The edit was invisible in Code')
    git_view(vm)
    addition(vm)
    commit(vm, 1)
    # A new subject alone must not append a third revision.
    vm.type('No changes')
    op(vm, COMMIT, lambda: vm.key('ret'), status=0)
    tab(vm, LOG)
    return original, changed


def recover(vm, original, changed):
    # Reopen through the global Code shortcut after a full VM restart.
    desktop.expect_event(vm, lambda: vm.key('e', 'ctrl'), 'WM OPEN id=0x1')
    source(vm, changed)
    git_view(vm)
    tab(vm, LOG)
    tab(vm, EXPORT)
    tab(vm, LOG)
    click(vm, 120, 184 + 20)  # previous revision, newest first
    op(vm, RESTORE, lambda: click(vm, W - 100, H - 44))
    source(vm, original)
    # A restore is only a draft. Files must refuse to overwrite it, and
    # exiting here without saving must keep the second revision on disk.
    open_script(vm, blocked=True)


def open_script(vm, blocked=False):
    desktop.expect_event(vm, lambda: vm.key('f4'), 'WM OPEN id=0x4')
    vm.key('f')
    vm.type('Ember.md')
    vm.key('ret')
    desktop.file_action(vm, 'ret', 5, 3 if blocked else 1)


def run_script(vm, before):
    open_script(vm)
    click(vm, W - 210, 76)
    vm.type('# Custom\n')
    start = len(vm.log())
    click(vm, W - 76, 76)
    save(vm, before + b'# Custom\n')
    require('WM CODE op=0x39' not in vm.log()[start:], 'Run dispatched an unsaved draft')
    op(vm, RUN, lambda: click(vm, W - 76, 76))
    vm.wait('WM OPEN id=0x7', 8)
    desktop.expect_event(vm, lambda: vm.key('1'), 'WM SCRIPT ACTION id=0x7 op=0x50 failed=0x0')


def verified_clone(bundle):
    tmp = bundle.parent
    binary = shutil.which('git')
    require(binary, 'Host Git required to test the exported bundle')
    empty = tmp / 'empty'
    empty.mkdir()
    repo = tmp / 'checkout'
    env = dict(PATH=os.defpath, HOME=str(tmp), XDG_CONFIG_HOME=str(tmp),
               GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_SYSTEM=os.devnull,
               GIT_CONFIG_NOSYSTEM='1', GIT_ATTR_NOSYSTEM='1', GIT_TEMPLATE_DIR=str(empty),
               GIT_TERMINAL_PROMPT='0', GIT_ALLOW_PROTOCOL='file', GIT_CEILING_DIRECTORIES=str(tmp),
               LC_ALL='C')

    def git(*args, cwd=repo):
        return subprocess.check_output(
            [binary, '-c', 'core.hooksPath=' + str(empty), '-c', 'core.fsmonitor=false',
             '-c', 'core.autocrlf=false', '-c', 'gc.auto=0', *args],
            cwd=cwd, env=env, stdin=subprocess.DEVNULL, timeout=20)

    git('clone', '--quiet', '--', str(bundle), str(repo), cwd=tmp)
    git('bundle', 'verify', str(bundle))
    git('fsck', '--strict', '--full')
    require(git('symbolic-ref', 'HEAD') == b'refs/heads/main\n', 'Expected main checkout')
    return repo, git


def clone(bundle):
    repo, git = verified_clone(bundle)
    require(git('log', '--reverse', '--format=%s').decode().splitlines() == MESSAGES,
            'Commit count, order or messages changed')
    for rev, content in [('HEAD^', FIRST), ('HEAD', SECOND)]:
        require(git('ls-tree', '-r', '--name-only', rev) == b'NOTE.MD\n',
                'Unexpected file in single-document repository')
        require(git('show', rev + ':NOTE.MD') == content.encode(), 'Wrong Git file version')
    require((repo / 'NOTE.MD').read_bytes() == SECOND.encode()
            and not git('status', '--porcelain'), 'Wrong or dirty checkout')


def run(tmp):
    disk = tmp / 'code.img'
    secret = secrets.token_hex(18)

    def password(new):
        return secret

    def export(name, output):
        destination = tmp / output
        opts = launch.options().parse_args(['--export-file', name, '--to', str(destination)])
        launch.start(opts, disk, password)
        return destination

    # An unrelated file is deliberately present before the first commit.
    with guest(disk, password) as uart:
        ask(uart, 'fly script new Ember counter 3', 'Ember.md')
        text = ask(uart, 'read Ember.md', 'state ', ': Int = 0')
        label = re.search(r'show "([^"]+)"', text)[1]

    with session(disk, password, '') as vm:
        original, changed = history(vm)
    with session(disk, password, SECOND) as vm:
        recover(vm, original, changed)
    print('CODE HISTORY PASS | editor, save, status, diff, two commits, log, reboot, restore draft')

    clone(export('Repo2.bundle', 'Repo2.bundle'))
    print('CODE BUNDLE PASS | offline clone, verify, fsck, log, both revisions and clean main')

    before = export('Ember.md', 'before.md').read_bytes()
    with session(disk, password, SECOND) as vm:
        run_script(vm, before)
    with guest(disk, password) as uart:
        value(uart, 'run Ember', label, 3)
    require(export('Ember.md', 'after.md').read_bytes() == before + b'# Custom\n',
            'Saving or running in Code changed unrelated script bytes')
    check_disk(disk, False, 'Indigo', 'Ember.md', 'Repo2.bundle', *MESSAGES)
    print('CODE RUN PASS | named Markdown source, save, app window, persistent counter')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-code-') as name:
        run(Path(name).resolve())
