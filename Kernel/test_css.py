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
        b'p {background:#632eab} p {background:red!important}</style><p>Limit</p>')
REPLIES = {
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


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp, guest(Path(tmp)) as vm:
        with ThreadingHTTPServer(('127.0.0.1', 0), Page) as server:
            server.paths = []
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                check(vm, server)
            finally:
                server.shutdown()
