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
STYLE = (b'<title>Farben</title><style>/* local */ .hidden {display:none;}'
         b'p {background:red;} .stripe {background:#123; color: white; text-align:center}'
         b'#first {background:#abc}</style><p class="hidden">HiddenCSS</p>'
         b'<p id="first" class="stripe">Mitte</p>'
         b'<p class="stripe" style="background:#5522aa">Farben</p>'
         b'<ul><li>Eintrag</li></ul><pre>Fest  zwei</pre><hr>'
         + b'<p style="background:#fff">Zeile</p>' * 18
         + b'<p>Erste Nadel</p><p>Zweite Nadel</p>')
UNICODE = ('<p>Français à Noël &amp; città &auml;ä</p><pre>项目  计划</pre>'
           '<p>' + '文件' * 40 + '</p>').encode() + b'<p>End\xe2\x82</p>'
SECOND = b'<h2>Weitergelesen</h2>' + b'<p>Eine weitere Zeile</p>' * 48
EDGE = (b'<!--' + b'x' * 4089 + b'--><p>Seite zwei</p>').ljust(8192)
assert len(EDGE) == 8192


class Page(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        self.server.urls.append(self.path)
        body = {'/dir/one': HOME, '/dir/two?x=3&y=8': SECOND,
                '/css': STYLE, '/utf8': UNICODE, '/edge': EDGE, '/bad': b'<p>Vorher</p><a href="' + b'Z' * 8000}.get(self.path, b'Fehler')
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def terminal(origin):
    with guest('user') as uart:
        for path, want in (('/dir/one', b'Echo & Luma'), ('/css', b'Fest  zwei'), ('/utf8', 'Français à Noël & città ää'.encode()), ('/edge', b'Seite zwei'), ('/bad', b'Vorher')):
            uart.send(b'f' + (origin + path).encode() + b'\r')
            result = uart.until(b'BROWSER END\r\n', 12)
            require(want in result and b'Hidden' not in result, 'Text oder versteckter Inhalt')
            if path == '/utf8':
                text = result.decode('utf-8')
                require('项目  计划' in text and 'End??' in text, 'UTF-8 layout or malformed input')
                require(text.count('文') == text.count('件') == 40, 'Character lost at wrap boundary')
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


def guide(vm):
    # Die erste Verknüpfung auf der eingebauten Startseite an ihrer
    # Hintergrundfarbe erkennen, trotz unterschiedlicher Fensterbreiten.
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        frame = desktop.capture(vm)
        for y in range(285, 600, 4):
            row = desktop.crop(frame, 0, y, 1360, 1)
            spot = row.find(bytes.fromhex('e9f5f2') * 90)
            if spot >= 0 and spot % 3 == 0:
                vm.click(spot // 3 + 50, y + 12)
                return
        time.sleep(.025)
    raise RuntimeError("Erste Anleitung fehlt im Gastbild")


# Zeilenstart im anfänglichen Webfenster, 154 px unter der Titelleistenkante.
PAGE_Y = 99 + 154


def link(vm):
    # Die erste unterstrichene Zeile finden, auch bei einer größeren Überschrift.
    deadline = time.monotonic() + 2
    while time.monotonic() < deadline:
        frame = desktop.capture(vm)
        for y in range(PAGE_Y + 17, 600, 24):
            row = desktop.crop(frame, 394, y, 24, 1)
            if row == bytes.fromhex("00776d") * 24:
                vm.click(410, y - 9)
                return
        time.sleep(.025)
    raise RuntimeError("Erster Link fehlt im Gastbild")


def restored(vm, expected):
    # Die Rückkehr zum Tab kann mehrere Timerzyklen benötigen.
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        if desktop.crop(desktop.capture(vm), 394, PAGE_Y, 360, 40) == expected:
            return True
        time.sleep(.025)
    return False


def check_scroll(vm):
    # The HTTP event precedes the redraw. SECOND has a distinct heading
    # followed by repeated body rows. Wait for those rows, then require
    # the next line to move to the top after a single keypress.
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        image = desktop.capture(vm)
        first, second, third = (desktop.crop(image, 394, PAGE_Y + 24 * i, 170, 28)
                                for i in range(3))
        if first != second == third and len(set(second)) > 3:
            vm.key('down')
            require(desktop.wait_crop(vm, 394, PAGE_Y, second), 'Scrollen')
            return
        time.sleep(.025)
    raise RuntimeError('Second page did not render the heading and body rows')


def gui(tmp, origin, http):
    secret = secrets.token_hex(16)
    disk = tmp / 'test.img'
    source = tmp / 'Lokal.HTML'
    source.write_bytes(b'<h1>Privat</h1><a href="' + origin.encode() + b'/no">Externer Link</a>')
    launch.start(launch.options().parse_args(['--import-file', str(source)]), disk, lambda _: secret)
    with launch.volume(disk, lambda _: secret) as (actual, key, _, _):
        # Ein temporärer Testschlüssel. Der reguläre Start nutzt die Pipe.
        (tmp / 'control').write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(network=True, language='de') + launch.drive(actual)
                + boot.blob(0xc300c008, tmp / 'control') + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop devices=0x2 apps=6 isolated=6')
            event = lambda fn, marker: desktop.expect_event(vm, fn, marker)
            event(lambda: vm.key('f9'), 'WM OPEN id=0x6')
            home = desktop.capture(vm)
            event(lambda: guide(vm), 'BROWSER HTTP status=0x8')
            require(desktop.capture(vm) != home, 'Interner Link')
            event(lambda: vm.key('left'), 'BROWSER HTTP status=0x8')
            vm.type(origin + '/dir/one#x/y')
            require(http.urls == [], 'Abruf vor Bestaetigung')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            link(vm)
            time.sleep(.25)
            require(http.urls == ['/dir/one'], 'Automatischer Linkabruf')
            event(lambda: vm.click(1163, 191), 'BROWSER HTTP status=0xc8')
            require(http.urls == ['/dir/one', '/dir/two?x=3&y=8'], 'Linkaufloesung')
            check_scroll(vm)
            event(lambda: vm.click(508, 191), 'BROWSER HTTP status=0x8')
            vm.key('left')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            vm.click(414, 192)
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            require(http.urls[-2:] == ['/dir/two?x=3&y=8', '/dir/one'], 'Verlauf')
            link(vm)
            vm.click(705, 191)
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            require(http.urls[-1] == '/dir/one', 'Linkvorschau verworfen')
            # Neuer Tab, Adresse vor dem letzten Zeichen korrigieren.
            first = desktop.crop(desktop.capture(vm), 394, PAGE_Y, 360, 40)
            vm.key('t', 'ctrl')
            vm.type(origin + '/csx')
            vm.key('left')
            vm.key('delete')
            vm.key('s')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            require(http.urls[-1] == '/css', 'Adressbearbeitung')
            time.sleep(.15)
            frame = desktop.capture(vm)
            require(desktop.crop(frame, 398, PAGE_Y + 1, 1, 1) == bytes.fromhex('aabbcc'), 'ID vor Klasse')
            require(desktop.crop(frame, 398, PAGE_Y + 25, 1, 1) == bytes.fromhex('5522aa'), 'Inline vor Klasse')
            center = desktop.crop(frame, 765, PAGE_Y, 60, 14)
            require(center != bytes.fromhex('aabbcc')*60*14, 'Zentrierte Ausgabe')
            vm.key('f', 'ctrl')
            vm.type('nadel')
            time.sleep(.15)
            one = desktop.crop(desktop.capture(vm), 394, PAGE_Y, 700, 360)
            require(bytes.fromhex('ffdf8d')*6 in one, 'Textsuche')
            vm.key('ret')
            time.sleep(.15)
            two = desktop.crop(desktop.capture(vm), 394, PAGE_Y, 700, 360)
            require(two != one and bytes.fromhex('ffdf8d')*6 in two, 'Nächster Treffer')
            vm.key('f', 'ctrl')
            vm.click(420, 225)  # Zeigerschatten außerhalb des Bildvergleichs
            require(restored(vm, first), 'Tab-Wechsel')
            vm.click(900, 233)
            vm.key('l', 'ctrl')
            vm.type('luma://hilfe')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0x8')
            vm.key('w', 'ctrl')
            vm.key('w', 'ctrl')
            time.sleep(.15)
            require(restored(vm, first) and len(http.urls) == 6,
                    'Tabs schließen ohne weiteren Netzabruf')
            vm.key('right')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            vm.key('left')
            event(lambda: vm.key('ret'), 'BROWSER HTTP status=0xc8')
            require(http.urls[-2:] == ['/dir/two?x=3&y=8', '/dir/one'], 'Vor und zurück')
            print('BROWSER TABS PASS | CSS, cursor, 3 tabs, find next, forward, no background fetch')
            vm.key('f4')
            vm.key('f')
            vm.type('Lokal.HTML')
            vm.key('ret')
            event(lambda: vm.key('ret'), 'WM WEB LumaFS')
            link(vm)
            vm.key('f5')
            vm.type('wache Lokal.HTML')
            event(lambda: vm.key('ret'), 'WM AGENT op=0x21')
            vm.key('f9')
            vm.wait('JOB SNAPSHOT count=0x1', 10)
            event(lambda: vm.key('f10'), 'JOB CANCELLED')
            vm.key('f2')
            event(lambda: vm.key('s', 'ctrl'), 'WM SAVED')
            require(len(http.urls) == 8, 'Unerwartete Netzaktivitaet')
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
            require(http.urls == ['/dir/one', '/css', '/utf8', '/edge', '/bad'], 'Fremder Abruf')
            http.urls.clear()
            with tempfile.TemporaryDirectory(prefix='luma-web-') as name:
                gui(Path(name), origin, http)
        finally:
            http.shutdown()
            server.join(3)


if __name__ == '__main__':
    main()
