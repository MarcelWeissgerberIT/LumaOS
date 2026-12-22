"""Real guest pixels, HTTP subresources and cancellation. Loopback only."""
import argparse
import gzip
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import math
from pathlib import Path
import struct
import tempfile
import threading
import time

import desktop
from test_image import png, jpeg, entropy
from test_system import require
from test_zunder import guest, load, toggle


def chart():
    # Deterministic RGB test chart. The chart spans many guest pages.
    data = bytearray()
    for y in range(120):
        data.append(0)
        for x in range(420):
            line = int(74 - 9*math.sin(x/17) + 10*math.sin(x/42) - x/12)
            if (x - 377)**2 + (y - 31)**2 < 21:
                c = (255, 202, 110)
            elif abs(y-line) <= 1:
                c = (113, 248, 216)
            elif y > line:
                c = (17, 81 + 120 - y, 92 + 120 - y)
            elif x % 60 == 30 or y % 30 == 15:
                c = (36, 76, 96)
            else:
                c = (15, 50, 70)
            data.extend(c)
    return png(420, 120, 2, data)


CHART = chart()
# A two-colour GIF and a bottom-up BMP exercise byte and row ordering.
PAIR = (b'GIF89a\x02\0\x01\0\x80\0\0\xff\0\0\0\xff\0'
        b',\0\0\0\0\x02\0\x01\0\0\x02\x02\x44\x0a\0;')
STRIPE = (struct.pack('<2sIII', b'BM', 62, 0, 54)
          + struct.pack('<IiiHHIIIIII', 40, 1, 2, 1, 24, 0, 8, 0, 0, 0, 0)
          + b'\x30\x20\x10\0\x60\x50\x40\0')
PHOTO = jpeg(12, 12, [34, 17, 17], entropy('0000' * 5 + '01100000000'))
HTML = b'text/html; charset=utf-8'
DOCUMENT = (b'<!--' + b'x'*131072 + b'--><title>Nordlicht</title>'
            b'<h1>Nordlicht</h1><p id="out">Hamburg</p>'
            b'<img src="../plot.png?unit=c&amp;day=1#time" alt="Temperaturverlauf">'
            b'<form action="./city" method="get">'
            b'<input type="search" placeholder="Stadt suchen" name="q" required>'
            b'<button type="submit">Wetter anzeigen</button></form>'
            b'<script src="./report.js" defer></script>')
SCRIPT = b'document.getElementById("out").textContent="Hamburg  /  18 Grad  /  Abendsonne";'
IMAGES = (b'<img src="/photo.jpg" width="48"><img src="/alpha.png">'
          b'<img src="//invalid.invalid/cross"><img src="http://10.0.2.2:1/cross">'
          b'<img src="/wrong"><img src="/broken"><img src="/fifth">')
LINK = (b'<!--' + b'p'*245000 + b'--><style>.last {background:#9cd5fa}</style>'
        b'<a class="last" href="/finish">Finish</a>')


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        code, content, data, encoding = 200, HTML, b'OK', None
        if self.path == '/today/index':
            data, encoding = DOCUMENT, 'gzip'
        elif self.path == '/plot.png?unit=c&day=1':
            content, data, encoding = b'image/png', CHART, 'gzip'
        elif self.path == '/today/report.js':
            content, data, encoding = b'text/javascript; charset=utf-8', SCRIPT, 'gzip'
        elif self.path == '/formats':
            data = b'<img src="/pair.gif" width="32"><img src="/stripe.bmp" width="12">'
        elif self.path == '/pair.gif':
            content, data = b'image/gif', PAIR
        elif self.path == '/stripe.bmp':
            content, data = b'image/bmp', STRIPE
        elif self.path == '/images':
            data = IMAGES
        elif self.path == '/photo.jpg':
            content, data = b'image/jpeg', PHOTO
        elif self.path == '/alpha.png':
            content, data = b'image/png', png(8, 8, 6, (b'\0' + b'\xff\x00\x00\x80'*8)*8)
        elif self.path == '/wrong':
            data = CHART
        elif self.path == '/broken':
            content, data = b'image/png', CHART[:-1]
        elif self.path == '/link':
            data = LINK
        elif self.path == '/last':
            # Exercise the high bits of the CSS and link source offsets.
            data = b'<!--' + b'z'*(1048576 - 7 - len(LINK)) + b'-->' + LINK
            encoding = 'gzip'
        elif self.path == '/slow':
            data = b'<img src="/wait"><img src="/cancelled">'
        elif self.path == '/wait':
            self.server.waiting.set()
            self.server.release.wait(10)
            content, data = b'image/png', CHART
        elif self.path in ('/crc', '/huge'):
            data, encoding = DOCUMENT + (b'x'*(1048577 - len(DOCUMENT)) if self.path == '/huge' else b''), 'gzip'
        self.send_response(code)
        self.send_header('Content-Type', content.decode())
        if encoding:
            require('gzip' in self.headers.get('Accept-Encoding', ''), 'No compression offer')
            self.send_header('Content-Encoding', encoding)
            data = gzip.compress(data, mtime=0)
            if self.path == '/crc':
                data = data[:-8] + bytes(4) + data[-4:]
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        try:
            self.wfile.write(data)
        except ConnectionError:
            pass


def pixels(vm, x, y, color):
    until = time.monotonic()+3
    while time.monotonic() < until:
        image = desktop.capture(vm)
        actual = desktop.crop(image, x, y, 1, 1).hex()
        if actual == color:
            return image
        time.sleep(.025)
    raise RuntimeError(f'Pixel {x},{y} = {actual}, expected {color}\n{vm.log()[-650:]}')


def check(vm, server, screens):
    origin = f'http://10.0.2.2:{server.server_port}'
    ok = 'BROWSER HTTP status=0xc8 '
    event = lambda fn, marker: desktop.expect_event(vm, fn, marker)
    toggle(vm, 'ONLINE')
    load(vm, origin + '/today/index', ok)
    time.sleep(.15)
    require(server.urls == ['/today/index'], 'Unrequested subresource')
    event(lambda: vm.key('f8'), 'ZUNDER IMAGE PASS')
    frame = pixels(vm, 394, 325, '0f3246')
    before = desktop.crop(frame, 394, 301, 320, 21)
    # Exercise compositing across many non-contiguous source frames.
    pixels(vm, 810, 443, '11535e')
    event(lambda: vm.key('f7'), 'ZUNDER SCRIPT PASS')
    time.sleep(.25)
    require(before != desktop.crop(desktop.capture(vm), 394, 301, 320, 21), 'Script had no effect')
    require(server.urls == ['/today/index', '/plot.png?unit=c&day=1', '/today/report.js'], server.urls)
    if screens:
        (screens / 'Zunder-weather.ppm').write_bytes(vm.snap())
    vm.key('t', 'ctrl')
    load(vm, origin + '/images', ok)
    event(lambda: vm.click(468, 262), 'ZUNDER IMAGE PASS')
    pixels(vm, 401, 260, '8b7a80')
    pixels(vm, 399, 304, 'ff7f7f')
    require(server.urls[3:] == ['/images', '/photo.jpg', '/alpha.png', '/wrong', '/broken'], server.urls)
    require('ZUNDER ASSET REFUSED' in vm.log(), 'Missing response type check')
    vm.key('w', 'ctrl')
    pixels(vm, 394, 325, '0f3246')
    vm.click(433, 462)
    vm.type('Bremen')
    vm.key('ret')
    time.sleep(.15)
    require(len(server.urls) == 8, 'Premature form submission')
    event(lambda: vm.key('ret'), ok)
    require(server.urls[-1] == '/today/city?q=Bremen', server.urls)
    print('ZUNDER PAGE PASS | gzip HTML, PNG, JS, JPEG, alpha, tab state, form confirmation')

    load(vm, origin + '/formats', ok)
    event(lambda: vm.key('f8'), 'ZUNDER IMAGE PASS')
    pixels(vm, 398, 260, 'ff0000')
    pixels(vm, 420, 260, '00ff00')
    pixels(vm, 398, 280, '405060')
    pixels(vm, 398, 296, '102030')
    print('ZUNDER FORMAT PASS | static GIF palette, bottom-up BMP, scaled pixels')

    for path in ('/link', '/last'):
        load(vm, origin + path, ok)
        # A link's own background stops at the end of the label.
        until = time.monotonic() + 4
        while time.monotonic() < until:
            frame = desktop.capture(vm)
            patch = desktop.crop(frame, 394, 253, 36, 16)
            if patch.count(bytes.fromhex('9cd5fa')) > 180:
                break
            time.sleep(.025)
        else:
            raise RuntimeError('Missing inline style at a late source offset')
        require(desktop.crop(frame, 700, 254, 1, 1).hex() == 'ffffff', 'Overwide link')
        vm.click(407, 260)
        event(lambda: vm.key('ret'), ok)
        require(server.urls[-1] == '/finish', 'Late link offset')
    for case in ('crc', 'huge'):
        load(vm, origin + '/' + case, ok)
        count = len(server.urls)
        vm.key('f8')
        vm.key('f7')
        time.sleep(.12)
        require(len(server.urls) == count, 'Rejected gzip published a resource')
    load(vm, origin + '/slow', ok)
    vm.key('f8')
    require(server.waiting.wait(3), 'Missing image request')
    event(lambda: vm.key('esc'), 'ZUNDER CANCEL')
    server.release.set()
    load(vm, origin + '/finish', ok)
    require(server.urls[-3:] == ['/slow', '/wait', '/finish'], 'Request after cancel')
    load(vm, origin + '/images', ok)
    toggle(vm, 'OFFLINE')
    event(lambda: vm.key('f8'), 'ZUNDER ASSET BLOCKED')
    toggle(vm, 'ONLINE')
    event(lambda: vm.key('f8'), 'ZUNDER IMAGE PASS')
    require(server.urls[-5:] == ['/images', '/photo.jpg', '/alpha.png', '/wrong', '/broken'], server.urls)
    print('ZUNDER ASSETS PASS | late CSS/links, origin, MIME, budget, cancellation, gzip checks')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screens', type=Path)
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
            server.urls = []
            server.release = threading.Event()
            server.waiting = threading.Event()
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server, options.screens)
            except Exception:
                if options.screens:
                    (options.screens / 'failure.ppm').write_bytes(vm.snap())
                raise
            finally:
                server.release.set()
                server.shutdown()
