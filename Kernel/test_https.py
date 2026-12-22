"""TLS-1.3-Interoperabilität mit einem unabhängigen, temporären Loopback-Server."""
from pathlib import Path
import contextlib
import json
import secrets
import subprocess
import socket
import time
import tempfile

import boot
import launch

# Nur die Testgegenstelle verwendet das eingebaute TLS-Modul von Node.
# Sie hat keinen Zugriff auf die internen Daten des Gast-Clients.
SERVER = r"""
const tls=require('node:tls'), fs=require('node:fs');
const server=tls.createServer({
  key: fs.readFileSync('key.pem'), cert: fs.readFileSync('cert.pem'),
  minVersion:'TLSv1.3',maxVersion:'TLSv1.3',ecdhCurve:'X25519',
  ciphers:'TLS_CHACHA20_POLY1305_SHA256'
}, s=>{
  let input='';
  s.on('error',()=>{});
  s.on('data',data=>{
    input+=data.toString('ascii');
    if(!input.includes('\r\n\r\n')) return;
    const target=input.split(' ')[1];
    fs.appendFileSync('log',JSON.stringify([s.getProtocol(),s.getCipher().name,target])+'\n');
    const page=target==='/remote' ? fs.readFileSync('remote.html','ascii') :
        target==='/code.js' ? fs.readFileSync('code.js','ascii') :
        target==='/ref' ? fs.readFileSync('ref.html','ascii') :
        target==='/js' ? fs.readFileSync('js.html','ascii') : '<h1>Privat &amp; Lokal</h1><p>TLS13 erfolgreich</p>';
    const hdr='HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n';
    const length=target==='/again' ? '' : 'Content-Length: '+page.length+'\r\n';
    const response=(target==='/code.js'?hdr.replace('text/html','application/javascript'):hdr)+length+'\r\n'+page;
    s.write(response.slice(0,27));
    setTimeout(()=>s.end(response.slice(27)),10);
  });
});
server.listen(0,'127.0.0.1',()=>console.log(server.address().port));
"""


def certificate(tmp, name, san='10.0.2.2'):
    cert = tmp / name
    subprocess.run(['openssl', 'req', '-new', '-x509', '-newkey', 'rsa:2048', '-nodes',
                    '-keyout', str(tmp / 'key.pem'), '-out', str(cert), '-days', '1',
                    '-subj', '/CN=LumaTest', '-addext', f'subjectAltName=IP:{san}',
                    '-addext', 'basicConstraints=critical,CA:FALSE',
                    '-addext', 'keyUsage=critical,digitalSignature',
                    '-addext', 'extendedKeyUsage=serverAuth'], check=True, stderr=subprocess.PIPE)
    return cert


@contextlib.contextmanager
def server(tmp):
    process = subprocess.Popen(['node', '-e', SERVER], cwd=tmp, stdout=subprocess.PIPE)
    try:
        yield '10.0.2.2:' + str(int(process.stdout.readline()))
    finally:
        process.terminate()
        process.wait(timeout=5)
        process.stdout.close()


def visit(uart, url, code):
    uart.send(b'f'+url.encode('ascii')+b'\r')
    result = uart.until(b'BROWSER END\r\n', 22)
    if f'status={code:#x} '.encode() not in result:
        raise RuntimeError(f'HTTPS-Fehler {result[-480:]!r}')
    ok = code == 200
    if (b'BROWSER TLS1.3 PIN PASS' in result) != ok or (b'Privat & Lokal' in result) != ok:
        raise RuntimeError('Falscher TLS-Status oder Antwortinhalt')


def desktop_check(tmp, authority, cert, password):
    import desktop
    from guest import Guest
    import test_javascript as js
    (tmp / 'ref.html').write_text(js.REF, encoding='ascii')
    (tmp / 'js.html').write_text(js.JS, encoding='ascii')
    (tmp / 'remote.html').write_text(js.BASE + '<script src="/code.js">bad()</script>', encoding='ascii')
    (tmp / 'code.js').write_text('document.getElementById("out").textContent="Wert 42";', encoding='ascii')
    peer = tmp / 'peer'
    peer.mkdir()
    alternate = certificate(peer, 'cert.pem')
    with server(peer) as second, launch.volume(tmp / 'test.img', lambda _: password) as (actual, key, _, _):
        # Nur Testdaten, eigener QMP-Kanal für die Desktop-Ereignisse.
        (tmp / 'control').write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(network=True, language='de') + launch.drive(actual)
                + boot.blob(0xc300c008, tmp/'control') + launch.graphics(tmp)
                + launch.pinned_servers(tmp, [(authority, cert), (second, alternate)]))
        vm = Guest(args, tmp)
        pos = vm.args.index('-serial')
        vm.args[pos:pos+2] = ['-chardev', 'socket,id=console,path=uart.sock,server=on,wait=off,logfile=uart.log',
                             '-serial', 'chardev:console']
        with vm, socket.socket(socket.AF_UNIX) as channel:
            channel.connect(str(tmp / 'uart.sock'))
            vm.wait('TLS SEED', 15)
            channel.sendall(secrets.token_bytes(32))
            vm.wait('READY desktop')
            vm.key('f9')
            def load(path, host=authority, code=200):
                vm.type('https://' + host + path)
                desktop.expect_event(vm, lambda: vm.key('ret'), f'BROWSER HTTP status={code:#x} ')
            load('/ref')
            time.sleep(.25)
            screen = desktop.capture(vm)
            ref = {s: js.glyphs(screen, i) for i, s in enumerate(js.MARKS)}
            if len(set(ref.values())) != len(ref):
                raise RuntimeError('Statische Vergleichszeilen fehlen')
            vm.key('t', 'ctrl')
            load('/tab', second)
            vm.key('l', 'ctrl')
            load('/unknown', '10.0.2.2:1', 10)
            vm.click(420, 233)
            load('/js')
            js.check(vm, ref, 'Statisch', 'F7 JS aus')
            vm.key('f7')
            js.check(vm, ref, 'Wert 42', 'F7 JS an')
            vm.click(420, 286)
            js.check(vm, ref, 'Wert 43', 'F7 JS an')
            if [json.loads(row)[2] for row in (peer / 'log').read_text().splitlines()] != ['/tab']:
                raise RuntimeError('Unerwarteter GET im zweiten Tab')
            vm.key('l', 'ctrl')
            load('/remote')
            js.check(vm, ref, 'Statisch', 'F7 JS aus')
            desktop.expect_event(vm, lambda: vm.key('f7'), 'ZUNDER SCRIPT PASS')
            js.check(vm, ref, 'Wert 42', 'F7 JS an')
            if vm.log().count('BROWSER TLS1.3 PIN PASS') != 4:
                raise RuntimeError('Authentifizierte Verbindungen fehlen')
    print('HTTPS GUI PASS | F9, two pinned tabs, encrypted inline and external JS, F7, button and pixel comparison')


def multiple(tmp, password):
    a, b = tmp / 'alpha', tmp / 'beta'
    a.mkdir()
    b.mkdir()
    leaf_a, leaf_b = certificate(a, 'cert.pem'), certificate(b, 'cert.pem')

    def parse(flags):
        return launch.pin_targets(launch.options().parse_args(flags))

    def reject(flags):
        try:
            launch.pinned_servers(tmp, parse(flags))
        except ValueError:
            return
        raise RuntimeError('Ungültige TLS-Freigabe akzeptiert')

    reject(['--tls-pin', f'test.invalid={leaf_a}'])
    reject(['--network', '--tls-host', 'test.invalid'])
    reject(['--network', '--tls-pin', 'test.invalid'])
    reject(['--network', '--tls-host', 'Test.invalid', '--tls-cert', str(leaf_a),
            '--tls-pin', f'test.invalid:443={leaf_b}'])

    with server(a) as one, server(b) as two:
        flags = ['--network', '--tls-pin', f'{one}={leaf_a}']
        for i in range(6):
            flags += ['--tls-pin', f'local{i}.invalid={leaf_a}']
        flags += ['--tls-pin', f'{two}={leaf_b}']
        reject(flags + ['--tls-pin', f'ninth.invalid={leaf_a}'])
        # Position 1 und 8 derselben VM, danach unbekannter Port und Rückwechsel.
        with launch.volume(tmp / 'pins.img', lambda _: password) as (actual, key, _, publish):
            args = boot.machine(network=True, language='de') + ['-display', 'none'] + launch.drive(actual)
            args += launch.pinned_servers(tmp, parse(flags))
            with launch.running(args, tmp, key, tls=True) as uart:
                uart.until(b'READY h help')
                publish()
                visit(uart, 'https://' + one + '/alpha', 200)
                visit(uart, 'https://' + two + '/beta', 200)
                visit(uart, 'https://10.0.2.2:1/unknown', 10)
                visit(uart, 'https://' + one + '/return', 200)

        # Das richtige Blatt am anderen Port darf keine Freigabe erteilen.
        with launch.volume(tmp / 'pins.img', lambda _: password) as (actual, key, _, _):
            args = boot.machine(network=True, language='de') + ['-display', 'none'] + launch.drive(actual)
            args += launch.pinned_servers(tmp, [(one, leaf_b), (two, leaf_a)])
            with launch.running(args, tmp, key, tls=True) as uart:
                uart.until(b'READY h help')
                visit(uart, 'https://' + one + '/wrong', 11)
                visit(uart, 'https://' + two + '/wrong', 11)
        for folder, paths in ((a, ['/alpha', '/return']), (b, ['/beta'])):
            if [json.loads(row)[2] for row in (folder / 'log').read_text().splitlines()] != paths:
                raise RuntimeError('Unerwarteter GET beim Wechsel des TLS-Ziels')
    print('HTTPS PINS PASS | 8 targets, A/B/unknown/A, swapped certificates, duplicate and limit')


def main():
    with tempfile.TemporaryDirectory(prefix='luma-https-') as name:
        tmp = Path(name)
        (tmp/'log').touch()
        other = certificate(tmp, 'other.pem')
        wrong_host = certificate(tmp, 'name.pem', '10.0.2.9')
        valid = certificate(tmp, 'cert.pem')
        password = secrets.token_hex(16)
        multiple(tmp, password)
        with server(tmp) as authority:
            for leaf, days, code in ((valid, 0, 200), (wrong_host, 0, 10), (other, 0, 11),
                                     (valid, -2, 10), (valid, 2, 10)):
                with launch.volume(tmp / 'test.img', lambda _: password) as (actual, key, _, publish):
                    args = boot.machine(network=True, language='de') + ['-display','none'] + launch.drive(actual)
                    args += launch.pinned_server(tmp, authority, leaf)
                    if days:
                        # Nur die Test-VM erhält eine abweichende Startzeit.
                        with (tmp / 'tls.der').open('r+b') as trust:
                            trust.seek(32)
                            trust.write((int(time.time()) + days * 86400).to_bytes(8, 'little'))
                    with launch.running(args, tmp, key, tls=True) as uart:
                        uart.until(b'READY h help')
                        publish()
                        visit(uart, 'https://10.0.2.2:1/other', 10)
                        visit(uart, 'https://'+authority+'/test#local', code)
                        if code == 200:
                            visit(uart, 'https://'+authority+'/again', 200)
                        uart.send(b'i')
                        uart.until(b'FREE FRAMES=0x7dfc', 5)
            desktop_check(tmp, authority, valid, password)
            log = [json.loads(row) for row in (tmp/'log').read_text().splitlines()]
            expected = [['TLSv1.3', 'TLS_CHACHA20_POLY1305_SHA256', p] for p in ('/test','/again','/ref','/js','/remote','/code.js')]
            if log != expected:
                raise RuntimeError(f'Unerwarteter HTTPS-Verkehr {log!r}')
    print('HTTPS PASS | TLS 1.3, X25519, RSA-PSS, ChaCha20-Poly1305, SAN, pin, port, time, close_notify, reconnect')


if __name__ == '__main__':
    main()
