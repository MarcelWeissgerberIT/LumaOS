"""Offline Luma Code project, ARM64 guest Rust execution, and Git export."""
import os
from pathlib import Path
import secrets
import tempfile
import time

import desktop
import launch
from test_code import (COMMIT, DIFF, EXPORT, H, LOG, RUN, W, X, Y, click, git_view,
                       op, save, session, tab, verified_clone)
from test_fly_storage import check_disk
from test_markdown_desktop import show
from test_system import require

LIST, NEW, ADD, OPEN = range(64, 68)
INITIAL = 'fn main() {\n    println!("Hello, LumaOS!");\n}\n'
MAIN = 'mod score;\n\nfn main() {\n    score::show();\n}\n'
MODULE = ('pub fn show() {\n'
          '    let days = 7;\n'
          '    let pages = days * 6;\n'
          '    println!("Reading goal");\n'
          '    println!("{} pages in {} days", pages, days);\n'
          '}\n')
MESSAGES = ['Create Rust project', 'Calculate weekly pages']
PRIVATE = ['Aurora', 'score.rs', 'Reading goal', *MESSAGES]


def type_rust(vm, text):
    # Physical QEMU keys on the guest's German keyboard.
    shift = {'(': '8', ')': '9', ';': 'comma', '"': '2', '*': 'bracket_right'}
    alt = {'{': '7', '}': '0'}
    for ch in text:
        if ch in shift:
            vm.key(shift[ch], 'shift')
        elif ch in alt:
            vm.key(alt[ch], 'alt_r')
        else:
            vm.type(ch)


def shot(vm, name):
    target = os.environ.get('LUMA_CODE_SCREENSHOTS')
    if target:
        vm._move(1303, 608)
        time.sleep(.25)
        (Path(target) / (name + '.ppm')).write_bytes(vm.snap())


def project(vm):
    op(vm, LIST, lambda: click(vm, 203, 76))


def source(vm):
    click(vm, W - 280, 76)


def commit(vm, index):
    vm.type(MESSAGES[index])
    op(vm, COMMIT, lambda: vm.key('ret'))


def run(vm, lines):
    op(vm, RUN, lambda: click(vm, W - 76, 76))
    end = time.monotonic() + 5
    while time.monotonic() < end:
        frame = desktop.capture(vm)
        rows = [desktop.crop(frame, X + 42, Y + 159 + i * 20, 350, 16) for i in range(lines)]
        if all(row.count(bytes.fromhex('d4faf0')) > 20 for row in rows):
            return
        time.sleep(.05)
    raise RuntimeError('Expected Rust output did not appear')


def edit(vm):
    desktop.expect_event(vm, lambda: vm.key('e', 'ctrl'), 'WM OPEN id=0x1')
    project(vm)
    vm.type('Aurora')
    shot(vm, 'Create')
    before = len(vm.log())
    op(vm, NEW, lambda: vm.key('ret'))
    require(f'WM LOAD bytes={len(INITIAL):#x}' in vm.log()[before:], 'Wrong starter file')
    run(vm, 1)
    git_view(vm)
    commit(vm, 0)
    project(vm)
    vm.type('main.rs')
    op(vm, ADD, lambda: vm.key('ret'), status=0)  # Existing file stays intact.
    project(vm)
    vm.type('score.rs')
    op(vm, ADD, lambda: click(vm, 445, H - 64))
    type_rust(vm, MODULE)
    project(vm)
    before = len(vm.log())
    click(vm, 130, 165)  # main.rs. A dirty module cannot be replaced.
    save(vm, MODULE)
    require('WM CODE op=0x43' not in vm.log()[before:], 'Unsaved source replaced')
    shot(vm, 'Project')
    op(vm, OPEN, lambda: click(vm, 130, 165))
    for _ in INITIAL:
        vm.key('backspace')
    type_rust(vm, MAIN)
    save(vm, MAIN)
    run(vm, 2)
    shot(vm, 'RustOutput')
    git_view(vm)
    tab(vm, DIFF)
    commit(vm, 1)
    tab(vm, LOG)
    shot(vm, 'History')
    tab(vm, EXPORT)
    project(vm)
    vm.key('up')  # Last entry, score.rs
    op(vm, OPEN, lambda: vm.key('ret'))
    shot(vm, 'RustSource')
    require(all(text not in vm.log() for text in PRIVATE), 'Source or metadata in UART log')


def test(tmp):
    disk = tmp / 'project.img'
    password = secrets.token_hex(18)
    options = dict(language=os.environ.get('LUMA_CODE_LANGUAGE', 'en'),
                   accel=os.environ.get('LUMA_TEST_ACCEL', 'auto'))

    def key(_):
        return password

    with session(disk, key, '', **options) as vm:
        edit(vm)
    with session(disk, key, '', **options) as vm:
        desktop.expect_event(vm, lambda: vm.key('e', 'ctrl'), 'WM OPEN id=0x1')
        project(vm)
        desktop.expect_event(vm, lambda: click(vm, 115, H - 64), 'WM OPEN id=0x4')
        show(vm, 'Aurora')
        show(vm, 'main.rs')
        run(vm, 2)
        require(all(text not in vm.log() for text in PRIVATE), 'Restart leaked source')
    print('PROJECT UI PASS | two Rust modules, dirty protection, run, history and restart')

    bundle = tmp / 'Repo2.bundle'
    opts = launch.options().parse_args(['--export-file', bundle.name, '--to', str(bundle)])
    launch.start(opts, disk, key)
    repo, git = verified_clone(bundle)
    require(git('log', '--reverse', '--format=%s').decode().splitlines() == MESSAGES, 'Wrong commits')
    require(git('ls-tree', '-r', '--name-only', 'HEAD^') == b'main.rs\n', 'Wrong first tree')
    require(git('show', 'HEAD^:main.rs') == INITIAL.encode(), 'Wrong initial source')
    require(git('ls-tree', '-r', '--name-only', 'HEAD') == b'main.rs\nscore.rs\n', 'Wrong second tree')
    for leaf, source_text in [('main.rs', MAIN), ('score.rs', MODULE)]:
        require((repo / leaf).read_bytes() == source_text.encode(), 'Changed project source')
    check_disk(disk, False, *PRIVATE)
    print('PROJECT GIT PASS | two commits, complete trees, exact sources, offline clone and fsck')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-project-') as name:
        test(Path(name))
