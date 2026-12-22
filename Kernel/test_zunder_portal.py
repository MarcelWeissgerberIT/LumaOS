"""Drive a responsive, scripted agenda in the ARM64 guest on a disposable disk."""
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


AGENDA = """<!doctype html>
<html lang="de"><head><title>Nordlicht · Wochenplan</title>
<style>
:root { --ink:#153348; --teal:#086756; --lavender:#eae7fc }
body { color:var(--ink) }
a:link { color:#326279; text-decoration:none; margin-right:20px }
nav :where(a,span) {color:#505e76}
a.plan { color:var(--teal); margin-left:26px; padding:2px 12px;
         border-radius:12px; background:#daf4e8 }
h1 {color:var(--ink)}
button:is(.period,.export) { display:inline-block; padding:8px 18px;
         border-radius:19px; margin-right:12px }
.period:enabled { color:white; background:#1b4f64 }
#next { background:#126f63 }
button:disabled {background:#e8ecf1; color:#556476}
.grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(218px,1fr)); gap:14px }
:is(article,aside) {background:#dcf4ed; padding:12px 18px;
         border-radius:14px; color:#10554c}
article.violet {background:var(--lavender);color:#403580}
article.sun {background:#ffefd6;color:#813d1c}
</style></head><body><br>
<nav><strong>NORDLICHT</strong> <a class="plan" href="/plan">Wochenplan</a>
<a href="/team">Team</a><a href="/news">Neuigkeiten</a></nav>
<h1 id="title">Diese Woche im Studio</h1>
<p>Unsere Termine im Atelier am Hafen</p><br>
<section class="grid">
<article><b>Montag</b><p class="slot">Material auswählen</p><p>09:30 Uhr</p></article>
<article class="violet"><b>Mittwoch</b><p class="slot">Fotos aufnehmen</p><p>11:00 Uhr</p></article>
<article class="sun"><b>Freitag</b><p class="slot">Motive besprechen</p><p>14:30 Uhr</p></article>
</section><br>
<div><button class="period">Diese Woche</button><button id="next" class="period">Nächste Woche</button><button class="export" disabled>Export</button></div>
<script>
const weeks = [
  ["Material auswählen","Fotos aufnehmen","Motive besprechen"],
  ["Entwürfe prüfen","Website testen","Ausstellung eröffnen"]
];
const heading = document.querySelector("h1#title");
const slots = document.querySelectorAll("p.slot");
function show(event) {
  const button = event.currentTarget;
  const next = button.matches("#next");
  heading.textContent = next ? "Nächste Woche im Studio" : "Diese Woche im Studio";
  const week = weeks[next ? 1 : 0];
  slots.forEach((slot, index) => { slot.textContent = week[index]; });
}
for (const button of document.querySelectorAll("button")) {
  button.addEventListener("click", show);
}
</script></body></html>""".encode()


def check(vm, server, screen):
    PAGES['/plan'] = AGENDA
    toggle(vm, 'ONLINE')
    load(vm, f'http://10.0.2.2:{server.server_port}/plan', OK)
    wait_boxes(vm, ['dcf4ed', 'eae7fc', 'ffefd6'])
    vm.key('f7')
    palette = ['dcf4ed', 'eae7fc', 'ffefd6', '1b4f64', '126f63', 'e8ecf1']
    time.sleep(.25)
    first, second, third, current, upcoming, export = wait_boxes(vm, palette)
    require(first[1] == second[1] == third[1] and first[2] < second[0] < third[0],
            'Expected three distinct columns')
    require(current[1] == upcoming[1] == export[1] and current[2] + 8 < upcoming[0]
            and upcoming[2] + 8 < export[0] and upcoming[3] - upcoming[1] == 33,
            f'Button layout, padding or gap incorrect: {current}, {upcoming}, {export}')

    def cards():
        frame = desktop.capture(vm)
        return [desktop.crop(frame, x + 10, y + 6, end - x - 20, bottom - y - 12)
                for x, y, end, bottom in (first, second, third)]

    def click(box):
        # The padding, outside the label, is part of the button.
        vm.click(box[0] + 6, box[1] + 17)
        time.sleep(.16)

    original = cards()
    click(upcoming)
    until = time.monotonic() + 4
    while True:
        updated = cards()
        if all(a != b for a, b in zip(original, updated)):
            break
        require(time.monotonic() < until, 'Every appointment should change')
        time.sleep(.04)
    if screen:
        screen.write_bytes(vm.snap())
    click(export)
    require(cards() == updated, 'A disabled button fired a handler')
    vm.click(current[2] + 5, current[1] + 16)
    time.sleep(.12)
    require(cards() == updated, 'A gap fired a handler')
    click(current)
    require(cards() == original, 'The first schedule was not restored')
    print('PORTAL PASS | three JS updates, disabled control, padding, gap and restore')
    desktop.expect_event(vm, lambda: vm.drag(1214, 667, 962, 667), 'WM RESIZE w=')
    a, b, c = wait_boxes(vm, palette[:3], 550)
    require(a[1] == b[1] and c[1] > b[3] and server.paths == ['/plan'],
            'Resize should wrap the last appointment with no network request')
    print('PORTAL PASS | responsive CSS grid, no extra requests')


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
