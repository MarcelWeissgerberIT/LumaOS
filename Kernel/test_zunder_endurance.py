"""One local, disposable Zunder session. Optional timed soak, no public pages."""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import boot
import desktop
from test_system import require
from test_aspect import memory, pages, PULSE_GUI, raster
from test_zunder import BIG, SMALL, guest, load


def color(number):
    # Unique for each document, including the first tab restored after Ctrl+W.
    return f'{(0x8255a0 + 0x7d8943 * number) & 0xffffff:06x}'


class Pages(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        site = self.server
        site.paths.append(self.path)
        if self.path == '/wait':
            site.blocked.set()
            site.resume.wait(10)
            data = SMALL
        elif self.path.startswith('/b') and self.path[2:].isdigit():
            data = BIG.replace(b'ab3456', color(int(self.path[2:])).encode())
        elif self.path.startswith('/s') and self.path[2:].isdigit():
            data = SMALL.replace(b'147def', color(int(self.path[2:])).encode())
        else:
            self.send_error(404)
            return
        try:
            self.send_response(200)
            self.send_header('Content-Type', 'text/html')
            self.send_header('Content-Length', str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        except ConnectionError:
            pass  # An intentionally cancelled request.


def run(vm, site, seconds, cycles):
    origin = f'http://10.0.2.2:{site.server_port}'
    w, h = map(int, vm.snap().split(b'\n', 2)[1].split())
    vm.WIDTH, vm.HEIGHT = w, h
    left, top = (w-1360)//2, (h-768)//2
    baseline = memory(vm, PULSE_GUI)
    print(f'Guest {w}x{h}, graphics {baseline} bytes', flush=True)

    def toggle(state):
        desktop.expect_event(vm, lambda: vm.click(left+1122, top+643), 'ZUNDER ' + state)

    def pixel(value, full=False):
        x, y = (790, 155) if full else (left+790, top+254)
        index = 3*(y*w+x)
        end = time.monotonic() + 5
        while time.monotonic() < end:
            if raster(vm, w, h)[index:index+3] == bytes.fromhex(value):
                return
            time.sleep(.025)
        raise RuntimeError(f'Missing guest page background #{value}')

    toggle('ONLINE')
    started = time.monotonic()
    cycle = 0
    cancellations = 0
    expected = []
    while True:
        before = len(vm.log())
        number = cycle * 2
        expected.extend([f'/b{number}', f'/s{number + 1}'])
        load(vm, origin + expected[-2], f'BROWSER HTTP status=0xc8 bytes={len(BIG):#x}')
        pixel(color(number))
        vm.key('t', 'ctrl')
        load(vm, origin + expected[-1], f'BROWSER HTTP status=0xc8 bytes={len(SMALL):#x}')
        pixel(color(number + 1))
        if cycle % 4 == 0:
            expected.append('/wait')
            site.resume.clear()
            site.blocked.clear()
            load(vm, origin + '/wait', 'ZUNDER QUEUED')
            require(site.blocked.wait(3), 'No pending request')
            desktop.expect_event(vm, lambda: vm.key('esc'), 'ZUNDER CANCEL')
            site.resume.set()
            cancellations += 1
        vm.key('w', 'ctrl')
        pixel(color(number))
        if cycle % 3 == 0:
            desktop.expect_event(vm, lambda: vm.key('f11'), 'WM WEB FULL')
            pixel(color(number), full=True)
            require(memory(vm, PULSE_GUI) == baseline + pages(w*h*4), 'Missing full surface')
            desktop.expect_event(vm, lambda: vm.key('f11'), 'WM WEB WINDOW')
            pixel(color(number))
            require(memory(vm, PULSE_GUI) == baseline, 'Leaked full surface')
        if cycle % 5 == 0:
            toggle('OFFLINE')
            toggle('ONLINE')
        require(site.paths == expected, 'Unexpected HTTP request order')
        report = vm.log()[before:]
        require(report.count('BROWSER HTTP status=') == 2, 'Unexpected HTTP completion')
        require(not any(m in report for m in ['APP STOP', 'FAIL ', 'FATAL ']), 'Guest error')
        cycle += 1
        elapsed = time.monotonic() - started
        done = cycle >= cycles and elapsed >= seconds
        if cycle == 1 or cycle % 10 == 0 or done:
            print(f'{elapsed:.1f}s | {cycle} cycles, {cycle*2} documents, '
                  f'{cancellations} cancellations, {len(vm.log())} UART bytes', flush=True)
        if done:
            return
        # Simulate reading between navigations. Use the same guest throughout.
        if seconds:
            time.sleep(max(0, min(15 * cycle, seconds) - elapsed))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    duration = parser.add_mutually_exclusive_group()
    duration.add_argument('--seconds', default=0, type=int, help='Minimum duration, with reading pauses.')
    duration.add_argument('--cycles', default=2, type=int, help='Consecutive cycles without reading pauses.')
    parser.add_argument('--kernel', default=boot.KERNEL, type=Path)
    parser.add_argument('--accel', choices=['tcg', 'auto', 'hvf'], default='tcg')
    parser.add_argument('--viewport', type=int, nargs=2, metavar=('WIDTH', 'HEIGHT'))
    args = parser.parse_args()
    if args.viewport and not all(1 <= dim <= 65535 for dim in args.viewport):
        parser.error('Viewport dimensions must be in the range 1..65535')
    if not 2 <= args.cycles <= 1024:
        parser.error('Choose between 2 and 1024 cycles')
    if not 0 <= args.seconds <= 7200:
        parser.error('Choose a duration between 0 and 7200 seconds')
    with tempfile.TemporaryDirectory() as tmp, guest(
            Path(tmp), kernel=args.kernel.resolve(), accel=args.accel, viewport=args.viewport) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Pages) as server:
            server.paths = []
            server.blocked = threading.Event()
            server.resume = threading.Event()
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                run(vm, server, args.seconds, args.cycles)
            finally:
                server.resume.set()
                server.shutdown()
    print('ZUNDER ENDURANCE PASS')
