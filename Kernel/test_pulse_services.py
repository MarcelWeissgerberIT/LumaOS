"""Verify attribution across actual desktop services in an offline ARM64 guest."""
from pathlib import Path
import secrets
import subprocess
import tempfile

import desktop
from test_fly import ask, guest
from test_pulse import wait_frame
from test_pulse_restart import copy_inputs, graphical
from test_scheduler import replace_once
from test_system import require


def build(tree):
    copy_inputs(tree)
    # No instrumentation in the shipped kernel. Inspect the same counters
    # as the dashboard, only after all four foreground actions have finished.
    marker = '    set(d + PULSE_COUNT, n);'
    replace_once(tree / 'pulse.rs', marker, marker + r'''
    use crate::{pulse_resources as res, pulse_io as io};
    let mut k = 0u64;
    while k < 4 {
        let mut sum = res::bytes(0, k, true);
        let mut j = 0u64;
        while j < n {
            let id = get(d + PULSE_ROWS + j * PULSE_STRIDE);
            let dst = d + PULSE_RESOURCES + j * PULSE_RESOURCE_STRIDE;
            crate::ensure(get(dst) == res::current(id) && get(dst + 8) == res::peak(id), 0xde0);
            crate::ensure(get(dst + 48 + k * 8) == res::bytes(id, k, false), 0xde1);
            sum = sum + res::bytes(id, k, true);
            j = j + 1;
        }
        crate::ensure(sum == io::bytes(k), 0xde2);
        k = k + 1;
    }
    crate::ensure(res::bytes(NOTES, io::WRITE, true) > 0, 0xde3);
    crate::ensure(res::bytes(FILES, io::WRITE, false) > 0, 0xde4);
    crate::ensure(res::bytes(LUMA, io::WRITE, false) > 0, 0xde5);
    crate::ensure(res::bytes(SCRIPT_A_PROCESS, io::WRITE, false) > 0, 0xde6);
    crate::ensure(res::bytes(SYSTEM_APP, io::WRITE, true) == 0, 0xde7);
    if sample(NOTES, 0).starts == 1 {
        crate::ensure(res::bytes(NOTES, io::WRITE, false) > 0, 0xde8);
        say!(b"PROBE owned\r\n\0");
    } else {
        crate::ensure(res::bytes(NOTES, io::WRITE, false) == 0, 0xde9);
        say!(b"PROBE reset\r\n\0");
    }
''')
    subprocess.run(['sh', 'build.sh'], cwd=tree, check=True, stdout=subprocess.DEVNULL, timeout=180)
    return tree / 'build/kernel.elf'


def exercise(vm):
    def key(code, marker, mod=None):
        desktop.expect_event(vm, lambda: vm.key(code, mod), marker)

    vm.type('db put entry first')
    key('ret', 'WM AGENT op=0x1c')
    vm.click(210, 609)
    vm.type('fly script open Count')
    key('ret', 'WM OPEN id=0x7')
    key('1', 'WM SCRIPT ACTION id=0x7 op=0x50 failed=0x0')
    key('f4', 'WM OPEN id=0x4')
    vm.key('o')
    vm.type('Folder')
    key('ret', 'WM FS op=0x7 status=0x1')
    key('f2', 'WM OPEN id=0x1')
    vm.type('Note')
    key('s', 'WM SAVED bytes=0x4', 'ctrl')
    key('p', 'PROBE owned', 'ctrl')
    vm.key('1')
    key('r', 'WM PULSE ARM RESTART id=0x1')
    wait_frame(vm, lambda f: desktop.crop(f, 472, 329, 38, 38).count(bytes.fromhex('d9f4ed')) > 160)
    key('ret', 'PROBE reset')
    require(vm.log().count('WM SAVED') == 1 and 'WM DENIED' not in vm.log(), 'Unexpected replay')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-owners-') as name:
        tmp = Path(name)
        kernel = build(tmp / 'Kernel')
        secret = secrets.token_hex(18)
        disk = tmp / 'test.img'
        with guest(disk, lambda _: secret) as u:
            ask(u, 'fly script new Count counter 1', 'Count.md')
        with graphical(tmp, disk, lambda _: secret, kernel) as vm:
            exercise(vm)
    print('PULSE SERVICES PASS | Files, Notes, Luma, script, restart, kernel totals and projection')
