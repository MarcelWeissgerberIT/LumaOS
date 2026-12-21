"""Verify both Pulse clients with a disposable counter source, offline."""
from pathlib import Path
import secrets
import subprocess
import tempfile

import boot
import desktop
from test_fly import PROMPT
from test_pulse import wait_frame
from test_pulse_restart import copy_inputs, graphical
from test_scheduler import replace_once


def build(tree):
    copy_inputs(tree)
    # Only the temporary kernel receives driver input. Tick counts
    # advance by 1/4 and 3/4 in every completed sample after discovery.
    path = tree / 'pulse_accel.rs'
    marker = 'pub fn sample() {'
    replace_once(path, marker, marker + '''
    if get(BASE + 512) != 0 {
        let tick = get(BASE + 512);
        ensure(counters(GPU, 5, tick, 4 * tick), 0xdd0);
        ensure(counters(NPU, 6, 3 * tick, 4 * tick), 0xdd1);
        set(BASE + 512, tick + 1);
    }
''')
    marker = '    if virtio::find(16, 0) != 0 {'
    replace_once(path, marker, '''
    attach(GPU, 5);
    attach(NPU, 6);
    set(BASE + 512, 1);
''' + marker)
    subprocess.run(['sh', 'build.sh'], cwd=tree, check=True, stdout=subprocess.DEVNULL, timeout=180)
    return tree / 'build/kernel.elf'


def console(kernel):
    args = boot.machine(kernel=kernel) + ['-serial', 'stdio', '-display', 'none']
    vm = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = boot.Uart(vm)
        uart.until(b'READY h help')
        uart.send(b'o')
        uart.until(PROMPT)
        uart.send(b'pulse live\r')
        uart.until(b'GPU=25.0%  NPU=75.0%', 15)
        uart.send(b'q')
        uart.until(PROMPT)
    finally:
        boot.stop(vm)


def gauges(frame):
    # Interior pixels on the center lines of the 194-pixel meters.
    gpu = desktop.crop(frame, 694, 304, 194, 1)
    npu = desktop.crop(frame, 928, 304, 194, 1)
    return (47 <= gpu.count(bytes.fromhex('008778')) <= 49 and
            144 <= npu.count(bytes.fromhex('904bb8')) <= 146)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-accel-') as name:
        tmp = Path(name)
        kernel = build(tmp / 'Kernel')
        console(kernel)
        password = secrets.token_hex(18)
        with graphical(tmp, tmp / 'test.img', lambda _: password, kernel) as vm:
            desktop.expect_event(vm, lambda: vm.key('p', 'ctrl'), 'WM PULSE')
            vm.key('g')
            wait_frame(vm, gauges)
    print('PULSE ACCEL PASS | temporary driver counters, terminal and desktop gauges')
