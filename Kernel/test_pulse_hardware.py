"""Check guest RAM sources and accelerator discovery on bare-metal ARM64."""
from pathlib import Path
import re
import struct
import subprocess
import tempfile

import boot
from llm.gguf_fixture import fixture
from test_fly import PROMPT, ask
from test_system import require


def board(mib):
    # Minimal DTB, two address cells and two size cells. The unused
    # padding is deliberately not copied over the kernel at +0x80000.
    root = struct.pack('>II', 1, 0)
    node = struct.pack('>I', 1) + b'memory@40000000\0'
    reg = struct.pack('>IIIQQ', 3, 16, 0, 0x40000000, mib << 20)
    body = root + node + reg + struct.pack('>III', 2, 2, 9)
    hdr = struct.pack('>10I', 0xd00dfeed, 1 << 20, 56, 56 + len(body),
                      40, 17, 16, 0, 4, len(body))
    return hdr + bytes(16) + body + b'reg\0'


def check(args, mib, gpu=False, source=None):
    require('-netdev' not in args, 'Unexpected network backend')
    vm = subprocess.Popen(args + ['-serial', 'stdio', '-display', 'none'],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = boot.Uart(vm)
        ready = uart.until(b'READY h help')
        if source:
            require(f'RAM {source} bytes={mib << 20:#x}'.encode() in ready, 'Wrong memory source')
        uart.send(b'o')
        uart.until(PROMPT)
        marker = 'GPU=Unavailable' + (' (No readings)' if gpu else '') + '  NPU=Unavailable'
        text = ask(uart, 'pulse hardware', 'RAM_KiB=', marker, 'network=0')
        if not mib:
            require('total_KiB=-- reserved_KiB=--' in text, text)
            ask(uart, 'pulse history', 'RAM --')
            return
        data = {k: int(v) for k, v in re.findall(r'(\w+)=(\d+)', text)}
        require(data['total_KiB'] == mib * 1024, text)
        owners = ('kernel', 'frames', 'graphics', 'models', 'files', 'db', 'drivers', 'external')
        require(sum(data[k] for k in owners) == data['RAM_KiB'], text)
        require(all(data[k] % 4 == 0 for k in owners), text)
        require(data['RAM_KiB'] + data['pool_free_KiB'] + data['reserved_KiB'] == data['total_KiB'], text)
        require(data['graphics'] == data['db'] == data['external'] == 0, text)
        require(data['files'] == 32768 and data['frames'] + data['pool_free_KiB'] == 129024, text)
        ask(uart, 'pulse gpu', marker)
        ask(uart, 'pulse npu', marker)
        ask(uart, 'lang de')
        ask(uart, 'pulse hardware', 'GPU=Nicht verfügbar', 'NPU=Nicht verfügbar')
        uart.send(b'exit\rq')
        uart.until(b'PARKED')
        return data
    finally:
        boot.stop(vm)


def run(tmp):
    normal = boot.machine()
    default = int(normal[normal.index('-m') + 1])
    baseline = check(normal, default)
    # Exercise an alternate real allocation and independent DTB path.
    memory = 10240
    custom = boot.machine()
    custom[custom.index('-m') + 1] = str(memory)
    dtb = tmp / 'test.dtb'
    dtb.write_bytes(board(memory))
    other = check(custom + boot.blob(0x40000000, dtb), memory, source='DTB')
    require(other['RAM_KiB'] == baseline['RAM_KiB'], 'Charged unused RAM')
    # A bad section offset must stay outside the parser and fall back.
    broken = bytearray(board(memory))
    struct.pack_into('>I', broken, 8, 0xfffffff0)
    dtb.write_bytes(broken)
    check(normal + boot.blob(0x40000000, dtb), default, source='boot')
    # No usable DTB and no launcher size. Never make up a percentage.
    capacity = boot.flag(0xc300d068, default << 20)
    require(normal[-2:] == capacity, 'Unexpected launcher RAM parameter')
    check(normal[:-2] + boot.blob(0x40000000, dtb), 0)
    dtb.write_bytes(board(1))
    check(normal + boot.blob(0x40000000, dtb), default, source='boot')
    model = tmp / 'model.gguf'
    blob, _ = fixture()
    model.write_bytes(blob)
    model_data = check(boot.machine(model, tmp=tmp), default)
    require(model_data['models'] == ((len(blob) + 4095) // 4096) * 4, model_data)
    # Presence alone must never create a utilization sample.
    available = subprocess.check_output([boot.emulator(), '-device', 'help'])
    if b'"virtio-gpu-device"' in available:
        check(normal + ['-global', 'virtio-mmio.force-legacy=false',
                        '-device', 'virtio-gpu-device'], default, gpu=True)
        print('PULSE GPU PASS | detected device with no utilization counter')
    else:
        print('PULSE GPU SKIP | no virtio-gpu-device in this QEMU build')
    print('PULSE RAM PASS | DTB bounds, boot capacity, 10 and 12 GiB, GGUF, component totals')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-ram-') as name:
        run(Path(name))
