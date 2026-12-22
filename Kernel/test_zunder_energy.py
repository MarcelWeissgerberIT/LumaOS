"""Render a responsive energy report and operate it through the guest desktop."""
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


REPORT = """<!doctype html><html lang="de"><head><title>Lichtwerk · Solar</title>
<style>
:root { --ink:#163049; --surface:#eff4f7 }
main {width:clamp(280px, calc(100% - 32px), 702px); margin-inline:auto; color:var(--ink)}
nav strong {color:hsl(165 72% 24%)}
button.range {display:inline-block; padding:7px 17px; margin-left:12px;
              background:#ecf1f6; color:#2e4961; border-radius:17px}
button.range.active {background:#194660; color:white}
h1 {color:var(--ink)}
section {display:flex; background:var(--surface); border-radius:10px}
p.meter {padding:8px 18px; border-radius:10px; font-weight:bold}
#house {background:#9ee5d0; width:68%; color:#09483e}
#store {background:#ffdf9a; width:43%; color:#754315}
#grid {background:#d3d9ff; width:37%; color:#343b74}
#house.period {width:49%}
#store.period {width:82%}
#grid.period {width:56%}
.note {color:rgb(23 61 84 / 80%)}
</style></head><body>
<main><br>
<nav><strong>LICHTWERK</strong> · Solaranlage   <button class="range active"
 data-span="day" data-total="14,8 kWh">Heute</button><button class="range"
 data-span="week" data-total="187 kWh">7 Tage</button></nav>
<h1 id="total">14,8 kWh erzeugt</h1>
<section><p id="house" class="meter" data-day="6,8" data-week="49">Haushalt · 6,8 kWh</p></section>
<section><p id="store" class="meter" data-day="4,3" data-week="82">Speicher · 4,3 kWh</p></section>
<section><p id="grid" class="meter" data-day="3,7" data-week="56">Stromnetz · 3,7 kWh</p></section>
<p class="note" id="summary">11,1 kWh selbst genutzt oder gespeichert · Skala bis 10 kWh</p>
</main>
<script>
const controls = document.querySelectorAll("button.range[data-span]");
const meters = document.querySelectorAll("p.meter[data-week]");
const names = ["Haushalt", "Speicher", "Stromnetz"];
function show(event) {
  const button = event.currentTarget;
  const span = button.dataset.span;
  const week = button.matches('button.range[data-span="week"]');
  for (const candidate of controls) {
    candidate.classList.toggle("active", candidate === button);
  }
  document.querySelector("#total").textContent = button.getAttribute("data-total") + " erzeugt";
  meters.forEach((meter, i) => {
    meter.classList.toggle("period", week);
    meter.textContent = names[i] + " · " + meter.dataset[span] + " kWh";
  });
  const used = week ? "131" : "11,1";
  const scale = week ? "100" : "10";
  document.querySelector("#summary").textContent = used + " kWh selbst genutzt oder gespeichert · Skala bis " + scale + " kWh";
}
for (const item of controls) {
  item.addEventListener("click", show);
}
</script></body></html>""".encode()


def check(vm, server, screen):
    PAGES['/solar'] = REPORT
    toggle(vm, 'ONLINE')
    load(vm, f'http://10.0.2.2:{server.server_port}/solar', OK)
    colors = ['9ee5d0', 'ffdf9a', 'd3d9ff', '194660', 'ecf1f6']
    wait_boxes(vm, colors)
    vm.key('f7')
    time.sleep(.4)

    def verify(expected, width=802):
        until = time.monotonic() + 6
        span = min(width - 32, 702)
        left = 394 + (width - span) // 2
        while True:
            boxes = wait_boxes(vm, colors, width)
            if all(x == left and end - x + 1 == span * percent // 100
                   for (x, _, end, _), percent in zip(boxes, expected)):
                return boxes
            require(time.monotonic() < until, f'Expected meter widths {expected}, got {boxes}')
            time.sleep(.06)

    def labels(boxes):
        frame = desktop.capture(vm)
        return [desktop.crop(frame, x + 12, y + 6, 170, 24) for x, y, _, _ in boxes[:3]]

    daily = [68, 43, 37]
    weekly = [49, 82, 56]
    today = verify(daily)
    initial = labels(today)
    vm.click(today[4][0] + 16, today[4][1] + 14)
    week = verify(weekly)
    require(week[3][0] > week[4][2], 'The second button should be active')
    require(all(a != b for a, b in zip(initial, labels(week))), 'Missing reading')
    vm._move(1150, 545)
    time.sleep(.18)
    if screen:
        screen.write_bytes(vm.snap())
    vm.click(week[4][0] + 16, week[4][1] + 14)
    require(labels(verify(daily)) == initial, 'Daily readings did not return')
    desktop.expect_event(vm, lambda: vm.drag(1214, 667, 962, 667), 'WM RESIZE w=')
    time.sleep(.3)
    verify(daily, 550)
    require(server.paths == ['/solar'], server.paths)
    print('ENERGY PASS | dataset, attribute matching, live chart, restore and resize on one GET')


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
