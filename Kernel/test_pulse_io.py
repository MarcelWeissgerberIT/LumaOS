"""Compare Pulse with actual offline ARM64 device traffic, without test hooks."""
import re
import secrets
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path
from typing import NamedTuple

import boot
import test_network as net
import test_wlan as wlan
from llm.gguf_fixture import fixture
from test_db_growth import guest as expanded_guest, wait_swap
from test_fly import PROMPT, ask
from test_persistence import END, INDEX, SIZE
from test_system import require


class Counter(NamedTuple):
    total: int
    ops: int
    rate: int
    peak: int


def command(uart, cmd):
    # The ESP-AT simulator must continue servicing the other UART.
    until = uart.wait if isinstance(uart, wlan.Session) else uart.until
    uart.send(b'o' + cmd + b'\rexit\r')
    until(cmd + b'\r\n')
    lines = until(PROMPT).removesuffix(PROMPT).decode().splitlines()
    until(b'AGENT END\r\n')
    return lines


def report(uart, network, disks):
    return parse(command(uart, b'pulse io'), network, disks)


def parse(lines, network, disks):
    require(len(lines) == 5 and lines[0] == f'network={network} disks={disks}', lines)
    counters = {}
    for key, line in zip(('rx', 'tx', 'read', 'write'), lines[1:]):
        match = re.fullmatch(key + r' bytes=(\d+) ops=(\d+) B/s=(\d+) max=(\d+)', line)
        require(match, lines)
        item = Counter(*map(int, match.groups()))
        require(item.rate <= item.peak <= item.total, lines)
        counters[key] = item
    return counters


def idle(uart, network, disks, expected):
    # A transfer may span multiple intervals. Wait for recorded activity
    # followed by an idle sample, and require stable device totals throughout.
    deadline = time.monotonic() + 10
    while True:
        readings = report(uart, network, disks)
        for key, pair in expected.items():
            require(readings[key][:2] == pair, (key, readings, expected))
        if all(readings[k].peak > 0 and readings[k].rate == 0 for k in expected):
            break
        require(time.monotonic() < deadline, readings)
        time.sleep(.1)
    history = command(uart, b'pulse history')
    samples = int(re.match(r'samples=(\d+)', history[0])[1])
    require(2 <= samples <= 60, history)
    for key, tag in zip(('rx', 'tx', 'read', 'write'), ('RX', 'TX', 'RD', 'WR')):
        if key in expected:
            row = next(line for line in history if line.startswith(tag + ' '))
            match = re.fullmatch(tag + r' +\[([ .:\-=+*#%@]+)\] 0 B/s max=(\d+)', row)
            require(match and len(match[1]) == samples and '@' in match[1]
                    and match[1].endswith(' ') and int(match[2]) == readings[key].peak, history)
        else:
            require(not any(readings[key]) and tag + '  --' in history, history)


class Tap:
    """Count Ethernet frames independently of the guest and QEMU stream headers."""
    def __init__(self, sock):
        self.sock = sock
        self.rx = []
        self.tx = []

    def recv(self, n):
        # Peer.serve reads a four-byte network-order length, then a frame.
        data = net.read_exact(self.sock, n)
        if n != 4:
            self.tx.append(n)
        return data

    def sendall(self, packet):
        self.sock.sendall(packet)
        self.rx.append(len(packet) - 4)


def ethernet():
    server, nic = socket.socketpair()
    with server, nic:
        tap = Tap(server)
        peer = net.Peer(tap)
        thread = threading.Thread(target=peer.serve, daemon=True)
        thread.start()
        try:
            with net.guest(f'socket,id=web,fd={nic.fileno()}', nic) as uart:
                require(not any(map(any, report(uart, 1, 0).values())), 'Boot sent traffic')
                net.fetch(uart, 'http://test.invalid/page', 200, len(net.HTML))
                require(len(tap.rx) > 2 and len(tap.tx) > 2, 'No frame exchange')
                idle(uart, 1, 0, {'rx': (sum(tap.rx), len(tap.rx)), 'tx': (sum(tap.tx), len(tap.tx))})
        finally:
            nic.close()
            thread.join(timeout=3)
            if peer.error:
                raise peer.error
    print('PULSE NIC PASS | offline socket pair, exact RX/TX frame lengths, rates and idle decay')


def serial_wifi():
    with wlan.Session('cortex-a72') as uart:
        uart.login()
        require(not any(map(any, report(uart, 2, 0).values())), 'Association counted as data')
        url = b'http://board.invalid:8080/read?p=1'
        uart.get(url, 200, len(wlan.BODY))
        request = (b'GET /read?p=1 HTTP/1.0\r\nHost: board.invalid:8080\r\n'
                   b'Connection: close\r\nAccept-Encoding: identity\r\n\r\n')
        response = (b'HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: %d\r\n\r\n'
                    % len(wlan.BODY)) + wlan.BODY
        idle(uart, 2, 0, {'rx': (len(response), 5), 'tx': (len(request), 1)})
        # A truncated frame disconnects the module. Its incomplete payload
        # must not enter the counters or discard previous completions.
        uart.get(b'http://board.invalid/brokenframe', 6)
        offline = report(uart, 0, 0)
        require(offline['rx'][:2] == (len(response), 5) and offline['tx'].ops == 2, offline)
    print('PULSE WLAN PASS | no radio, ESP-AT payload records, acknowledged send, no UART overhead')


def drives(tmp):
    # Fresh classic LumaFS and synthetic GGUF. Only full sectors on the
    # model device count, even when the loader supplies a partial tail.
    image = tmp / 'data.raw'
    with image.open('xb') as disk:
        disk.truncate(SIZE)
    model = tmp / 'fixture.gguf'
    model.write_bytes(fixture()[0])
    aligned = model.stat().st_size & ~511
    args = boot.machine(model=model, tmp=tmp)
    require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
    args += ['-drive', 'if=none,file=data.raw,format=raw,id=disk', '-device',
             'virtio-blk-device,drive=disk', '-display', 'none', '-serial', 'stdio']
    vm = subprocess.Popen(args, cwd=tmp, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = boot.Uart(vm)
        uart.until(b'READY h help')
        before = report(uart, 0, 2)
        chunk = 128 << 10
        # Boot validates the full medium twice and initializes its prefix.
        reads = 1 + (END - INDEX + chunk - 1) // chunk + 2 * (SIZE // chunk)
        reads += (aligned + (1 << 20) - 1) >> 20
        writes = (END - 512 + chunk - 1) // chunk + 1
        require(before['read'] == Counter(8192 + END - INDEX + 2 * SIZE + aligned, reads, 0, 0), before)
        require(before['write'] == Counter(END, writes, 0, 0), before)
        # One save reads the whole disk before and after the operation.
        # Three flushes transfer no payload. A cached read adds no disk I/O.
        uart.send(b'pp')
        uart.until(b'STORAGE SAVED note bytes=0xb')
        uart.until(b'STORAGE READ PASS note bytes=0xb')
        idle(uart, 0, 2, {'read': (before['read'].total + 2 * SIZE, reads + 2 * SIZE // chunk),
                          'write': (END + 4096 + 4 * 512, writes + 4)})
        uart.send(b'q')
        uart.until(b'PARKED')
    finally:
        boot.stop(vm)
    print('PULSE DISK PASS | GGUF, LumaFS, boot totals, exact reads and writes, cache and flushes')


def background(tmp):
    secret = secrets.token_hex(18)
    with expanded_guest(tmp / 'private.img', lambda _: secret) as uart:
        def io():
            return parse(ask(uart, 'pulse io').removesuffix(PROMPT.decode()).splitlines(), 0, 1)

        ask(uart, 'db put key1 abc', 'Saved #1')
        ask(uart, 'db put key2 def', 'Saved #2')
        before = io()
        ask(uart, 'db compact async', 'Done.')
        wait_swap(uart, 1, timeout=15)
        after = io()
        # The background queue copies two sectors as one request and one
        # fence, then reads both back. The foreground verifies the source
        # twice, checks the last sector and publishes and verifies both heads.
        for key, sectors, ops in (('read', 14, 13), ('write', 5, 4)):
            require(after[key].total - before[key].total == sectors * 512
                    and after[key].ops - before[key].ops == ops, (before, after))
    print('PULSE BACKGROUND PASS | encrypted LumaDB, asynchronous and synchronous completions')


if __name__ == '__main__':
    with net.guest() as guest:
        require(not any(map(any, report(guest, 0, 0).values())), 'I/O without a device')
    with tempfile.TemporaryDirectory(prefix='luma-pulse-io-') as name:
        drives(Path(name))
        background(Path(name))
    ethernet()
    serial_wifi()
