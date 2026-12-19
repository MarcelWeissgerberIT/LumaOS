"""LumaOS 0.8 auf QEMU starten. Netzwerk nur auf ausdrücklichen Wunsch."""
import argparse
import base64
import time
import contextlib
import fcntl
import getpass
import hashlib
import json
import os
from pathlib import Path
import secrets
import select
import socket
import stat
import struct
import subprocess
import sys
import tempfile
import termios
import tty

import boot
from volume import KERNEL, ROOT, SIZE

DISK = ROOT / 'data' / 'LumaFS-0.6.img'
HEADER = 4096
VAULT = 256 << 20
MAX_FILE = 120 << 20
MODE = 0x4c554d4156303601
MAGIC = b'LUMAKEY6'
ROUNDS = 600000
BUFFER = 0xe0000000


def derive(password, salt):
    if not password or len(salt) != 32:
        raise ValueError('Passphrase oder Salt fehlt.')
    return hashlib.pbkdf2_hmac('sha256', password.encode('utf-8'), salt, ROUNDS, dklen=32)


def ask(new):
    if not sys.stdin.isatty():
        raise ValueError('Zum Entsperren bitte in einem interaktiven Terminal starten.')
    prompt = 'Neue LumaFS-Passphrase' if new else 'LumaFS-Passphrase'
    phrase = getpass.getpass(prompt + '  ')
    if new and phrase != getpass.getpass('Passphrase wiederholen  '):
        raise ValueError('Die Passphrasen stimmen nicht überein.')
    return phrase


def host_file(path, size=None):
    info = path.lstat()
    if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or info.st_nlink != 1:
        raise ValueError('LumaFS erwartet eine eigene reguläre Datei ohne Links.')
    if size is not None and info.st_size != size:
        raise ValueError('LumaFS hat eine unerwartete Größe.')
    return info


@contextlib.contextmanager
def volume(path, password=ask):
    """Erst nach erfolgreichem Gaststart bekommt eine neue Datei ihren Namen."""
    path = path.absolute()
    if path.parent.is_symlink():
        raise ValueError('Symbolischer Link als Datenverzeichnis abgewiesen.')
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with contextlib.ExitStack() as stack:
        # QEMU sperrt das Laufwerk selbst. Ein eigener Lock schützt
        # zusätzlich die erstmalige Erzeugung und das Einlesen des Salt.
        fd = os.open(path.with_suffix('.lock'), os.O_CREAT | os.O_NOFOLLOW | os.O_RDWR, 0o600)
        lock = stack.enter_context(os.fdopen(fd, 'r+b'))
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        new = not os.path.lexists(path)
        if new:
            if any(os.path.lexists(path.parent / f'LumaFS-{v}.img') for v in ('0.5', '0.4')):
                print('Das alte Abbild bleibt als Klartext erhalten.', flush=True)
            print('Neue verschlüsselte LumaFS-Datei. Die Passphrase lässt sich nicht zurücksetzen.', flush=True)
            stream = stack.enter_context(tempfile.NamedTemporaryFile(dir=path.parent, prefix='.luma06-', delete=False))
            actual = Path(stream.name)
            stack.callback(actual.unlink, missing_ok=True)
            salt = secrets.token_bytes(32)
            stream.write(MAGIC + salt + bytes(HEADER-40))
            stream.truncate(VAULT + HEADER)
            stream.flush()
            os.fsync(stream.fileno())
        else:
            info = host_file(path, VAULT + HEADER)
            stream = stack.enter_context(os.fdopen(os.open(path, os.O_NOFOLLOW | os.O_RDWR), 'r+b'))
            if not os.path.samestat(info, os.fstat(stream.fileno())):
                raise ValueError('Laufwerksdatei während des Öffnens geändert.')
            actual = path
            header = stream.read(HEADER)
            if header[:8] != MAGIC or any(header[40:]) or stream.read(8) != b'LVAULT06':
                raise ValueError('Unbekannter oder beschädigter LumaFS-Kopf.')
            salt = header[8:40]
        key = derive(password(new), salt)

        def publish():
            if new:
                os.fsync(stream.fileno())
                os.link(actual, path)
                actual.unlink()
        yield actual, key, new, publish


def drive(path):
    drive = dict(driver='raw', offset=HEADER, size=VAULT, **{'node-name': 'luma'},
                 file=dict(driver='file', filename=str(path)))
    return (['-global', 'virtio-mmio.force-legacy=false', '-blockdev', json.dumps(drive),
             '-device', 'virtio-blk-device,drive=luma'] + boot.flag(0xc300c000, MODE))


def import_previous(folder):
    for version in ('0.5', '0.4'):
        previous = folder / f'LumaFS-{version}.img'
        if os.path.lexists(previous):
            host_file(previous, SIZE)
            return boot.blob(BUFFER, previous) + boot.flag(0xc300c038, 1)
    return []


def graphics(tmp):
    import pixels
    (tmp / 'screen.raw').write_bytes(pixels.raster(ROOT.parent / 'Desktop' / 'LumaOS-Desktop.png'))
    return (['-device', 'ramfb', '-device', 'virtio-keyboard-device', '-device', 'virtio-tablet-device']
            + boot.blob(0xc4000000, tmp / 'screen.raw') + boot.flag(0xc2000010, 0x4c554d41))


def transfer(tmp, source, name):
    """Der Loader kopiert nur die vom Anwender gewählte Datei ins Gast-RAM."""
    path = name.encode('ascii')
    if not 0 < len(path) <= 128 or any(c < 32 or c > 126 for c in path):
        raise ValueError('LumaFS-Pfad mit 1 bis 128 ASCII-Zeichen erwartet.')
    extra = []
    size = 0
    if source is not None:
        source = source.resolve(strict=True)
        meta = source.stat()
        if not stat.S_ISREG(meta.st_mode) or meta.st_size > MAX_FILE:
            raise ValueError('Eine reguläre Eingabedatei bis 120 MiB auswählen.')
        size = meta.st_size
        if size:
            extra = boot.blob(BUFFER, source)
    req = tmp / 'request.raw'
    req.write_bytes(struct.pack('<QQQ', 1 if source is not None else 2, len(path), size) + path)
    return extra + boot.blob(0xc300e000, req)


def export(tmp, size, target):
    """Ausschließlich den vom Gast freigegebenen Puffer in eine neue Datei kopieren."""
    if not 0 <= size <= MAX_FILE:
        raise ValueError('Ungültige Ausgabelänge.')
    src = tmp / 'out.raw'
    if size:
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(120)
            sock.connect(str(tmp / 'monitor'))
            with sock.makefile('rwb', buffering=0) as io:
                if 'QMP' not in json.loads(io.readline()):
                    raise ValueError('QMP-Begrüßung fehlt.')
                for request in [{'execute': 'qmp_capabilities'},
                                {'execute': 'pmemsave', 'arguments':
                                    dict(val=BUFFER, size=size, filename='out.raw')}]:
                    sock.sendall(json.dumps(request).encode('ascii') + b'\n')
                    while True:
                        reply = json.loads(io.readline())
                        if 'error' in reply:
                            raise RuntimeError(f'Export fehlgeschlagen {reply["error"]}')
                        if 'return' in reply:
                            break
        if src.stat().st_size != size:
            raise ValueError('Unvollständige Ausgabe.')
    with tempfile.NamedTemporaryFile(dir=target.parent, prefix='.luma-out-') as dst:
        if size:
            with src.open('rb') as data:
                while True:
                    block = data.read(1 << 20)
                    if not block:
                        break
                    dst.write(block)
        dst.flush()
        os.fsync(dst.fileno())
        os.link(dst.name, target)


def wifi_credentials():
    if not sys.stdin.isatty():
        raise ValueError('Die WLAN-Anmeldung erfordert ein interaktives Terminal.')
    ssid = getpass.getpass('WLAN-Name  ').encode('ascii')
    password = getpass.getpass('WLAN-Kennwort  ').encode('ascii')
    if not (1 <= len(ssid) <= 32 and 8 <= len(password) <= 63) or any(
            c < 32 or c > 126 or c in b'",\\' for c in ssid + password):
        raise ValueError('WLAN erfordert druckbares ASCII ohne Komma, Anführungszeichen oder Backslash.')
    return bytes((len(ssid), len(password))) + ssid + password


def pinned_server(tmp, authority, cert):
    """Genau ein öffentliches DER/PEM-Blatt und sein vom Nutzer gewähltes Ziel."""
    host, sep, value = authority.lower().partition(':')
    if not host or len(host) > 253 or not host.isascii() or any(
            not label or len(label) > 63 or label[0] == '-' or label[-1] == '-' or
            not all(c.isalnum() or c == '-' for c in label) for label in host.split('.')):
        raise ValueError('TLS-Ziel als DNS-Name oder IPv4-Adresse angeben.')
    if sep and (not value.isascii() or not value.isdigit() or len(value) > 5):
        raise ValueError('Ungültiger TLS-Port.')
    port = int(value) if sep else 443
    if not 1 <= port <= 65535:
        raise ValueError('Ungültiger TLS-Port.')
    if not cert.is_file() or cert.stat().st_size > 16384:
        raise ValueError('Ein einzelnes Serverzertifikat auswählen.')
    raw = cert.read_bytes()
    if raw.startswith(b'-----BEGIN CERTIFICATE-----'):
        lines = raw.strip().splitlines()
        if lines[0] != b'-----BEGIN CERTIFICATE-----' or lines[-1] != b'-----END CERTIFICATE-----':
            raise ValueError('Ein einzelnes PEM-Zertifikat erwartet.')
        raw = base64.b64decode(b''.join(lines[1:-1]), validate=True)
    if not 256 <= len(raw) <= 8192 or raw[:2] != b'\x30\x82' or int.from_bytes(raw[2:4], 'big') != len(raw)-4:
        raise ValueError('Ein einzelnes DER- oder PEM-Zertifikat bis 8192 Bytes erwartet.')
    path = tmp / 'tls.der'
    header = struct.pack('<5Q', 0x4c554d41544c5308, len(raw), len(host), port, int(time.time()))
    path.write_bytes((header.ljust(64, b'\0') + host.encode('ascii')).ljust(512, b'\0') + raw)
    return boot.blob(0xc9000000, path)


def seed_tls(uart):
    uart.until(b'TLS SEED\r\n', 15)
    uart.send(secrets.token_bytes(32))
    uart.until(b'TLS SELFTEST PASS\r\n', 15)


@contextlib.contextmanager
def running(args, tmp, key, wifi=None, tls=False):
    # Schlüssel und frische 128 Zufallsbits über eine anonyme Pipe.
    # Auf der Kommandozeile stehen nur Modus, Adressen und Dateinamen.
    args = args + boot.flag(0xc300c048, 1) + ['-serial', 'stdio']
    if wifi is not None:
        path = wifi.resolve(strict=True)
        if not stat.S_ISCHR(path.stat().st_mode):
            raise ValueError('Als WLAN-Schnittstelle ein serielles Gerät auswählen.')
        credentials = wifi_credentials()
        args += boot.flag(0xca000000, 0x57494649)
        args += ['-chardev', 'serial,id=esp,path=' + str(path).replace(',', ',,'), '-serial', 'chardev:esp']
    proc = subprocess.Popen(args,
                            cwd=tmp, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = boot.Uart(proc)
        uart.until(b'KEY READY\r\n')
        uart.send(key + secrets.token_bytes(16))
        uart.until(b'UNLOCK PASS\r\n', 120)
        if tls:
            seed_tls(uart)
        if wifi is not None:
            uart.until(b'WIFI READY\r\n')
            uart.send(credentials)
            del credentials
            uart.until(b'WIFI ')
            print('WLAN verbunden.' if uart.until(b'\r\n') == b'CONNECTED\r\n'
                  else 'WLAN-Verbindung fehlgeschlagen. LumaOS bleibt offline.', flush=True)
        yield uart
    finally:
        boot.stop(proc)


def relay(uart, terminal):
    proc = uart.p
    tty_mode = terminal and sys.stdin.isatty()
    old = termios.tcgetattr(sys.stdin) if tty_mode else None
    try:
        if tty_mode:
            tty.setcbreak(sys.stdin.fileno())
        if uart.pending:
            sys.stdout.buffer.write(uart.pending)
            sys.stdout.buffer.flush()
        sources = [proc.stdout, sys.stdin] if terminal else [proc.stdout]
        while True:
            ready = select.select(sources, [], [])[0]
            if proc.stdout in ready:
                chunk = os.read(proc.stdout.fileno(), 8192)
                if not chunk:
                    break
                sys.stdout.buffer.write(chunk)
                sys.stdout.buffer.flush()
            if sys.stdin in ready:
                data = os.read(sys.stdin.fileno(), 4096)
                if not data:
                    return
                uart.send(data)
        if proc.wait() not in (0, -2):
            raise RuntimeError('QEMU wurde unerwartet beendet.')
    finally:
        if old is not None:
            termios.tcsetattr(sys.stdin, termios.TCSADRAIN, old)


def start(opts, disk=DISK, password=ask):
    incoming = opts.import_file
    outgoing = opts.export_file
    if bool(outgoing) != bool(opts.to) or (opts.name is not None and not incoming):
        raise ValueError('--export-file braucht --to, --name gehört zu --import-file.')
    if opts.to and os.path.lexists(opts.to):
        raise ValueError('Das Exportziel existiert bereits.')
    moving = incoming is not None or outgoing is not None
    tls = opts.tls_host is not None or opts.tls_cert is not None
    if tls and not (opts.network and opts.tls_host and opts.tls_cert):
        raise ValueError('Für HTTPS gemeinsam --network --tls-host HOST[:PORT] --tls-cert DATEI angeben.')
    if moving and (opts.network or opts.wifi_serial):
        raise ValueError('Dateitransfer erfordert einen Start ohne Netzwerk.')
    if not KERNEL.is_file():
        subprocess.run(['sh', 'build.sh'], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix='luma06-') as name:
        tmp = Path(name)
        args = boot.machine(opts.model, opts.tokens, tmp=tmp, cores=opts.cores, network=opts.network)
        if tls:
            args += pinned_server(tmp, opts.tls_host, opts.tls_cert)
        if moving:
            args += transfer(tmp, incoming, outgoing or opts.name or incoming.name)
            args += ['-display', 'none', '-qmp', 'unix:monitor,server=on,wait=off']
        elif opts.terminal:
            args += ['-display', 'none']
        else:
            args += graphics(tmp)
        with volume(disk, password) as (actual, key, new, publish):
            if new and moving and (outgoing or import_previous(disk.parent)):
                raise ValueError('Vor dem Transfer einmal regulär mit dem neuen Laufwerk starten.')
            if new and not moving:
                args += import_previous(disk.parent)
            with running(args + drive(actual), tmp, key, opts.wifi_serial, tls) as uart:
                if moving:
                    uart.until(b'TRANSFER IN ' if incoming else b'TRANSFER OUT ', 180)
                    size = int(uart.until(b'\r\n'), 16)
                    if outgoing:
                        export(tmp, size, opts.to)
                    publish()
                    print(f'LumaFS hat {size} Bytes übertragen.')
                    return
                uart.until(b'READY ')
                publish()
                print(f'LumaFS entsperrt  {disk}', flush=True)
                if opts.network or opts.wifi_serial:
                    print('HTTP ist unverschlüsselt. Nur mit Testdaten verwenden.', flush=True)
                if opts.terminal:
                    uart.until(b'release A/B')
                    uart.until(b'\n')
                    if not opts.monitor:
                        uart.send(b'o')
                    print('o öffnet den Agenten. ende kehrt zum Monitor zurück. Strg+C beendet QEMU.', flush=True)
                relay(uart, opts.terminal)


def options(terminal=False):
    p = argparse.ArgumentParser(description=__doc__)
    p.set_defaults(terminal=terminal)
    p.add_argument('--terminal', action='store_true', help='Agent im Terminal öffnen')
    p.add_argument('--monitor', action='store_true', help='Direkt zum Kernelmonitor')
    p.add_argument('--model', type=Path, help='Lokales GGUF v3 für den EL0-Decoder')
    p.add_argument('--tokens', type=int, default=8, help='GGUF-Ausgabelimit von 1 bis 64')
    p.add_argument('--cores', type=int, choices=(1, 4), default=0,
                   help='Kerne pro Inferenz, standardmäßig vier bei GGUF und einer beim kleinen Modell')
    net = p.add_mutually_exclusive_group()
    net.add_argument('--network', action='store_true', help='VirtIO-Ethernet für HTTP und optionales TLS aktivieren')
    net.add_argument('--wifi-serial', type=Path, help='Serielles ESP-AT-Modul für WLAN, 115200 Baud')
    p.add_argument('--tls-host', help='Vertrauensziel für TLS, Host oder Host:Port')
    p.add_argument('--tls-cert', type=Path, help='Vorab geprüftes Serverzertifikat als DER oder PEM')
    group = p.add_mutually_exclusive_group()
    group.add_argument('--import-file', type=Path, help='Eine Datei in LumaFS anlegen')
    group.add_argument('--export-file', help='Eine Datei als Klartext exportieren')
    p.add_argument('--name', help='Zielpfad im LumaFS-Laufwerk')
    p.add_argument('--to', type=Path, help='Neues lokales Exportziel')
    return p


def run(opts):
    if opts.monitor:
        opts.terminal = True
    try:
        start(opts)
    except KeyboardInterrupt:
        pass
    except (OSError, EOFError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(f'LumaOS  {error}') from error


if __name__ == '__main__':
    run(options(terminal=True).parse_args())
