"""Exercise real EL0 hangs in a disposable build. No hooks in production images."""

from contextlib import contextmanager
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import tempfile

import boot
import desktop
from guest import Guest
import launch
from test_fly import ask, guest
from test_lumascript import value
from test_scheduler import replace_once
from test_system import require

ROOT = Path(__file__).resolve().parent
RESTART = 'WM PULSE RESTART id='
STOP = 'APP STOP isolated'


def copy_inputs(tree):
    # Copy build inputs only. No user disk, app package or existing binary.
    for src in ROOT.rglob('*'):
        rel = src.relative_to(ROOT)
        if 'build' in rel.parts or src.is_symlink() or not src.is_file():
            continue
        if (src.suffix not in ('.rs', '.inc', '.S', '.ld', '.sh')
                and not (rel.parts[0] == 'locales' and src.suffix == '.json')
                and rel.as_posix() != 'locales/compile.py'
                and not (rel.parent == Path('llm') and src.suffix == '.bin')):
            continue
        dest = tree / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dest)


def build(tree):
    copy_inputs(tree)
    marker = '    match id {\n        WEB_PROCESS => browser::update(&ui),'
    replace_once(tree / 'apps/main.rs', marker, r'''
    // Help's first draw and replacement draw both stall. Files returns
    // normally with an error. Other windows stall on just one input.
    if id == HELP && ui.key(120) {
        set(ui.s + 256, 1);
    }
    if id == FILES && ui.key(120) {
        return 1;
    }
    // At the next explicit save verify both draft bytes, dirty state and
    // cursor. The stalled event altered private memory before hanging.
    if id == NOTES && ui.key(19) {
        if get(data + UNSAVED) != 1 || get(ui.s + 8) != 6
            || get(data + 8192) != get(b"Draft7\0\0" as *const _ as u64) {
            return 1;
        }
    }
    if (ui.key(120) && (id == NOTES || id == SCRIPT_A_PROCESS || id == WEB_PROCESS))
        || (id == HELP && ui.ev == DRAW && get(ui.s + 256) == 1) {
        // Simulate half-written private data and an unfinished request.
        put(data + 8192, 90);
        set(ui.s, 0);
        ui.request(SAVE, 0, 1);
        loop { unsafe { asm!("nop", options(nostack)); } }
    }
''' + marker)
    recovery = tree / 'desktop/recovery.rs'
    start = 'let attempt = self.proc.timed_out()'
    replace_once(recovery, start, '''
        let prev = crate::pulse::sample(id, 0);
        ''' + start)
    counted = 'watch::restarted(id);'
    replace_once(recovery, counted, counted + '''
            let current = crate::pulse::sample(id, 0);
            crate::ensure(current.serial != prev.serial && current.starts == prev.starts + 1
                && current.frames == prev.frames && current.frames != 0, 0xd80);
''')
    scrub = '''        clear_page(CHECKPOINT + i * PAGE);
        i = i + 1;
    }'''
    replace_once(recovery, scrub, scrub + '''
        let mut i = 0u64;
        while i < pages {
            crate::ensure(crate::memory::zero(CHECKPOINT + i * PAGE), 0xd81);
            i = i + 1;
        }
''')
    subprocess.run(['sh', 'build.sh'], cwd=tree, check=True, stdout=subprocess.DEVNULL, timeout=180)
    return tree / 'build/kernel.elf'


@contextmanager
def graphical(tmp, disk, password, kernel):
    with launch.volume(disk, password) as (actual, key, _, _):
        blob = tmp / 'control.raw'
        blob.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(kernel=kernel, tmp=tmp) + launch.graphics(tmp)
                + launch.drive(actual) + boot.blob(0xc300c008, blob))
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none',
                'Expected offline guest')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            yield vm


def exercise(vm):
    def key(code, marker, mod=None):
        desktop.expect_event(vm, lambda: vm.key(code, mod), marker)

    vm.type('fly script open Count')
    key('ret', 'WM OPEN id=0x7')
    key('x', RESTART + '0xc')
    key('1', 'WM SCRIPT ACTION id=0x7 op=0x50 failed=0x0')
    key('esc', 'WM CLOSE id=0x7')
    key('f9', 'WM OPEN id=0x6')
    key('x', RESTART + '0xa')
    key('f2', 'WM OPEN id=0x1')
    vm.type('Draft')
    key('x', RESTART + '0x1')
    vm.type('7')
    key('x', RESTART + '0x1')
    key('s', 'WM SAVED bytes=0x6', 'ctrl')
    require(vm.log().count('WM SAVED') == 1, 'A partial save escaped the timed-out invocation')
    # A third hang hits the per-role limit. Failed replacement draws and
    # ordinary errors also stop without preventing input to other windows.
    key('x', STOP)
    key('f1', 'WM OPEN id=0x3')
    key('x', STOP)
    key('f4', 'WM OPEN id=0x4')
    key('x', STOP)
    key('p', 'WM PULSE', 'ctrl')
    key('f5', 'WM OPEN id=0x5')
    log = vm.log()
    require(log.count(RESTART) == 4 and log.count(STOP) == 3, log[-640:])
    require('Draft' not in log and 'WM DENIED' not in log, log[-640:])


def run(tmp, disk, password):
    kernel = build(tmp / 'source')
    with guest(disk, password) as u:
        ask(u, 'fly script new Count counter 1', 'Count.md')
        label = re.search(r'show "([^"]+)"', ask(u, 'read Count.md', 'state '))[1]
    with graphical(tmp, disk, password, kernel) as vm:
        exercise(vm)
    with guest(disk, password) as u:
        value(u, 'run Count', label, 1)
    with graphical(tmp, disk, password, kernel) as vm:
        vm.type('pulse watch off')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'WM AGENT op=')
        desktop.expect_event(vm, lambda: vm.key('f2'), 'WM OPEN id=0x1')
        desktop.expect_event(vm, lambda: vm.key('x'), STOP)
        desktop.expect_event(vm, lambda: vm.key('p', 'ctrl'), 'WM PULSE')
        require(RESTART not in vm.log(), 'Disabled watcher restarted Notes')
    print('PULSE RESTART PASS | deadlines, fresh instances, draft, script, browser, limit, redraw, off')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-restart-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)
        run(tmp, tmp / 'test.img', lambda _: secret)
