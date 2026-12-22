"""Exercise the bottom viewport rows in a private portrait guest over loopback."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import tempfile
import threading
import time
from unittest.mock import patch

import boot
import desktop
import launch
from test_aspect import HINT, raster, wait_mode
from test_system import require
from test_zunder import guest, load
from test_zunder_scroll import wheel

W, H = 1440, 2912
TOP, STEP, ROWS = 154, 24, 112
LAST = TOP + (ROWS - 1) * STEP
OK = 'BROWSER HTTP status=0xc8 '
# A full viewport followed by exactly one wheel detent. The end link must
# share its row with the marker, remain visible and be the only destination.
ARTICLE = (b'<p>Local article</p>' * (ROWS - 1)
           + b'<p style="background:#147def">Bottom of first viewport</p>'
           + b'<p>Next row</p><p>One more</p>'
           + b'<a href="/finish" style="background:#a5efd9">Last link</a>')


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        body = ARTICLE if self.path == '/article' else b'<p>Finished</p>'
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def marker(vm, color):
    until = time.monotonic() + 6
    # Inline backgrounds end with the actual link. Probe inside its
    # left edge and make sure it does not fill the rest of the pane.
    offset = (LAST * W + 30) * 3
    while time.monotonic() < until:
        pixels = raster(vm, W, H)
        area = b''.join(pixels[offset+dy*W*3:offset+(dy*W+48)*3] for dy in range(16))
        actual = area.count(bytes.fromhex(color))
        if actual >= 300:
            outside = ((LAST + 1) * W + 600) * 3
            expected = 'ffffff' if color == 'a5efd9' else color
            require(pixels[outside:outside+3].hex() == expected, 'Unexpected row background extent')
            return
        time.sleep(.04)
    raise RuntimeError(f'Last visible row {ROWS} contains {actual} pixels of #{color}\n{vm.log()[-500:]}')


def portrait(tmp, original=launch.graphics):
    return original(tmp) + boot.flag(HINT, (W << 32) | H)


def check(vm, server):
    vm.WIDTH, vm.HEIGHT = W, H
    def key():
        vm.key('f11')

    desktop.expect_event(vm, key, 'WM WEB FULL')
    wait_mode(vm, W, H, True)
    desktop.expect_event(vm, lambda: vm.click(W - 100, H - 32), 'ZUNDER ONLINE')
    load(vm, f'http://10.0.2.2:{server.server_port}/article', OK)
    marker(vm, '147def')
    vm._move(700, LAST + 4)
    wheel(vm, 'down')
    marker(vm, 'a5efd9')
    wheel(vm, 'up')
    marker(vm, '147def')
    wheel(vm, 'down')
    marker(vm, 'a5efd9')

    desktop.expect_event(vm, key, 'WM WEB WINDOW')
    wait_mode(vm, W, H, False)
    desktop.expect_event(vm, key, 'WM WEB FULL')
    marker(vm, 'a5efd9')
    desktop.expect_event(vm, lambda: vm.click(W - 252, 28), 'PASSKEY EMPTY')
    wait_mode(vm, W, H, False)
    desktop.expect_event(vm, lambda: vm.key('esc'), 'PASSKEY CLOSED')
    marker(vm, 'a5efd9')
    vm.click(42, LAST + 8)
    require(server.urls == ['/article'], 'Request before link confirmation')
    desktop.expect_event(vm, lambda: vm.key('ret'), OK)
    require(server.urls == ['/article', '/finish'], server.urls)
    print('ZUNDER PORTRAIT PASS | 112 rows, wheel, F11, dialog return and final link')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--kernel', type=Path, default=boot.KERNEL)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name, patch.object(launch, 'graphics', portrait):
        with guest(Path(name), accel=os.getenv('LUMA_TEST_ACCEL', 'auto'),
                   kernel=args.kernel.resolve()) as vm:
            with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
                server.urls = []
                threading.Thread(target=server.serve_forever, daemon=True).start()
                try:
                    check(vm, server)
                finally:
                    server.shutdown()
