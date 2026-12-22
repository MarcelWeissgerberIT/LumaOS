"""Zunder CSS in the actual ARM64 guest. Only loopback fixtures, no accounts."""
import gzip
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import tempfile
import threading
import time

import desktop
from test_system import require
from test_zunder import guest, load, pixel, toggle


PAGE = b"""<html><head><style>
    :root { --ink: rgb(20 49 66); --paper: #acddff; }
    @import url("/ignored");
    p { color: var(--ink); background: #dce5ec; }
    * { background: white; }
    .accent { background: #145ac1; }
    #intro { background: #112233; }
    .feature > p.accent[data-kind='ok'] { background: #0088cc !important; }
    .feature p:not(.muted) { display:none }
    [hidden] { display:none; }
    .note { background: var(--paper); }
    .before, .after { background: #9cc; }
    .tone { background: #97abdd; }
    .check { background: #667799; }
    @supports (display:grid) { p { display:none!important } }
    @media print { .check { display:none } }
    @media screen and (min-width: 400px) and (max-width: 2400px) {
        main > section p.check { background: rgb(100% 80% 60%); }
        @media (max-width:120px) { p { display:none } }
    }
    .outer > .card .title { background: rebeccapurple }
    .dup { background: #18a !IMPORTANT; background: orange; }
    .typo { font-weight: normal; background: white; }
    .typo.heavy { font-weight: 700; }
</style>
<link rel=stylesheet href="/first.css">
<style>.after {background: rgb(52, 86, 120)}</style>
<link rel=stylesheet media=screen href="/second.css">
<link rel=stylesheet href="/not-css">
<link rel=stylesheet media=print href="/print.css">
</head><body><main>
<div hidden><p style="display:block!important">Hidden</p></div>
<section class="feature">
<p CLASS="beta accent" id=intro data-kind="ok" style="background:#888">One</p>
<p class="accent" data-kind="ok" style="background:#87a903 !important">Two</p>
<p class="note">Three</p>
<p class="check">Four</p>
<p class="before">Five</p>
<p class="after">Six</p>
<p class="tone">Seven</p>
<div class="outer"><div class="card"><div class="card"><p class="title">Eight</p></div></div></div>
<p class="dup">Nine</p>
<p class="typo">Weight</p>
<p class="typo heavy">Weight</p>
</section></main></body></html>"""
BEFORE = ['0088cc', '87a903', 'acddff', 'ffcc99', '99cccc', '345678',
          '97abdd', '663399', '1188aa', 'ffffff', 'ffffff']
AFTER = BEFORE[:4] + ['cde1ef', '345678', '13579b'] + BEFORE[7:]
SHEET = b""".before,.after { background: #cde1ef }
    .tone {background: #567} .Tone {background: red!important}
    p {font-family: "};"; unknown: url("/ignored");}
"""
# The last 64 entries occupy a separate page. The 97th must be ignored.
FULL = (b'<style>' + b'.other {background:#123}' * 95 +
        b'p {background:#632eab} p {background:red!important}</style><div class=other></div><p>Limit</p>')
# No author rule such as [hidden] supplies the browser default here.
HIDDEN = b"""<div hidden="hidden">Inactive alert <span hidden>Reload</span></div>
<div HiDdEn><p style="display:block!important">Inactive fallback</p></div>
<section hidden=""><form><input name=q></form></section>
<img hidden src="/unused"><hr hidden><p hidden="false">Boolean attribute</p>
<p data-hidden aria-hidden="true" title="hidden" style="background:#5adcea">Visible</p>"""
# Unused classes must not crowd a matching display rule out of the index.
# A non-focusable, aria-hidden element is still visible without that rule.
CHOICE = (b'<style>' + b'.absent {color:#333}' * 100 +
          b""".later {display:none} .visible {display:none} .visible {display:block}</style>
<form><input type=password tabindex=-1 aria-hidden=true class=later></form>
<select style="background:#5adcea"><option>Wrong</option><option selected>A &amp; B</option>
<option>Wrong again</option></select>
<select><option disabled>Skip<option label="Second">Wrong</select>
<p class=visible tabindex=-1 aria-hidden=true>Visible sibling</p>""")
LABELS = b"""<p style="background:#5adcea">A &amp; B</p><p>Second</p><p>Visible sibling</p>"""
REPLIES = {
    '/choice': ('text/html', CHOICE),
    '/labels': ('text/html', LABELS),
    '/hidden': ('text/html', HIDDEN),
    '/style': ('text/html', PAGE),
    '/first.css': ('text/css; charset=UTF-8', SHEET),
    '/second.css': ('text/css', gzip.compress(b'.tone {background: #13579bff}')),
    '/not-css': ('text/html', b'p {display:none!important}'),
    '/full': ('text/html', FULL),
}


class Page(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.paths.append(self.path)
        mime, data = REPLIES.get(self.path, ('text/html', b'Unexpected'))
        self.send_response(200)
        self.send_header('Content-Type', mime)
        if self.path == '/second.css':
            self.send_header('Content-Encoding', 'gzip')
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def rows(vm, expected):
    until = time.monotonic() + 4
    while time.monotonic() < until:
        frame = desktop.capture(vm)
        got = [desktop.crop(frame, 790, 254 + 24 * i, 1, 1).hex()
               for i in range(len(expected))]
        if got == expected:
            samples = [desktop.crop(frame, 395, 254 + 24*i, 115, 17) for i in (9, 10)]
            ink = bytes.fromhex('143142')
            require(0 < samples[0].count(ink) < samples[1].count(ink),
                    'Expected more foreground pixels for bold than regular text')
            return
        time.sleep(.025)
    raise RuntimeError(f'CSS rows {got} expected {expected}\n{vm.log()[-900:]}')


def check(vm, server):
    origin = f'http://10.0.2.2:{server.server_port}'
    toggle(vm, 'ONLINE')
    load(vm, origin + '/style', 'BROWSER HTTP status=0xc8 ')
    rows(vm, BEFORE)
    require(server.paths == ['/style'], 'CSS fetched before consent')
    vm.key('s', 'ctrl')
    rows(vm, AFTER)
    paths = ['/style', '/first.css', '/second.css', '/not-css']
    require(server.paths == paths, f'Unexpected requests {server.paths}')
    print('ZUNDER CSS PASS | cascade, media, compound selectors, variables, weight, external order, MIME, gzip')
    vm.key('t', 'ctrl')
    load(vm, origin + '/full', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '632eab')
    vm.key('w', 'ctrl')
    rows(vm, AFTER)
    require(server.paths == paths + ['/full'], 'Stylesheet repeated on tab restoration')
    print('ZUNDER CSS PASS | 96 rules, restored tab, no implicit stylesheet request')
    load(vm, origin + '/hidden', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '5adcea')
    require(server.paths == paths + ['/full', '/hidden'], 'Unexpected resource request')
    print('ZUNDER CSS PASS | HTML hidden attribute, inherited visibility, visible sibling')
    load(vm, origin + '/labels', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '5adcea')
    expected = desktop.crop(desktop.capture(vm), 390, 249, 235, 96)
    load(vm, origin + '/choice', 'BROWSER HTTP status=0xc8 ')
    pixel(vm, '5adcea')
    require(desktop.crop(desktop.capture(vm), 390, 249, 235, 96) == expected,
            'Wrong select label or visibility')
    print('ZUNDER CSS PASS | late display rule, aria-hidden, read-only select labels')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Page) as server:
            server.paths = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server)
            finally:
                server.shutdown()
