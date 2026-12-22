"""Headless guest test. External access only with --public or --provider-pages."""
import argparse
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import secrets
import struct
import tempfile
import threading
import time

import boot
import desktop
from guest import Guest, logged_console
import launch
from test_system import require


SMALL = b'<p style="background:#147def">Second tab</p>'
TAIL = b'<p style="background:#ab3456">End of 256 KiB</p>'
BIG = b'<!--' + b'x' * (262144 - 7 - len(TAIL)) + b'-->' + TAIL


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        state = self.server
        state.paths.append(self.path)
        if self.path.startswith('/wait'):
            state.started.set()
            state.release.wait(10)
        data = SMALL if self.path == '/next' else BIG
        status = 200
        if self.path.startswith('/status/'):
            status = int(self.path[8:])
            data = b'<head><title>Empty</title></head>' if status == 200 else b''
        self.send_response(status)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        try:
            self.wfile.write(data)
        except ConnectionError:
            pass  # The user stopped loading.


@contextmanager
def guest(tmp, pins=None, *, test_drive=None, isolated=False, kernel=boot.KERNEL, language='de',
          accel='tcg', viewport=None):
    # Same gate and roots as the Finder launcher. Use only a temporary disk.
    path, password = test_drive or (tmp / 'test.img', secrets.token_hex(16))
    with launch.volume(path, lambda _: password) as (disk, key, _, publish):
        (tmp / 'control').write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(network=True, language=language, kernel=kernel, accel=accel) + launch.drive(disk)
                + boot.blob(0xc300c008, tmp / 'control') + launch.graphics(tmp)
                + (launch.pinned_servers(tmp, pins) if pins else launch.public_roots(tmp))
                + boot.flag(0xc300d098, 1))
        if viewport:
            args += boot.flag(0xc300d088, (viewport[0] << 32) | viewport[1])
        if isolated:
            require(bool(pins), 'Private test network requires explicit leaf pins')
            # Replace QEMU user networking entirely. The fixture accepts
            # one connection in the private working directory of the VM.
            args[args.index('user,id=internet,ipv6=off')] = (
                'stream,id=internet,server=off,addr.type=unix,addr.path=network.sock')
        if test_drive:
            # DNS-only WebAuthn RP IDs, routed to the loopback fixture.
            # Only explicit .test pins support this optional record field.
            assert len(pins) >= 2
            with (tmp / 'tls-pins.bin').open('r+b') as f:
                for i, (host, _) in enumerate(pins):
                    assert host.partition(':')[0].endswith('.test')
                    f.seek(16 + i * 0x3000 + 48)
                    f.write(struct.pack('<Q', 0x0a000202))
            entropy = tmp / 'app.random'
            entropy.write_bytes(struct.pack('<Q', 65536) + secrets.token_bytes(65536))
            args += boot.blob(0xcf01fff8, entropy)
        vm = Guest(args, tmp)
        pos = vm.args.index('-serial')
        vm.args[pos:pos+2] = ['-chardev', 'socket,id=console,path=uart.sock,server=on,wait=off,logfile=uart.log',
                             '-serial', 'chardev:console']
        with vm, logged_console(tmp / 'uart.sock') as channel:
            vm.wait('TLS SEED', 15)
            channel.sendall(secrets.token_bytes(32))
            vm.wait('READY desktop')
            desktop.expect_event(vm, lambda: vm.key('f9'), 'WM OPEN id=0x6')
            yield vm
            require('APP STOP' not in vm.log() and 'FAIL ' not in vm.log(), 'Guest error')
        if test_drive:
            publish()


def load(vm, address, marker):
    vm.key('l', 'ctrl')
    vm.type(address)
    desktop.expect_event(vm, lambda: vm.key('ret'), marker)


def toggle(vm, state):
    desktop.expect_event(vm, lambda: vm.click(1122, 643), 'ZUNDER ' + state)


def pixel(vm, color):
    until = time.monotonic() + 3
    while time.monotonic() < until:
        if desktop.crop(desktop.capture(vm), 790, 254, 1, 1) == bytes.fromhex(color):
            return
        time.sleep(.025)
    raise RuntimeError(f'Missing guest page background #{color}\n{vm.log()[-650:]}')


def check(vm, server):
    origin = f'http://10.0.2.2:{server.server_port}'
    initial_successes = vm.log().count('BROWSER HTTP status=0xc8 ')
    def offline():
        previous = len(vm.log())
        vm.key('l', 'ctrl')
        vm.type(origin + '/offline')
        vm.key('ret')
        toggle(vm, 'ONLINE')
        time.sleep(.2)
        require('ZUNDER QUEUED' not in vm.log()[previous:] and '/offline' not in server.paths,
                'Request while disabled or automatic submission on enable')
    offline()
    load(vm, origin + '/wait', 'ZUNDER QUEUED')
    require(server.started.wait(3), 'Guest GET not received')
    start = time.monotonic()
    desktop.expect_event(vm, lambda: vm.key('f2'), 'WM OPEN id=0x1')
    elapsed = time.monotonic() - start
    require(elapsed < 2, 'Desktop blocked while waiting for HTTP')
    desktop.expect_event(vm, lambda: vm.key('f9'), 'WM OPEN id=0x6')
    vm.key('t', 'ctrl')
    load(vm, origin + '/next', 'ZUNDER QUEUED')
    require(server.paths == ['/wait'], 'Unexpected concurrent use of single transport')
    desktop.expect_event(vm, server.release.set, f'BROWSER HTTP status=0xc8 bytes={len(SMALL):#x}')
    pixel(vm, '147def')
    require(server.paths == ['/wait', '/next'], 'Lost queued request')
    desktop.expect_event(vm, lambda: vm.click(420, 230), 'BROWSER HTTP status=0xc8 bytes=0x40000')
    pixel(vm, 'ab3456')
    print(f'ZUNDER ASYNC PASS | Notes opened in {elapsed:.3f}s during a held HTTP reply, '
          'queued tab and 256 KiB tail rendered independently')

    for action, suffix in [(lambda: vm.key('esc'), 'esc'),
                           (lambda: vm.key('w', 'ctrl'), 'tab'),
                           (lambda: vm.click(1195, 125), 'window'),
                           (lambda: toggle(vm, 'OFFLINE'), 'gate')]:
        server.started.clear()
        server.release.clear()
        load(vm, origin + '/wait-' + suffix, 'ZUNDER QUEUED')
        require(server.started.wait(3), 'Missing request to cancel')
        desktop.expect_event(vm, action, 'ZUNDER CANCEL')
        server.release.set()
        if suffix == 'window':
            desktop.expect_event(vm, lambda: vm.key('f9'), 'WM OPEN id=0x6')
        if suffix == 'gate':
            offline()
        load(vm, origin + '/next', 'BROWSER HTTP status=0xc8 ')
        pixel(vm, '147def')
    require(vm.log().count('BROWSER HTTP status=0xc8 ') == initial_successes + 6, 'Late or lost response')
    print('ZUNDER CANCEL PASS | Escape, tab, window, disconnect and reconnect')


def errors(vm, server):
    origin = f'http://10.0.2.2:{server.server_port}'
    expected = []
    messages = set()
    offset = len(server.paths)
    for code in (200, 204, 301, 401, 403, 404, 429, 503):
        path = f'/status/{code}'
        expected.append(path)
        load(vm, origin + path, f'BROWSER HTTP status={code:#x} ')
        # Exclude the address, title, pointer, clock and HTTP status digits.
        # The explanation itself must change and must contain visible text.
        deadline = time.monotonic() + 4
        while time.monotonic() < deadline:
            msg = desktop.crop(desktop.capture(vm), 406, 333, 700, 24)
            if msg not in messages and msg.count(bytes.fromhex('506573')) > 6:
                messages.add(msg)
                break
            time.sleep(.04)
        else:
            raise RuntimeError(f'Missing distinct in-page explanation for {code}')
    require(server.paths[offset:] == expected, 'Unexpected automatic retry or redirect')
    print('ZUNDER STATUS PASS | unsupported layout, empty body, redirect, access and service errors')


def form_pixels(vm, area, previous, *, search=False, identifier=False):
    # The HTTP event precedes decoding and painting. A 200 response may
    # still turn into an empty or unsupported page. Sample the reading
    # pane only, excluding Zunder's own text field and navigation button.
    deadline = time.monotonic() + 10
    last = previous
    while time.monotonic() < deadline:
        pane = desktop.crop(desktop.capture(vm), *area)
        # Author-styled fields now have a white fill. Verify their outline
        # and both shaded buttons separately from the native fallback.
        native = pane.count(bytes.fromhex('f6f9fa')) > 1500 and pane.count(bytes.fromhex('006e65')) > 600
        styled = (pane.count(bytes.fromhex('d3e0e5')) > 740 and
                  pane.count(bytes.fromhex('f3f5f6')) > 6000)
        login = (pane.count(bytes.fromhex('d3e0e5')) > 900 and
                 pane.count(bytes.fromhex('1a73e8')) > 2000)
        expected = styled if search else login if identifier else native
        if pane != previous and pane == last and expected:
            return
        last = pane
        time.sleep(.1)
    raise RuntimeError('No visible field and submit control on the public page')


def public(vm, output):
    if output:
        time.sleep(.35)
        (output / 'Zunder-start.ppm').write_bytes(vm.snap())
    toggle(vm, 'ONLINE')
    for address in ['example.org', 'https://www.rfc-editor.org/robots.txt', 'https://google.de']:
        pos = len(vm.log())
        area = (386, 252, 812, 348)
        previous = desktop.crop(desktop.capture(vm), *area)
        load(vm, address, 'BROWSER HTTP status=0xc8 ')
        report = vm.log()[pos:]
        redirects = report.count('ZUNDER HTTPS REDIRECT')
        require('BROWSER TLS1.3 CA PASS' in report, 'Missing CA validation')
        size = report.split('BROWSER HTTP status=0xc8 bytes=')[-1].split()[0]
        require(int(size, 16) > 0, 'Empty public page')
        print('ZUNDER PUBLIC PASS |', address, report.strip().splitlines()[-1])
        if address == 'https://google.de':
            form_pixels(vm, area, previous, search=True)
            print('ZUNDER NAVIGATION PASS |', redirects, 'HTTPS redirects, search controls painted')
        if output and address != 'https://www.rfc-editor.org/robots.txt':
            time.sleep(.75)
            name = 'Zunder-https.ppm' if address == 'example.org' else 'Zunder-google-de.ppm'
            (output / name).write_bytes(vm.snap())
    toggle(vm, 'OFFLINE')


def provider_form(vm, area, identifier):
    """Stop at a local review or required-field error. No typing or second click."""
    pane = desktop.crop(desktop.capture(vm), *area)
    color = bytes.fromhex('1a73e8' if identifier else '006e65')
    # Only the submit control has a solid run of this color in the document.
    pos = pane.find(color * 52)
    require(pos >= 0 and pos % 3 == 0, 'No submit control in the document')
    y, x = divmod(pos // 3, area[2])
    start = len(vm.log())
    vm.click(area[0] + x + 24, area[1] + y + 10)
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        frame = desktop.capture(vm)
        if identifier:
            # Browser-owned POST confirmation. Escape is handled locally.
            if desktop.crop(frame, 30, 86, 1, 1).hex() == 'e3f6f1':
                vm.key('esc')
                break
        else:
            # GitHub requires nonempty fields. Keep them empty.
            if desktop.crop(frame, *area).count(bytes.fromhex('ab442a')) > 600:
                break
        time.sleep(.04)
    else:
        raise RuntimeError('No local review or required-field indication for public form')
    time.sleep(.2)
    require('ZUNDER QUEUED' not in vm.log()[start:], 'Unexpected network request')
    print('ZUNDER PUBLIC FORM PASS |', 'POST preview cancelled' if identifier else 'required field highlighted',
          'without input or transmission')


def provider_pages(vm):
    """Public HTTPS pages only. Never authenticate, submit, or grant access."""
    toggle(vm, 'ONLINE')
    desktop.expect_event(vm, lambda: vm.key('f11'), 'WM WEB FULL')
    area = (22, 154, 1316, 540)
    for address in ('https://accounts.google.com/', 'https://github.com/login'):
        previous = desktop.crop(desktop.capture(vm), *area)
        pos = len(vm.log())
        load(vm, address, 'BROWSER HTTP status=')
        report = vm.log()[pos:]
        require('BROWSER TLS1.3 CA PASS' in report, 'Provider TLS validation failed')
        code = int(report.split('BROWSER HTTP status=')[1].split()[0], 16)
        require(code == 200, f'Unexpected HTTP status {code}')
        form_pixels(vm, area, previous, identifier=address == "https://accounts.google.com/")
        provider_form(vm, area, address == "https://accounts.google.com/")
        print(f'ZUNDER PROVIDER PAGE PASS | {address} HTTP {code}, TLS verified, form painted, no account')
        desktop.expect_event(vm, lambda: vm.key('k', 'ctrl'), 'ZUNDER COOKIES CLEARED')
    desktop.expect_event(vm, lambda: vm.key('f11'), 'WM WEB WINDOW')
    toggle(vm, 'OFFLINE')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--public', action='store_true', help='also open example.org, the RFC Editor and google.de over HTTPS')
    parser.add_argument('--provider-pages', action='store_true', help='open public Google and GitHub sign-in origins without credentials')
    parser.add_argument('--screens', type=Path, help='existing output folder for public guest frames')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        if args.provider_pages:
            provider_pages(vm)
        if args.public:
            public(vm, args.screens)
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
            server.paths = []
            server.started = threading.Event()
            server.release = threading.Event()
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server)
                errors(vm, server)
            finally:
                server.release.set()
                server.shutdown()
