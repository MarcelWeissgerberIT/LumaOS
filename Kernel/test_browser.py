"""Echte F9-Navigation im ARM64-Gast. Der einzige HTTP-Server liegt auf Loopback."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import secrets
import tempfile
import threading
import time

import boot
import desktop
from guest import Guest
import launch
from test_system import require
from test_network import guest


HOME = (b'<head><title>HiddenTitle</title></head><h1>Echo &amp; Luma</h1>'
        b'<script>HiddenScript</script><style>HiddenStyle</style>'
        b'<!-- HiddenComment --><A class="accent" HREF="two?x=3&amp;y=8#here">Weiter</A>'
        b'<a href="/home">Anfang</a><p>Hallo &lt;Text&gt; &quot;Ok&quot;</p>'
        b'<img src="/no"><iframe src="/no"></iframe><p>Ende</p>')
SECOND = b'<h2>Weitergelesen</h2>' + b'<p>Eine weitere Zeile</p>' * 48
EDGE = (b'<!--' + b'x' * 4089 + b'--><p>Seite zwei</p>').ljust(8192)
assert len(EDGE) == 8192


class Page(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        body = {'/dir/one': HOME, '/dir/two?x=3&y=8': SECOND,
                '/edge': EDGE, '/bad': b'<p>Vorher</p><a href="' + b'Z' * 8000}.get(self.path, b'Fehler')
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def terminal(origin):
    with guest('user') as uart:
        for path, want in (('/dir/one', b'Echo & Luma'), ('/edge', b'Seite zwei'), ('/bad', b'Vorher')):
            uart.send(b'f' + (origin + path).encode() + b'\r')
            result = uart.until(b'BROWSER END\r\n', 12)
            require(want in result and b'Hidden' not in result, 'Text oder versteckter Inhalt')
            if path == '/dir/one':
                require(b'Hallo <Text> "Ok"' in result, 'HTML-Entitaeten')
        for address, code in [('https://10.0.2.2/', 10), ('file:///secret', 7),
                              ('luma://dokument', 2), ('luma://hilfe', 8),
                              ('http://user@10.0.2.2/', 2), ('x' * 513, 2)]:
            uart.send(b'f' + address.encode() + b'\r')
            reply = uart.until(b'BROWSER END\r\n', 15)
            require(f'status={code:#x} '.encode() in reply, address)
        uart.send(b'i')
        uart.until(b'FREE FRAMES=0x7dfc', 5)
    print('BROWSER TEXT PASS | entities, hidden content, malformed tag, page boundary, scheme, frames')


def gui(tmp, origin, http):
    secret = secrets.token_hex(16)
    disk = tmp / 'test.img'
    source = tmp / 'Lokal.HTML'
    source.write_bytes(b'<h1>Privat</h1><a href="' + origin.encode() + b'/no">Externer Link</a>')
    launch.start(launch.options().parse_args(['--import-file', str(source)]), disk, lambda _: secret)
    with launch.volume(disk, lambda _: secret) as (actual, key, _, _):
        # Ein temporärer Testschlüssel. Der reguläre Start nutzt die Pipe.
        (tmp / 'control').write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(network=True) + launch.drive(actual)
                + boot.blob(0xc300c008, tmp / 'control') + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop devices=0x2 apps=6 isolated=6')
            event = lambda fn, marker: desktop.expect_event(vm, fn, marker)
            event(lambda: vm.key('f9'), 'WM OPEN id=0x6')
            home = desktop.capture(vm)
            event(lambda: vm.click(512, 358), 'BROWSER HTTP status=0x8')
            require(desktop.capture(vm) != home, 'Interner Link')
            event(lambda: vm.key('left'), 'BROWSER HTTP status=0x8')
            vm.type(origin + '/dir/one#x/y')
            require(http.urls == [], 'Abruf vor Bestaetigung')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            vm.click(420, 286)
            time.sleep(.25)
            require(http.urls == ['/dir/one'], 'Automatischer Linkabruf')
            event(lambda: vm.click(1163, 191), 'BROWSER HTTP status=0xc8')
            require(http.urls == ['/dir/one', '/dir/two?x=3&y=8'], 'Linkaufloesung')
            before = desktop.crop(desktop.capture(vm), 392, 253, 430, 25)
            vm.key('down')
            after = desktop.crop(desktop.capture(vm), 392, 253, 430, 25)
            require(before != after, 'Scrollen')
            event(lambda: vm.click(508, 191), 'BROWSER HTTP status=0x8')
            vm.key('left')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            vm.click(414, 192)
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            require(http.urls[-2:] == ['/dir/two?x=3&y=8', '/dir/one'], 'Verlauf')
            vm.click(420, 286)
            vm.click(705, 191)
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            require(http.urls[-1] == '/dir/one', 'Linkvorschau verworfen')
            vm.key('f4')
            vm.key('f')
            vm.type('Lokal.HTML')
            vm.key('ret')
            event(lambda: vm.key('ret'), 'WM WEB LumaFS')
            vm.click(420, 286)
            vm.key('f5')
            vm.type('wache Lokal.HTML')
            event(lambda: vm.key('ret'), 'WM AGENT op=0x21')
            vm.key('f9')
            vm.wait('JOB SNAPSHOT count=0x1', 10)
            event(lambda: vm.key('f10'), 'JOB CANCELLED')
            vm.key('f2')
            event(lambda: vm.key('s', 'ctrl'), 'WM SAVED')
            require(len(http.urls) == 5, 'Unerwartete Netzaktivitaet')
            require('APP STOP' not in vm.log() and 'Privat' not in vm.log(), 'Isolation')
    print('BROWSER GUI PASS | F9, back, confirmed link, scroll, encrypted HTML, background job, F10')


def main():
    with ThreadingHTTPServer(('127.0.0.1', 0), Page) as http:
        http.urls = []
        server = threading.Thread(target=http.serve_forever, daemon=True)
        server.start()
        origin = f'http://10.0.2.2:{http.server_port}'
        try:
            terminal(origin)
            require(http.urls == ['/dir/one', '/edge', '/bad'], 'Fremder Abruf')
            http.urls.clear()
            with tempfile.TemporaryDirectory(prefix='luma-web-') as name:
                gui(Path(name), origin, http)
        finally:
            http.shutdown()
            server.join(3)


if __name__ == '__main__':
    main()
