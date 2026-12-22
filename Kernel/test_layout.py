"""Verify flex/grid geometry in the ARM64 guest with a loopback-only site."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import desktop
from test_system import require
from test_zunder import guest, load, toggle

BOARD = """<html><head><title>Nordlicht</title><style>
:root { --ink: #123952; --sea: #086c69; }
body { color:var(--ink); }
.top { display:flex; background:var(--ink); color:white; padding:12px 18px; gap:30px; }
.top b { flex:1; color:#88ead0; }
.top a { color:white; }
h1 {color: var(--ink); }
.grid { display:grid; grid-template-columns:repeat(auto-fit, minmax(195px, 1fr));
        gap:12px; padding:0 0; }
article { background:#e3f6f1; padding:12px 16px; }
article b { color:#006557; }
.sky { background:#e9f1fb; }
.sky b { color:#365b91; }
.sun { background:#fff1dc; }
.sun b { color:#91451d; }
.summary { display:grid; grid-template-columns:2fr 1fr; gap:12px; padding:12px 0; }
.summary article { background:var(--sea); color:white; }
.summary b { color:#acffe2; }
.summary .next { background:#eef3f6; color:var(--ink); }
.summary .next b { color:var(--ink); }
</style></head>
<body><div class="top"><b>NORDLICHT</b><a href="/news">Neuigkeiten</a><a href="/team">Team</a></div>
<h1>Diese Woche im Studio</h1>
<section class="grid">
<article><b>Montag</b><p>Skizzen für die Startseite</p><p>09:30 Uhr</p></article>
<article class="sky"><b>Mittwoch</b><p>Prototyp testen</p><p>11:00 Uhr</p></article>
<article class="sun"><b>Freitag</b><p>Neue Website vorstellen</p><p>15:00 Uhr</p></article>
</section>
<section class="summary">
<article><b>Im Fokus</b><p>Was brauchen unsere ersten Besucher?</p></article>
<article class="next"><b>Treffpunkt</b><p>Atelier am Hafen</p></article>
</section></body></html>""".encode()
MEASURE = b"""<style>
#f {display:flex;flex-wrap:wrap;gap:8px 12px}
#f p {flex:1 1 270px; padding:4px;}
.red {background:#d21a33;}
.blue {background:#154c84;}
.green {background:#2c975c;}
.sun {background:#ffc670;}
#g {display:grid;grid-template-columns:120px 1fr 2fr;gap:6px 10px;align-items:stretch}
#g p {min-height:32px}
#g .wide {grid-column:span 2}
#links {display:flex;justify-content:space-between}
#links a {background:#a7e8eb}
</style>
<div id=f><p class=red>First</p><p style="display:none">Hidden</p>
<p class=blue>Second</p><p class=green>Third</p></div>
<div id=g><p class=red>A</p><p class=blue>B</p><p class=sun>C</p>
<p class="green wide">Wide</p><p class=red>End</p></div>
<div id=links><a href="/news">First</a><a href="/team">Second</a></div>
<div style="display:flex;gap:16px;align-items:center">
<p class=blue style="flex:1;min-height:72px">Tall</p>
<p class=sun style="flex:2">Short</p>
</div>"""
# Same byte offsets and destinations as the link page, but no anchors.
PLAIN = MEASURE.replace(b'<a href=', b'<p data=').replace(b'</a>', b'</p>')
PAGES = {'/studio': BOARD, '/layout': MEASURE, '/plain': PLAIN, '/news': b'<p>News</p>', '/team': b'<p>Team</p>'}


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.paths.append(self.path)
        body = PAGES.get(self.path, b'Unexpected')
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def pixels(vm, *points):
    until = time.monotonic() + 4
    while time.monotonic() < until:
        frame = desktop.capture(vm)
        missing = []
        for x, y, color in points:
            actual = desktop.crop(frame, x, y, 1, 1).hex()
            if actual != color:
                missing.append((x, y, color, actual))
        if not missing:
            return frame
        time.sleep(.025)
    raise RuntimeError(f'Unexpected layout pixels {missing}\n{vm.log()[-650:]}')


def check(vm, server, screen):
    origin = f'http://10.0.2.2:{server.server_port}'
    ok = 'BROWSER HTTP status=0xc8 '
    toggle(vm, 'ONLINE')
    load(vm, origin + '/studio', ok)
    pixels(vm, (400, 250, '123952'), (400, 370, 'e3f6f1'), (659, 370, 'ffffff'),
           (667, 370, 'e9f1fb'), (940, 370, 'fff1dc'), (919, 480, '086c69'),
           (920, 480, 'ffffff'), (932, 480, 'eef3f6'))
    if screen:
        screen.write_bytes(vm.snap())

    load(vm, origin + '/layout', ok)
    red, blue, green, sun = 'd21a33', '154c84', '2c975c', 'ffc670'
    white = 'ffffff'
    pixels(vm, (788, 250, red), (789, 250, white), (800, 250, white), (801, 250, blue),
           (590, 279, red), (590, 280, white), (590, 287, white), (1180, 288, green),
           (513, 321, red), (514, 321, white), (524, 321, blue), (743, 321, blue),
           (744, 321, white), (754, 321, sun), (743, 359, green), (754, 359, red),
           (655, 418, blue), (656, 418, white), (672, 439, white), (672, 440, sun),
           (1100, 463, sun), (1100, 464, white))
    print('ZUNDER LAYOUT PASS | wrap, gap, flex-grow, alignment, px/fr tracks and spanning')

    # Enter reloads the document after a click in the gap. A link preview
    # instead resolves to its own destination only when explicitly committed.
    for x, expected in ((800, '/layout'), (411, '/news'), (1161, '/team')):
        vm.click(x, 405)
        desktop.expect_event(vm, lambda: vm.key('ret'), ok)
        require(server.paths[-1] == expected, f'Unexpected link at x={x}: {server.paths}')
        if expected == '/news':
            load(vm, origin + '/layout', ok)
        if expected != '/team':
            pixels(vm, (788, 250, red), (801, 250, blue))
    require(server.paths == ['/studio', '/layout', '/layout', '/news', '/layout', '/team'],
            f'Unexpected HTTP activity {server.paths}')

    load(vm, origin + '/layout', ok)
    pixels(vm, (398, 393, 'a7e8eb'))
    vm.key('t', 'ctrl')
    load(vm, origin + '/plain', ok)
    pixels(vm, (788, 250, red), (398, 393, white))
    vm.click(411, 405)
    desktop.expect_event(vm, lambda: vm.key('ret'), ok)
    require(server.paths[-1] == '/plain', 'Stale link after switching tabs')
    vm.key('w', 'ctrl')
    pixels(vm, (398, 393, 'a7e8eb'))
    load(vm, origin + '/plain', ok)
    pixels(vm, (788, 250, red), (398, 393, white))
    vm.click(411, 405)
    desktop.expect_event(vm, lambda: vm.key('ret'), ok)
    require(server.paths[-1] == '/plain', 'Stale link after navigating')
    print('ZUNDER LAYOUT PASS | identical URL offsets inert across tab and document changes')
    load(vm, origin + '/studio', ok)
    pixels(vm, (940, 370, 'fff1dc'))
    requests = len(server.paths)
    desktop.expect_event(vm, lambda: vm.drag(1214, 667, 962, 667), 'WM RESIZE w=')
    pixels(vm, (400, 370, 'e3f6f1'), (810, 370, 'e9f1fb'), (400, 480, 'fff1dc'))
    require(len(server.paths) == requests, 'Resize triggered a new request')
    print('ZUNDER LAYOUT PASS | independent links, inert gap, resize from three tracks to two')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screen', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
            server.paths = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server, args.screen)
            finally:
                server.shutdown()
