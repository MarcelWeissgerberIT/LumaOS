"""Reset-to-session test for the independent Rust ROM on QEMU virt.

The only boot source is a ROM containing the actual release Mach-O.
The host can observe guest memory and request a reset. It does not preload
RAM, set a PC, supply a keyboard event, or start a guest operating system.
"""
from pathlib import Path
import os
import struct
import sys
import tempfile
import time

import test as board
from test import require
import test_system as system
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from guest import Guest

PAGE = 16384
ROM = system.IMAGE.with_name('reset.bin')
RECORD = 0x40100000
RAM = 16 << 30
IMAGE = board.HIGH + (40 << 20)
FB = board.HIGH + RAM - (28 << 20)
VIDEO = dict(width=2560, height=1664, pitch=10368, depth=30)


def rom(kernel):
    code = ROM.read_bytes()
    require(0 < len(code) <= PAGE and len(kernel) <= 33 << 20, 'ROM capacity')
    return code.ljust(PAGE, b'\0') + struct.pack('<Q', len(kernel)).ljust(PAGE, b'\0') + kernel


def machine(el):
    cmd = [os.environ.get('QEMU') or 'qemu-system-aarch64', '-machine',
           'virt,gic-version=3,virtualization='+('on' if el == 2 else 'off'),
           '-cpu', 'max', '-smp', '1', '-accel', 'tcg', '-nodefaults', '-monitor', 'none',
           '-nic', 'none', '-m', '128M,maxmem=1152G,slots=2', '-bios', 'fixture.fd']
    for slot, base in enumerate((board.HIGH, board.HIGH + RAM - (128 << 20))):
        cmd.extend(['-object', f'memory-backend-ram,id=mem{slot},size=128M',
                    '-device', f'pc-dimm,memdev=mem{slot},addr={base:#x}'])
    return cmd


def run(kernel, *, el=2, error=0, repeat=False, capture=False):
    with tempfile.TemporaryDirectory(prefix='luma-reset-') as name:
        work = Path(name)
        (work/'fixture.fd').write_bytes(rom(kernel))
        # No -S, -kernel, CPU loader or input devices. The first instruction
        # executes before the observer even negotiates QMP capabilities.
        with Guest(machine(el), work) as vm:
            def dump(addr, size):
                vm._qmp('pmemsave', val=addr, size=size, filename='snapshot')
                data = (work/'snapshot').read_bytes()
                require(len(data) == size, 'short QMP read')
                return data

            def words(addr, count):
                return struct.unpack('<'+str(count)+'Q', dump(addr, count*8))

            for power in range(1, 3 if repeat else 2):
                if power > 1:
                    vm._qmp('system_reset')
                    vm._qmp('cont')
                deadline = time.monotonic() + 40
                while True:
                    mark, pc, args, size, report, epoch = words(RECORD, 6)
                    if epoch == power and mark != 0:
                        break
                    require(time.monotonic() < deadline, f'No ROM handoff, status {mark:#x}, reset {epoch}')
                    time.sleep(.025)
                if error:
                    require(mark == error and not (pc or args or size or report), 'ROM rejection code')
                    require(not any(dump(IMAGE, PAGE)) and not any(dump(FB, PAGE)), 'published on error')
                    return
                require(mark == 1, f'ROM rejected the image ({mark:#x})')
                entry, offset = board.parse(kernel)
                require((pc, args, size, report) ==
                        (IMAGE+entry, IMAGE+(34 << 20), len(kernel), IMAGE+offset), 'handoff record')
                while True:
                    status = words(report, 3)
                    if status[0] == 0x414d554c:
                        require(status[1:] == (0, el), f'Kernel stopped {status!r}')
                        if words(report+648, 1)[0] >= 2:
                            break
                    require(time.monotonic() < deadline, f'No session {status!r}')
                    time.sleep(.025)
                vm._qmp('stop')
                require(dump(IMAGE, offset) == kernel[:offset], 'Mach-O changed after copy')
                require(words(report+248, 1)[0] == 0x01828384, 'startup sequence')
                require(words(report+48, 3) == (board.HIGH, RAM, 30), 'physical RAM and panel')
                require(words(report+448, 8) == (0,)*8, 'unexpected keyboard')
                disk, length, init, ilen, n, trace, home, hlen, sizes, frames = words(report+576, 10)
                require(disk == IMAGE+len(kernel)-system.DISK and length == system.DISK, 'disk bounds')
                require(trace == 0x08090a0b and sizes == (16 << 32) + 32, 'application launch')
                require(system.volume({'ram':RAM}, dump(disk, length), capture) == n, 'LumaFS contents')
                for address, extent, path in [(init, ilen, system.INIT), (home, hlen, system.HOME)]:
                    require(dump(address, extent) == path.read_bytes(), 'loaded code')
                ctx = words(report+5120, 38)
                count, elapsed, label = words(report+176, 3)
                require(ctx[0] == label and ctx[1] == count == frames and elapsed > 0
                        and ctx[35] >> 26 == 0x15 and ctx[35] & 65535 == 13, 'foreground EL0 frames')
                require(words(report+4096+280, 1)[0] & 65535 == 11, 'INIT did not start HOME')
                frame = dump(FB, VIDEO['pitch']*VIDEO['height'])
                require(len(set(frame)) > 80, 'missing display')
                if capture:
                    board.capture_air(system.IMAGE.with_name('PowerOn.png'), VIDEO, frame)
                print(f'RESET PASS | EL{el} | cycle {power} | ROM → Apple Mach-O → LumaFS → '
                      f'INIT.BIN → HOME.BIN | {frames} frames | no user input', flush=True)


def main():
    kernel = system.IMAGE.read_bytes()
    run(kernel, repeat=True, capture=True)
    run(kernel, el=1)
    for position, code in [(0, 0xe01), (304, 0xe02), (320+72+56, 0xe03), (320+216+48, 0xe03)]:
        invalid = bytearray(kernel)
        invalid[position] ^= 1
        run(invalid, error=code)
    run(kernel[:-PAGE], error=0xe03)
    print('RESET NEGATIVE PASS | header, entry, permissions, DATA size and truncation rejected')


if __name__ == '__main__':
    main()
