"""Check computed layout and live class changes in an isolated ARM64 guest."""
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
from test_zunder_inline import OK, wait_boxes


BOARD = """<!doctype html>
<html lang="de"><head><title>Kontur · Projekte</title>
<style>
:root { --ink:#192f4b; --ocean:#185647 }
body { color:var(--ink) }
main { width:100%; max-inline-size:708px; margin-inline:auto }
nav a {color:#465977; text-decoration:none; margin-left:20px}
nav a.here {background:#e2f5ef; color:var(--ocean); padding:3px 12px;
            border-radius:12px; margin-left:32px}
h1 {color:var(--ink)}
button.filter {display:inline-block; padding:8px 18px; margin-right:12px;
               border-radius:18px; background:#edf1f8; color:#344963}
button.active {background:#244366; color:white}
section {display:grid; grid-template-columns:repeat(auto-fit,minmax(210px,1fr)); gap:15px}
article {padding:14px 18px; border-radius:14px}
article:first-child {background:#efebff; color:#44388b}
article:nth-child(even) {background:#fff1df; color:#864018}
article:nth-child(3n) {background:#daf3ec; color:#095445}
p.summary {color:#556781}
p.done {color:#136751}
</style></head>
<body><main><br>
<nav><strong>KONTUR</strong><a class="here" href="/board">Projekte</a>
<a href="/team">Team</a><a href="/archive">Archiv</a></nav>
<h1>Werkstatt am Hafen</h1>
<div><button class="filter active" id="open">In Arbeit</button><button class="filter" id="done">Erledigt</button></div><br>
<section>
<article><strong>01   Redaktion</strong><p class="task">Interview planen</p><p>Mira · 10:00</p></article>
<article><strong>02   Gestaltung</strong><p class="task">Plakat setzen</p><p>Levi · 12:30</p></article>
<article><strong>03   Produktion</strong><p class="task">Druck prüfen</p><p>Ella · 16:00</p></article>
</section>
<p class="summary">3 Aufgaben in Arbeit</p>
<script>
const tasks = document.querySelectorAll("p.task");
const summary = document.querySelector("p.summary");
const filters = document.querySelectorAll("button.filter");
const lists = [["Interview planen", "Plakat setzen", "Druck prüfen"],
               ["Fotos ausgewählt", "Farben festgelegt", "Papier bestellt"]];
function filter(event) {
  const active = event.currentTarget;
  const done = active.matches("#done");
  for (const item of filters) {
    item.classList.toggle("active", item === active);
  }
  summary.className = done ? "summary done" : "summary";
  summary.textContent = done ? "3 Aufgaben abgeschlossen" : "3 Aufgaben in Arbeit";
  const list = lists[done ? 1 : 0];
  tasks.forEach((task, i) => { task.textContent = list[i]; });
}
for (const item of filters) {
  item.addEventListener("click", filter);
}
</script></main></body></html>""".encode()


BOUNDS = b"""<style>
main { margin-inline:20px 30px }
p { background:#daf2ea }
section { display:grid; grid-template-columns:1fr; width:270px; min-inline-size:360px;
          margin-left:32px }
article { background:#ecdfef }
select { background:#dbe5ed; inline-size:100%; max-inline-size:60% }
footer { background:#fae3c9; width:280px; margin-inline:auto 14px }
</style><main><p>Inset block</p><section><article>Grid item</article></section>
<form><select name=team><option>Workspace</option></select></form></main>
<footer>Outside</footer>"""


SIZING = b"""<style>
:root { --column:clamp(280px, calc(100% - 3rem), 640px) }
main { width:var(--column); margin-inline:auto }
p { background:#e9e3fc }
section { display:grid; width:min(90%, 32em); margin-inline:auto; grid-template-columns:1fr }
article { background:#fae3c9 }
form { width:max(340px, 60%); margin-inline:auto }
select { background:#dbe5ed; width:calc(100% - 12px) }
footer { width:calc(260px + 40px); width:calc(100%-5px); width:clamp(1px, 3em);
         margin-left:auto; background:#daf2ea }
</style><main><p>Width bound</p><section><article>Grid</article></section>
<form><select name=team><option>Workspace</option></select></form></main>
<footer>Fallback</footer>"""


def sizing(vm, width):
    boxes = wait_boxes(vm, ['e9e3fc', 'fae3c9', 'dbe5ed', 'daf2ea'], width)
    column = min(640, width - 48)
    grid = min(column * 90 // 100, 512)
    form = max(340, column * 60 // 100)
    expected = []
    for span in (column, grid, form):
        x = 394 + (width - column) // 2 + (column - span) // 2
        expected.append((x, x + span - 1))
    start, end = expected[2]
    expected[2] = (start + 1, end - 13)
    expected.append((394 + width - 300, 394 + width - 1))
    require([(box[0], box[2]) for box in boxes] == expected, (boxes, expected))


def check(vm, server, screen):
    PAGES['/board'] = BOARD
    toggle(vm, 'ONLINE')
    load(vm, f'http://10.0.2.2:{server.server_port}/board', OK)
    colors = ['efebff', 'fff1df', 'daf3ec', '244366', 'edf1f8']
    a, b, c, current, other = wait_boxes(vm, colors)
    require(a[0] == 441 and c[2] == 1148 and a[1] == b[1] == c[1] and
            a[2] + 16 == b[0] and b[2] + 16 == c[0], f'Centered grid: {a}, {b}, {c}')
    require(current[0] == a[0] and current[2] < other[0], 'Filter hit boxes')

    def content():
        frame = desktop.capture(vm)
        return [desktop.crop(frame, x + 8, y + 6, end - x - 16, bottom - y - 12)
                for x, y, end, bottom in (a, b, c)]

    original = content()
    vm.key('f7')
    time.sleep(.25)
    _, _, _, active, inactive = wait_boxes(vm, colors)
    vm.click(inactive[0] + 10, inactive[1] + 15)
    changed = wait_boxes(vm, ['136751', '244366', 'edf1f8'])
    require(changed[1][0] > changed[2][2] and changed[2][0] <= active[0] + 1, 'Incorrect active filter')
    require(all(x != y for x, y in zip(original, content())), 'Missing task text')
    if screen:
        screen.write_bytes(vm.snap())
    vm.key('f7')
    wait_boxes(vm, ['556781'])
    require(content() == original and wait_boxes(vm, ['244366'])[0] == current,
            'Disabling scripts must restore text and classes')
    print('WORKSPACE PASS | centered column, dynamic style and text, reset')
    desktop.expect_event(vm, lambda: vm.drag(1214, 667, 962, 667), 'WM RESIZE w=')
    a, b, c = wait_boxes(vm, colors[:3], 550)
    require(a[0] == 394 and b[2] >= 942 and b[1] == a[1] and c[1] > b[3],
            f'Responsive columns: {a}, {b}, {c}')
    require(server.paths == ['/board'], server.paths)
    print('WORKSPACE PASS | narrower grid, no extra requests')
    PAGES['/bounds'] = BOUNDS
    load(vm, f'http://10.0.2.2:{server.server_port}/bounds', OK)
    boxes = wait_boxes(vm, ['daf2ea', 'ecdfef', 'dbe5ed', 'fae3c9'], 550)
    require([(box[0], box[2]) for box in boxes] ==
            [(414, 913), (446, 805), (415, 712), (650, 929)], boxes)
    print('WORKSPACE PASS | fixed margins, grid minimum, select cap, parent restoration')
    PAGES['/sizing'] = SIZING
    load(vm, f'http://10.0.2.2:{server.server_port}/sizing', OK)
    sizing(vm, 550)
    desktop.expect_event(vm, lambda: vm.drag(962, 667, 1214, 667), 'WM RESIZE w=')
    time.sleep(.25)
    sizing(vm, 802)
    require(server.paths == ['/board', '/bounds', '/sizing'], server.paths)
    print('WORKSPACE PASS | min, max, clamp, calc, invalid fallback, resize without reload')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screen', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name, guest(Path(name), accel='auto') as machine:
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as site:
            site.paths = []
            threading.Thread(target=site.serve_forever, daemon=True).start()
            try:
                check(machine, site, args.screen)
            finally:
                site.shutdown()
