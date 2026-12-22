"""Headless ARM64 test for inline layout, search and real link targets."""
import argparse
from http.server import ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import desktop
from test_layout import PAGES, Site
from test_system import require
from test_zunder import guest, load, toggle


PAGE = """<html><head><title>Seewind</title><style>
:root { --tide:#136a71; --sky:#e5f4fa; --ink:#163851; }
body { color:var(--ink) }
a { text-decoration:none; margin-right:22px; color:var(--tide) }
.guides { margin-left:24px; padding:2px 12px; border-radius:11px; background:#e4f6ed; color:#146459 }
.routes { padding:2px 12px; border-radius:11px; background:var(--sky); color:#2f5584 }
.plan { background:var(--tide); color:white; padding:9px 18px; border-radius:24px }
h1 {color:#143651}
input[type=text] {width:356px; border-radius:18px; background:#f3f7fc; color:var(--ink)}
input[type=submit] {width:158px; border-radius:9px; background:#275790; color:white}
input[type=reset] {width:130px; border-radius:9px; background:#e6f4f3; color:var(--tide)}
td a { display:block; margin-left:12px; color:#294ea4; background:#f6f7ff }
.grid {display:grid; grid-template-columns:repeat(auto-fit,minmax(210px,1fr)); gap:14px}
article {background:#e5f5ee;padding:9px 18px;border-radius:12px;color:#0c5d53}
.bay {background:#e7f2fc;color:#254d79}
.lake {background:#fff1dc;color:#824022}
</style></head><body>
<nav><strong>SEEWIND</strong> <a class="guides" href="/guides">Reiseführer</a>
<a class="routes" href="/routes">Routen</a><a class="plan" href="/plan">Ausflug planen</a></nav>
<h1>Ein Tag am Wasser</h1>
<p>Finde einen <b>Ausflug</b> am Meer oder im Seenland.</p><br>
<form action="/search"><table><tr><td width="25%"></td><td align="center">
<input type="text" name="q" placeholder="Ort oder Region">
<input type="submit" value="Ziele suchen"><input type="reset" value="Zurücksetzen">
</td><td width="25%" align="left"><a href="/info">Alle Regionen</a></td></tr></table></form>
<br><div class="grid"><article><b>Fischland · 8 km</b><p>Weststrand und Dünen</p></article>
<article class="bay"><b>Rügen · 6 km</b><p>Hochuferweg am Kap</p></article>
<article class="lake"><b>Müritz · 12 km</b><p>Am Ufer entlang</p></article></div>
</body></html>""".encode()
# Deliberately omit the flex / grid model on the second document.
WRAP = (b'<style>a{color:white;padding:8px 18px;margin-right:20px;'
        b'text-decoration:none}</style><nav>'
        b'<a style="background:#263754" href="/guides">Discover the islands</a>'
        b'<a style="background:#0d6164" href="/routes">Suggested itineraries</a>'
        b'<a style="background:#a44c34" href="/plan">Organise a day trip</a></nav>')
CARDS = (b'<div style="display:flex;gap:24px">'
         b'<a href="/routes" style="background:#556eac;color:white;'
         b'padding:12px 20px;width:210px">Route overview</a></div>')
OK = 'BROWSER HTTP status=0xc8 '


def wait_boxes(vm, colors, width=802):
    """Measure exact-color bounds in the document only. Exclude all chrome."""
    until = time.monotonic() + 6
    while time.monotonic() < until:
        pane = desktop.crop(desktop.capture(vm), 394, 250, width, 344)
        boxes = []
        for color in colors:
            value = bytes.fromhex(color)
            pts = []
            offset = pane.find(value)
            while offset >= 0:
                if offset % 3 == 0:
                    y, x = divmod(offset // 3, width)
                    pts.append((394 + x, 250 + y))
                offset = pane.find(value, offset + 3)
            if len(pts) < 20:
                break
            xs, ys = zip(*pts)
            boxes.append((min(xs), min(ys), max(xs), max(ys)))
        if len(boxes) == len(colors):
            return boxes
        time.sleep(.04)
    raise RuntimeError(f'Missing {colors[len(boxes)]} after {boxes}\n{vm.log()[-350:]}')


def check(vm, server, screen):
    PAGES.update({'/coast': PAGE, '/wrap': WRAP, '/cards': CARDS})
    origin = f'http://10.0.2.2:{server.server_port}'
    toggle(vm, 'ONLINE')
    colors = ['e4f6ed', 'e5f4fa', '136a71', 'f3f7fc', '275790', 'e6f4f3', 'f6f7ff']
    load(vm, origin + '/coast', OK)
    if screen:
        time.sleep(.6)
        screen.write_bytes(vm.snap())
    guides, routes, plan, field, send, reset, info = wait_boxes(vm, colors)
    require(guides[1] == routes[1] and guides[2] + 20 <= routes[0] and routes[2] < plan[0],
            f'Inline positions: {guides}, {routes}, {plan}')
    require(plan[1] < guides[1] and plan[3] > guides[3], 'Missing vertical padding')
    require(field[2] - field[0] == 353 and send[2] - send[0] == 157 and reset[2] - reset[0] == 129,
            f'CSS widths: {field}, {send}, {reset}')
    require(send[1] == reset[1] and send[2] < reset[0], 'Overlapping controls')
    require(info[0] > field[2] and field[1] <= info[1] <= field[3], 'Trailing table cell')
    print('ZUNDER INLINE PASS | margins, padding, widths, independent buttons and side cell')

    vm.key('f', 'ctrl')
    vm.type('einen ausflug')
    match, = wait_boxes(vm, ['ffdf8d'])
    require(match[2] - match[0] > 80, 'Match clipped at inline formatting boundary')
    vm.key('f', 'ctrl')
    print('ZUNDER INLINE PASS | find across normal and bold fragments')

    def visit(x, y, expected):
        before = len(server.paths)
        vm.click(x, y)
        time.sleep(.12)
        require(len(server.paths) == before, 'Request before explicit confirmation')
        desktop.expect_event(vm, lambda: vm.key('ret'), OK)
        require(server.paths[before:] == [expected], f'Unexpected link at {(x,y)}: {server.paths}')
    for x, y, path in [(guides[2] + 9, guides[1] + 6, '/coast'),
                       (guides[0] + 16, guides[3] - 1, '/guides'),
                       (routes[0] + 6, routes[1] + 5, '/routes'),
                       (plan[0] + 4, plan[1] + 17, '/plan'),
                       (info[0] + 5, info[1] + 5, '/info')]:
        visit(x, y, path)
        if path != '/coast':
            load(vm, origin + '/coast', OK)
        wait_boxes(vm, colors)
    print('ZUNDER INLINE PASS | inert gap, lower text edge, padded button and help targets')

    load(vm, origin + '/cards', OK)
    card, = wait_boxes(vm, ['556eac'])
    require(card[2] - card[0] == 209 and card[3] - card[1] <= 47,
            f'Double padding on link in flex container: {card}')
    visit(card[2] - 4, card[1] + 8, '/routes')
    print('ZUNDER INLINE PASS | complete clickable flex card, padding counted once')

    load(vm, origin + '/wrap', OK)
    palette = ['263754', '0d6164', 'a44c34']
    a, b, c = wait_boxes(vm, palette)
    require(a[1] == b[1] == c[1], 'Unexpected wrap on wide window')
    count = len(server.paths)
    desktop.expect_event(vm, lambda: vm.drag(1214, 667, 962, 667), 'WM RESIZE w=')
    a, b, c = wait_boxes(vm, palette, 550)
    require(a[1] == b[1] and c[1] > b[3] and len(server.paths) == count,
            f'Reflow did not wrap correctly: {a}, {b}, {c}')
    visit(c[0] + 12, c[1] + 12, '/plan')
    print('ZUNDER INLINE PASS | reflow and link on wrapped line without a reload')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screen', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name, guest(Path(name), accel='auto') as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
            server.paths = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server, args.screen)
            finally:
                server.shutdown()
