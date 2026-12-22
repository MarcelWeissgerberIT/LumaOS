"""Guest form tests. Loopback HTTP here, with a helper for the local HTTPS fixture."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import desktop
from test_system import require
from test_zunder import guest, load, toggle
from test_zunder_assets import PAIR

CENTERED = b"""<style>.mast {text-align: center} .right {text-align: right}</style>
<div class=mast><img src=/pair.gif width=32 alt=Logo></div>
<center><form action=/lookup><input type=search name=q value=42>
<span><input type=submit name=send value=Find></span>&nbsp;
<span><button name=send value=Next>Next</button></span></form></center>
<form style="text-align:center"><input name=other><button>Solo</button>
<button class=right>Right</button></form>"""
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
# The HTTPS fixture listens on 10.0.2.2 with an ephemeral port. The first
# two targets change the port or the protocol of the original document.
POST_BLOCKED = '''<form method=post action="https://10.0.2.2:1/other"><input type=password name=p></form>
<form method=post action="http://10.0.2.2/insecure"><input type=password name=p></form>
<form method=post action="/oversize"><input type=hidden name=csrf value="''' + '+' * 1500 + '''">
<button>Too large</button></form>
<form method=post enctype="multipart/form-data"><button>Upload</button></form>
<form method=get><input type=password name=p></form>
<form method=post><button formaction="https://10.0.2.2:1/override">Override</button></form>'''
OK = 'BROWSER HTTP status=0xc8 '


class Site(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        body = {'/form': SEARCH, '/defaults?old': DEFAULTS, '/blocked': BLOCKED, '/choices': CHOICES,
                '/large': OVERFLOW, '/center': CENTERED, '/pair.gif': PAIR}.get(self.path, b'<p>OK</p>')
        self.send_response(200)
        self.send_header('Content-Type', 'image/gif' if body == PAIR else 'text/html')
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


def check_login_fields(vm):
    """Check the two-field HTTPS fixture with synthetic inputs, without sending."""
    def value(y):
        return desktop.crop(desktop.capture(vm), 405, y, 170, 28)

    def cleared():
        wait_color(vm, 755, 264, 'f6f9fa')
        require(desktop.wait_crop(vm, 405, 258, user_hint), 'POST username draft survived')
        require(desktop.wait_crop(vm, 405, 306, password_hint), 'Password draft survived')

    wait_color(vm, 755, 264, 'f6f9fa')
    wait_color(vm, 755, 315, 'f6f9fa')
    user_hint, password_hint = value(258), value(306)
    log = len(vm.log())
    vm.click(818, 270)
    vm.type('trial')
    vm.click(818, 320)
    wait_color(vm, 755, 315, 'ffffff')
    empty = value(306)
    vm.type('iiiii')
    vm.click(818, 270)
    wait_color(vm, 755, 315, 'f6f9fa')
    masked = value(306)
    require(masked != password_hint, 'Password field failed to display a mask')
    vm.click(818, 320)
    for _ in range(5):
        vm.key('backspace')
    require(desktop.wait_crop(vm, 405, 306, empty), 'Editing a masked password failed')
    vm.type('WWWWW')
    vm.click(818, 270)
    require(desktop.wait_crop(vm, 405, 306, masked), 'Mask reveals underlying character shapes')
    vm.key('ret')
    wait_color(vm, 390, 185, 'e3f6f1')
    review = desktop.crop(desktop.capture(vm), 390, 226, 805, 374)
    vm.key('backspace')
    cleared()

    vm.click(818, 270)
    vm.type('second')
    vm.click(818, 320)
    vm.type('another')
    vm.click(818, 270)
    vm.key('ret')
    wait_color(vm, 390, 185, 'e3f6f1')
    require(review == desktop.crop(desktop.capture(vm), 390, 226, 805, 374),
            'POST confirmation changed with field data')
    vm.key('t', 'ctrl')
    vm.key('w', 'ctrl')
    cleared()
    require('ZUNDER QUEUED' not in vm.log()[log:], 'Submission before confirmation')
    print('FORM PRIVACY PASS | password mask, value-free confirmation, cancel and tab switch')


def check_blocked_post(vm):
    """Refuse invalid inputs before any submission to the local TLS fixture."""
    start = len(vm.log())
    for y in (257, 305, 401, 449, 497):
        wait_color(vm, 410, y, 'ffeee6')
    # A hidden value with 1500 plus signs fits the source attribute but
    # requires 4500 bytes after URL encoding. A partial body is forbidden.
    wait_color(vm, 410, 355, '006e65')
    vm.click(428, 366)
    wait_color(vm, 410, 353, 'ffeee6')
    require('ZUNDER QUEUED' not in vm.log()[start:], 'Invalid POST left the guest')
    print('FORM POST REJECT PASS | other origin, HTTP, oversize, multipart, GET password, override')


def centered(vm, server, origin):
    # The 862 px browser starts at x=364. A 448 px search bar and the
    # pair below it begin at x=571, with 12 px of inert space in between.
    load(vm, origin + '/center', OK)
    count = len(server.urls)
    wait_color(vm, 668, 264, 'eaf3f3')
    wait_color(vm, 1002, 285, 'f6f9fa')
    wait_color(vm, 583, 335, '006e65')
    wait_color(vm, 1000, 335, '006e65')
    wait_color(vm, 1002, 382, 'f6f9fa')
    wait_color(vm, 750, 430, '006e65')
    wait_color(vm, 1160, 478, '006e65')
    vm.click(420, 265)  # Previous image origin
    vm.click(420, 294)  # Previous field origin
    vm.click(795, 339)  # Between buttons
    wait_color(vm, 1002, 285, 'f6f9fa')
    require(len(server.urls) == count, 'Unrequested image or submit')
    desktop.expect_event(vm, lambda: vm.click(832, 265), 'ZUNDER IMAGE PASS')
    wait_color(vm, 781, 259, 'ff0000')
    wait_color(vm, 805, 259, '00ff00')
    vm.click(585, 293)  # At the start of the prefilled field
    wait_color(vm, 1002, 285, 'ffffff')
    vm.type('x')
    desktop.expect_event(vm, lambda: vm.drag(1214, 667, 962, 667), 'WM RESIZE w=')
    wait_color(vm, 657, 259, 'ff0000')
    wait_color(vm, 678, 259, '00ff00')
    wait_color(vm, 464, 335, '006e65')
    require(server.urls[count:] == ['/pair.gif'], 'Resize or focus produced extra requests')
    vm.click(719, 343)  # Now the second submitter, previously the first
    desktop.expect_event(vm, lambda: vm.key('ret'), OK)
    require(server.urls[count:] == ['/pair.gif', '/lookup?q=x42&send=Next'], server.urls)
    print('FORM ALIGN PASS | CSS, center, manual GIF, caret, pair gap, resize and chosen submitter')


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
    wait_color(vm, 410, 257, 'ffeee6')  # POST over HTTP
    wait_color(vm, 410, 305, 'ffeee6')  # password
    wait_color(vm, 410, 401, 'ffeee6')  # formmethod override
    vm.click(423, 271)
    vm.type('/probe')
    vm.key('ret')
    wait_color(vm, 410, 257, 'ffeee6')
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
    print('FORM REJECT PASS | insecure POST, GET password, override, origin and size')
    centered(vm, server, origin)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Site) as server:
            server.urls = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server)
            finally:
                server.shutdown()
