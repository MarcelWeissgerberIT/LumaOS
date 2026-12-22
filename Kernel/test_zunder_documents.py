"""Local-only Zunder regression for three independently stored gzip HTML tabs."""
import argparse
import gzip
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import boot
import desktop
from test_system import require
from test_zunder import guest, load, toggle


MIB = 1024 * 1024
TABS = [('/first', 850 * 1024, '145fb5'), ('/middle', 946 * 1024 + 3, '19865a'),
        ('/last', MIB, '8e3474')]
PARTIAL = b'<p style="background:#df2048">Partial</p><img src="/unexpected">'


def document(size, color, prefix=b''):
    tail = f'<p style="background:#{color}">End of {size}</p>'.encode()
    pad = size - len(prefix) - len(tail) - 7
    html = prefix + b'<!--' + b'x' * pad + b'-->' + tail
    wire = gzip.compress(html, mtime=0)
    require(len(html) == size and len(wire) <= 256 * 1024, 'Invalid document fixture')
    return wire


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        if self.path not in self.server.pages or 'gzip' not in self.headers.get('Accept-Encoding', ''):
            self.send_error(400)
            return
        wire = self.server.pages[self.path]
        self.send_response(200)
        self.send_header('Content-Type', 'text/html; charset=utf-8')
        self.send_header('Content-Encoding', 'gzip')
        self.send_header('Content-Length', str(len(wire)))
        self.end_headers()
        self.wfile.write(wire)


def visible(vm, path, color=None):
    # A QEMU screen dump can overlap presentation. Require two complete
    # matching views so an address never comes from the previous frame.
    until = time.monotonic() + 6
    previous = None
    while time.monotonic() < until:
        frame = desktop.capture(vm)
        actual = desktop.crop(frame, 790, 254, 1, 1).hex()
        if color:
            sample = desktop.crop(frame, 572, 178, 502, 22) if actual == color else None
        else:
            pane = desktop.crop(frame, 392, 250, 800, 200)
            require(bytes.fromhex('df2048') * 8 not in pane, f'{path} exposed partial HTML')
            # Require visible error text, not merely the absence of a success pixel.
            message = desktop.crop(frame, 406, 333, 700, 24)
            sample = message if actual == 'ffffff' and message.count(bytes.fromhex('506573')) > 6 else None
        if sample and sample == previous:
            return sample
        previous = sample
        time.sleep(.04)
    raise RuntimeError(f'{path}: expected {color or "a rejected page"}, got #{actual}\n{vm.log()[-420:]}')


def check(vm, server):
    origin = f'http://10.0.2.2:{server.server_port}'
    expected = []
    addresses = {}

    def visit(path):
        expected.append(path)
        load(vm, origin + path, f'BROWSER HTTP status=0xc8 bytes={len(server.pages[path]):#x}')
        require(server.urls == expected, f'Unexpected request order {server.urls}')

    def show(index):
        path, size, color = TABS[index]
        address = visible(vm, f'{path} ({size} bytes)', color)
        require(addresses.setdefault(path, address) == address, f'{path}: wrong address after switch')

    toggle(vm, 'ONLINE')
    for index, (path, size, _) in enumerate(TABS):
        if index:
            vm.key('t', 'ctrl')
        visit(path)
        show(index)
        print(f'ZUNDER DOCUMENT PASS | {path} wire={len(server.pages[path])} decoded={size}')

    require(len(set(addresses.values())) == 3, 'Indistinguishable address fields')
    for index in (0, 2, 1):
        vm.click(420 + 242 * index, 230)
        show(index)
    vm.key('w', 'ctrl')  # The last tab now occupies the middle slot.
    show(2)
    vm.click(420, 230)
    show(0)
    vm.click(662, 230)
    show(2)
    require(server.urls == expected, 'Tab restoration performed a new GET')
    print('ZUNDER DOCUMENT TABS PASS | three addresses and tails, close middle, both survivors intact')

    for path in ('/overflow', '/crc'):
        vm.key('t', 'ctrl')
        visit(path)
        visible(vm, path)
        vm.key('f8')  # No image from a rejected prefix may become available.
        time.sleep(.15)
        vm.key('w', 'ctrl')
        show(2)
        require(server.urls == expected, f'{path} published an image')
    require('WM PULSE RESTART' not in vm.log() and 'APP STOP' not in vm.log(), 'Browser interrupted')
    print('ZUNDER DOCUMENT LIMIT PASS | 1 MiB + 1 and bad CRC rejected without partial content')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--kernel', type=Path, default=boot.KERNEL)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name, guest(Path(name), kernel=args.kernel.resolve()) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
            server.urls = []
            server.pages = {p: document(n, color) for p, n, color in TABS}
            server.pages['/overflow'] = document(MIB + 1, 'df2048', PARTIAL)
            broken = bytearray(document(MIB, 'df2048', PARTIAL))
            broken[-8] ^= 1  # Change only the gzip CRC, not the declared size.
            server.pages['/crc'] = bytes(broken)
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server)
            finally:
                server.shutdown()
