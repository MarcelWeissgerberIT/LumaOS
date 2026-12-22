"""Headless form interaction in Zunder. Only loopback HTTP is used."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import desktop
from test_system import require
from test_zunder import guest, load, toggle

SEARCH = b'''<form method=get action="/results?stale=yes">
<label>Find an article</label><input name=q type=search placeholder="Search in Zunder" required>
<input name=skip value=unused disabled><input type=hidden name=internal value=omit>
<label><input type=checkbox name=scope value="All &amp; more"> Search everywhere</label>
<button type=submit name=send value=1>Search</button>
<input type=reset>
</form>'''
DEFAULTS = '''<form><input name=city value="Zürich">
<input type=checkbox name=save checked> Remember
<input type=reset><input type=submit></form>
<form action="/other"><input name=other value=omit></form>'''.encode()
CHOICES = b'''<form action="/pick">
<label><input name=size type=radio value=s checked required>Small</label>
<label><input name=size type=radio value=m>Medium</label>
<label><input name=Size type=radio value=x checked>Another key</label>
<button>Choose</button></form>'''
BLOCKED = b'''<form action=/post method=POST><input name=q value=x></form>
<form action=/login><input name=secret type=password></form>
<form action=//other.invalid><button>Other site</button></form>
<form action=/none><button formmethod=post>Override</button></form>'''
OVERFLOW = b'<form action=/large>' + (b'<input name=q value="' + b'+' * 150 + b'">') * 2 + b'<button>Too big</button></form>'
OK = 'BROWSER HTTP status=0xc8 '


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        body = {'/form': SEARCH, '/defaults?old': DEFAULTS, '/blocked': BLOCKED, '/choices': CHOICES,
                '/large': OVERFLOW}.get(self.path, b'<p>OK</p>')
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def wait_color(vm, x, y, color):
    until = time.monotonic() + 3
    while time.monotonic() < until:
        if desktop.crop(desktop.capture(vm), x, y, 1, 1) == bytes.fromhex(color):
            return
        time.sleep(.025)
    raise RuntimeError(f'Guest field at {x},{y} missing #{color}\n{vm.log()[-640:]}')


def check(vm, server):
    origin = f'http://10.0.2.2:{server.server_port}'
    toggle(vm, 'ONLINE')
    load(vm, origin + '/form', OK)
    wait_color(vm, 415, 281, 'f6f9fa')
    vm.click(428, 390)
    wait_color(vm, 394, 292, 'ab442a')  # Empty required field
    vm.click(426, 290)
    vm.type('Find+me?')
    vm.key('left')
    vm.key('delete')
    vm.type(' now')
    vm.click(475, 344)
    wait_color(vm, 405, 343, '00776d')
    vm.key('t', 'ctrl')
    load(vm, origin + '/form', OK)
    wait_color(vm, 415, 281, 'f6f9fa')
    wait_color(vm, 405, 343, 'ffffff')  # New tab is independent
    vm.key('w', 'ctrl')
    wait_color(vm, 405, 343, '00776d')
    vm.click(430, 390)
    time.sleep(.2)
    require(server.urls == ['/form', '/form'], 'Request before review')
    vm.key('backspace')
    wait_color(vm, 405, 343, '00776d')
    vm.click(430, 390)
    desktop.expect_event(vm, lambda: vm.key('ret'), OK)
    require(server.urls[-1] == '/results?q=Find%2Bme+now&scope=All+%26+more&send=1',
            f'Bad form encoding or fields {server.urls}')
    print('FORM GET PASS | required, cursor, checkbox, names, tab isolation, confirmation')

    load(vm, origin + '/defaults?old', OK)
    wait_color(vm, 405, 319, '00776d')
    vm.click(540, 270)
    wait_color(vm, 755, 264, 'ffffff')
    vm.type('abc')
    vm.click(445, 320)
    wait_color(vm, 405, 319, 'ffffff')
    vm.click(420, 364)  # Reset both controls
    wait_color(vm, 405, 319, '00776d')
    vm.click(560, 272)
    wait_color(vm, 755, 264, 'ffffff')
    vm.key('ret')
    time.sleep(.2)
    require(len(server.urls) == 4 and server.urls[-1] == '/defaults?old', 'Unexpected request from input')
    desktop.expect_event(vm, lambda: vm.click(1163, 191), OK)
    require(server.urls[-1] == '/defaults?city=Z%C3%BCrich&save=on', server.urls)
    print('FORM RESET PASS | UTF-8 defaults, group boundaries, old query replaced')

    load(vm, origin + '/choices', OK)
    wait_color(vm, 405, 271, '00776d')
    vm.click(445, 320)
    wait_color(vm, 405, 271, 'ffffff')
    wait_color(vm, 405, 319, '00776d')
    vm.click(415, 414)
    desktop.expect_event(vm, lambda: vm.key('ret'), OK)
    require(server.urls[-1] == '/pick?size=m&Size=x', server.urls)
    print('FORM RADIO PASS | exclusive choice, required group and case-sensitive names')

    load(vm, origin + '/blocked', OK)
    wait_color(vm, 410, 257, 'ffeee6')  # POST
    wait_color(vm, 410, 305, 'ffeee6')  # password
    wait_color(vm, 410, 401, 'ffeee6')  # formmethod override
    vm.click(421, 318)  # Clicking the blocked password row must not type in the address bar
    vm.type('/probe')
    vm.key('ret')
    wait_color(vm, 410, 305, 'ffeee6')
    vm.click(423, 362)
    wait_color(vm, 410, 353, 'ffeee6')  # unrelated origin
    load(vm, origin + '/large', OK)
    wait_color(vm, 415, 257, 'f6f9fa')
    vm.click(425, 362)
    wait_color(vm, 410, 353, 'ffeee6')
    require(server.urls[-2:] == ['/blocked', '/large'] and len(server.urls) == 9, server.urls)
    require('Find%2Bme' not in vm.log() and 'Z%C3%BCrich' not in vm.log(), 'Query in serial log')
    print('FORM REJECT PASS | POST, password, override, origin and size')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
            server.urls = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server)
            finally:
                server.shutdown()
