"""Exercise native wheel events on a private ARM64 guest and loopback HTTP."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time
from unittest.mock import patch

import desktop
import launch
from test_forms import wait_color
from test_system import require
from test_zunder import guest, load, pixel, toggle


ROWS = b'<p style="background:#147def">Wheel</p>' + b''.join(
    f'<p>Row {i:02} on the local page</p>'.encode() for i in range(1, 49))
FORM = b'<form action="/search"><input name=q></form>' + ROWS


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        body = FORM if self.path == '/form' else ROWS
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def wheel(vm, direction):
    vm._send(*({'type': 'btn', 'data': {'button': 'wheel-' + direction, 'down': down}}
               for down in (True, False)))


def page(vm, full=False):
    # Compare visible document pixels, excluding pointer and clock.
    return desktop.crop(desktop.capture(vm), 28 if full else 392, 156 if full else 255, 512, 255)


def wait_page(vm, expected, message, full=False):
    until = time.monotonic() + 3
    while page(vm, full) != expected:
        require(time.monotonic() < until, message)
        time.sleep(.025)


def steps(vm, full=False):
    # A detent must match exactly three rows in either direction.
    top = page(vm, full)
    for _ in range(3):
        vm.key('down')
    time.sleep(.2)
    moved = page(vm, full)
    require(moved != top, 'Keyboard reference did not scroll the page')
    wheel(vm, 'up')
    wait_page(vm, top, 'Wheel up failed', full)
    wheel(vm, 'down')
    wait_page(vm, moved, 'Wheel down failed', full)
    wheel(vm, 'up')
    wait_page(vm, top, 'Wheel did not return to top', full)
    wheel(vm, 'up')
    time.sleep(.15)
    require(page(vm, full) == top, 'Wheel moved above the first row')


def unchanged(vm, target):
    time.sleep(.2)
    before = page(vm)
    wheel(vm, 'down')
    time.sleep(.2)
    require(page(vm) == before, f'Wheel changed page with {target}')


def tablet(vm, origin):
    toggle(vm, 'ONLINE')
    load(vm, origin + '/rows', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '147def')
    vm._move(1040, 372)
    steps(vm)
    print('ZUNDER WHEEL PASS | absolute VirtIO tablet')
    desktop.expect_event(vm, lambda: vm.click(818, 125), 'WM WEB FULL')
    wait_color(vm, 790, 155, '147def')
    vm._move(1040, 372)
    steps(vm, full=True)
    desktop.expect_event(vm, lambda: vm.click(963, 25), 'WM WEB WINDOW')
    pixel(vm, '147def')
    print('ZUNDER WHEEL PASS | full screen, restored window')
    for x, y in ((974, 126), (1122, 643), (820, 190), (1260, 372)):
        vm._move(x, y)
        unchanged(vm, 'pointer outside the reading pane')
    vm._move(1040, 372)
    vm.key('l', 'ctrl')
    unchanged(vm, 'selected address')
    for shortcut in ('f', 'spc'):
        vm.key(shortcut, 'ctrl')
        unchanged(vm, 'Ctrl+' + shortcut)
        vm.key(shortcut, 'ctrl')
        pixel(vm, '147def')
    desktop.expect_event(vm, lambda: vm.key('f2'), 'WM OPEN id=0x1')
    wheel(vm, 'down')
    desktop.expect_event(vm, lambda: vm.key('f9'), 'WM OPEN id=0x6')
    pixel(vm, '147def')
    load(vm, origin + '/form', 'BROWSER HTTP status=0xc8 ')
    wait_color(vm, 755, 264, 'f6f9fa')
    vm.click(818, 270)
    vm.type('a')
    vm._move(1040, 372)
    unchanged(vm, 'focused form')
    vm.type('b')
    vm.key('ret')
    unchanged(vm, 'link review')
    desktop.expect_event(vm, lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '147def')
    print('ZUNDER WHEEL PASS | title, footer, address, search, Notes, form, preview')


def mouse_graphics(tmp, original=launch.graphics):
    return ['virtio-mouse-device' if a == 'virtio-tablet-device' else a for a in original(tmp)]


def mouse(vm, origin):
    # The relative device starts at the center. Click the network gate,
    # then move back inside the page without touching any content.
    desktop.expect_event(vm, lambda: vm.relative_click(532, 552), 'ZUNDER ONLINE')
    load(vm, origin + '/mouse', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '147def')
    vm._send({'type': 'rel', 'data': {'axis': 'y', 'value': -552}})
    steps(vm)
    print('ZUNDER WHEEL PASS | relative VirtIO mouse')


if __name__ == '__main__':
    with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
        server.urls = []
        origin = f'http://10.0.2.2:{server.server_port}'
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            with tempfile.TemporaryDirectory() as name, guest(Path(name)) as vm:
                tablet(vm, origin)
            require(server.urls == ['/rows', '/form', '/search?q=ab'], 'Unexpected form input or request')
            with patch.object(launch, 'graphics', mouse_graphics):
                with tempfile.TemporaryDirectory() as name, guest(Path(name)) as vm:
                    mouse(vm, origin)
            require(server.urls[3:] == ['/mouse'], 'Wheel triggered an extra request')
        finally:
            server.shutdown()
