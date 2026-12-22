"""Offline CPU, interrupt and desktop wakeup checks. No user disk or network."""
import argparse
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

import boot
import launch
from guest import Guest
from verify import verify_smp


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def selection():
    with patch.dict(launch.os.environ, {'LUMA_VIEWPORT': '3024x1890'}):
        require(launch.viewport_flags() == boot.flag(0xc300d088, 3024 << 32 | 1890), 'Viewport')
    with patch.dict(launch.os.environ, {'LUMA_VIEWPORT': 'wrong'}):
        require(not launch.viewport_flags(), 'Invalid viewport')
    with patch.object(launch.sys, 'platform', 'linux'), patch.dict(launch.os.environ, {}, clear=True), \
            patch.object(launch.os.path, 'isfile', return_value=True), \
            patch.object(launch.subprocess, 'check_output', return_value=
                         'Monitors: 2\n 0: +A 1920/500x1080/280+0+0 A\n 1: +*B 1080/280x1920/500-1080+0 B'):
        require(launch.viewport_flags() == boot.flag(0xc300d088, 1080 << 32 | 1920), 'Primary display')
    with patch.object(launch.sys, 'platform', 'darwin'):
        require(launch.display_options(False) == ['-name', 'LumaOS', '-display',
                'cocoa,full-screen=on,zoom-to-fit=on'], 'Unscaled Cocoa full screen')
        require(launch.display_options(True)[-1] == 'cocoa,full-screen=off,zoom-to-fit=on',
                'Windowed Cocoa resizing')
    with patch.object(launch.sys, 'platform', 'linux'):
        require(launch.display_options(False)[-1] == '-full-screen', 'Generic full screen')
        require(launch.display_options(True) == ['-name', 'LumaOS'], 'Unexpected window flags')
    with patch.object(boot.sys, 'platform', 'darwin'), \
            patch.object(boot.platform, 'machine', return_value='arm64'), \
            patch.object(boot.subprocess, 'run') as probe:
        base = boot.machine()
        probe.assert_not_called()
        require('tcg,thread=multi' in base and 'virt,gic-version=2' in base, 'Default changed')
        for error in (OSError(), subprocess.TimeoutExpired('qemu', 5), subprocess.CalledProcessError(1, 'qemu')):
            probe.side_effect = error
            require('tcg,thread=multi' in boot.machine(accel='auto'), 'Missing TCG fallback')
        probe.side_effect = None
        probe.return_value.stdout = b'{"id":1,"return":{}}\n'
        require('tcg,thread=multi' in boot.machine(accel='auto'), 'Incomplete QMP exchange accepted')
        for mode in ('hvf', 'invalid'):
            try:
                boot.machine(accel=mode)
            except ValueError:
                continue
            raise RuntimeError(f'Silent fallback for {mode}')
        probe.return_value.stdout += b'{"id":2,"return":{}}\n'
        auto = boot.machine(accel='auto')
        require(all(s in auto for s in ('hvf', 'host', 'virt,gic-version=3',
                                        boot.flag(0xc300d070, 3)[1])), 'Inconsistent HVF board')
        probe.reset_mock()
        with patch.object(boot.platform, 'machine', return_value='x86_64'):
            require('tcg,thread=multi' in boot.machine(accel='auto'), 'Wrong host CPU')
        with patch.object(boot.sys, 'platform', 'linux'):
            require('tcg,thread=multi' in boot.machine(accel='auto'), 'Wrong host OS')
        probe.assert_not_called()
    print('ACCEL SELECTION PASS | default TCG, auto probe, fallback, explicit errors')


def idle_load(vm, seconds):
    # The guest counts no work while waiting for a job. Detect host spin
    # independently by sampling only this headless child's CPU time on macOS.
    def sample():
        value = subprocess.check_output(
            ['/bin/ps', '-p', str(vm.proc.pid), '-o', 'time='], text=True).strip()
        minutes, elapsed = value.split(':')
        return time.monotonic(), int(minutes) * 60 + float(elapsed)

    start, before = sample()
    time.sleep(seconds)
    stop, after = sample()
    require(after >= before and vm.proc.poll() is None, 'Invalid QEMU CPU sample')
    return 100 * (after - before) / (stop - start)


def desktop(mode, tmp, idle_seconds=0):
    start = time.monotonic()
    cores = 4 if idle_seconds else 0
    if mode == 'tcg-gic3':
        # Exercise the same GICv3 kernel path even on machines without HVF.
        args = boot.machine(cores=cores) + boot.flag(0xc300d070, 3)
        args[args.index('-machine') + 1] = 'virt,gic-version=3'
    else:
        args = boot.machine(accel=mode, cores=cores)
    require(args[args.index('-accel') + 1].split(',')[0] == mode.split('-')[0], 'Wrong backend')
    args += ['-global', 'virtio-mmio.force-legacy=false', '-device', 'ramfb',
             '-device', 'virtio-keyboard-device', '-device', 'virtio-tablet-device']
    args += boot.flag(0xc2000010, 0x4c554d41)
    with Guest(args, tmp) as vm:
        vm.wait('READY desktop devices=0x2')
        elapsed = (time.monotonic() - start) * 1000
        log = vm.log()
        banner = 'virt GICv2' if mode == 'tcg' else 'virt GICv3'
        for marker in (banner, 'ONLINE cpus=4', 'BUDGET PASS infinite loop', 'BUDGET PASS syscall loop',
                       'EL0 PASS processes=13 faults=9', 'SMP PASS cores=4 queues=4 threads=64',
                       'IPC PASS messages=1024', 'LM SMP PASS cores=4 same=1'):
            require(marker in log, f'{mode} missing {marker}')
        verify_smp([line for line in log.splitlines() if line.startswith(('CORE id=', 'IPC PASS ', 'SMP PASS '))])
        # TCG and HVF expose different ARM counter frequencies.
        timing = re.search(r'^LM SMP PASS .* multi=(0x[\da-f]+) hz=(0x[\da-f]+) ', log, re.M)
        require(timing and int(timing[2], 16) > 0, 'Missing LumaLM clock')
        model_us = int(timing[1], 16) * 1_000_000 / int(timing[2], 16)
        # Two distinct interactions after the CPU has entered its idle loop.
        time.sleep(.1)
        load = idle_load(vm, idle_seconds) if idle_seconds else None
        if idle_seconds:
            vm.type('kernel')
            vm.key('ret')
            vm.wait('WM TEXT bytes=0x31', 5)
        vm.key('p', 'ctrl')
        vm.wait('WM PULSE')
        vm.key('f6')
        vm.wait('WM SPACE id=0x2')
    return elapsed, model_us, load


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--require-hvf', action='store_true')
    parser.add_argument('--runs', type=int, default=1)
    parser.add_argument('--idle-seconds', type=int, default=0,
                        help='on macOS, measure QEMU host CPU use during desktop idle before wakeup')
    opts = parser.parse_args()
    if opts.idle_seconds < 0 or (opts.idle_seconds and sys.platform != 'darwin'):
        parser.error('--idle-seconds needs a positive duration and macOS')
    if opts.runs < 1:
        parser.error('--runs requires a positive count')
    selection()
    modes = ['tcg', 'tcg-gic3']
    if boot.hvf_available(boot.emulator()):
        modes.append('hvf')
    elif opts.require_hvf:
        raise RuntimeError('QEMU HVF/GICv3 unavailable')
    else:
        print('SKIP HVF | unavailable on this host')
    timings = {mode: [] for mode in modes}
    with tempfile.TemporaryDirectory() as folder:
        for _ in range(opts.runs):
            for mode in modes:
                timings[mode].append(desktop(mode, Path(folder), opts.idle_seconds))
    for mode, results in timings.items():
        ms, us, loads = zip(*results)
        print(f'{mode} PASS | 4 cores, EL0 timer IRQs, IPC, LM, Pulse, workspace | '
              f'headless desktop, no assets or disk, readiness median {statistics.median(ms):.1f} ms '
              f'over {len(ms)} run(s), including backend selection | '
              f'4-core LumaLM self-test median {statistics.median(us):.1f} us')

        if opts.idle_seconds:
            load = statistics.median(loads)
            print(f'{mode} IDLE | median {load:.2f}% of one host core over '
                  f'{opts.runs} x {opts.idle_seconds}s, 4-core model response after wake')
            require(load < 100, f'{mode} guest occupies at least one host core during idle')


if __name__ == '__main__':
    main()
