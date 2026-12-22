"""LumaOS 0.10.11 auf QEMU starten. Netzwerk nur auf ausdrücklichen Wunsch."""
import argparse
import base64
import time
import contextlib
import fcntl
import getpass
import hashlib
import json
import os
import re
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
from locales import selection
import app_launch
from volume import KERNEL, ROOT, SIZE

def data_directory(root):
    # A Finder bundle can be read-only or move between launches. Keep
    # updates, the data volume and its language preference independent.
    if (root.parent.name == 'Resources' and root.parent.parent.name == 'Contents'
            and root.parent.parent.parent.suffix == '.app'):
        return Path.home() / 'Library' / 'Application Support' / 'LumaOS'
    return root / 'data'


DISK = data_directory(ROOT) / 'LumaFS-0.6.img'
HEADER = 4096
VAULT = 256 << 20
LARGE_VAULT = 512 << 20
# Two 1 GiB banks follow the large LumaFS layout. Truncating a private
# working file reserves address space. Sectors are allocated on write.
EXPANDED_VAULT = LARGE_VAULT + (2 << 30)
VOLUME_SIZES = (VAULT, LARGE_VAULT, EXPANDED_VAULT)
DB_MARK = b'LUMADB11'
DB_FLAG = 0xc300c060
DB_UPGRADE = 0xc300c068
MAX_FILE = 120 << 20
MODE = 0x4c554d4156303601
MAGIC = b'LUMAKEY6'
ROUNDS = 600000
BUFFER = 0xe0000000


def derive(password, salt):
    if not password or len(salt) != 32:
        raise ValueError('Passphrase oder Salt fehlt.')
    return hashlib.pbkdf2_hmac('sha256', password.encode('utf-8'), salt, ROUNDS, dklen=32)


def ask(new, language='en'):
    words = selection.messages(language)
    if not sys.stdin.isatty():
        raise ValueError('Zum Entsperren bitte in einem interaktiven Terminal starten.')
    prompt = words['NEW_PASSWORD'] if new else words['PASSWORD']
    phrase = getpass.getpass(prompt + '  ')
    if new and (len(phrase) < 15 or len(phrase.encode('utf-8')) > 96):
        raise ValueError(account_labels(language)['LOGIN_SIZE'])
    if new and phrase != getpass.getpass(words['REPEAT'] + '  '):
        raise ValueError(words['MISMATCH'])
    return phrase


def account_labels(language):
    return json.loads((selection.ROOT / language / 'desktop.json').read_text('utf-8'))


def account_name(language):
    if not sys.stdin.isatty():
        raise ValueError('Account setup requires an interactive terminal.')
    labels = account_labels(language)
    while True:
        print(labels['LOGIN_NAME_HINT'])
        name = input(labels['LOGIN_NAME'] + '  ')
        if re.fullmatch(r'[A-Za-z0-9_-]{3,20}', name):
            return name.encode('ascii')


def host_file(path, size=None):
    info = path.lstat()
    if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or info.st_nlink != 1:
        raise ValueError('LumaFS erwartet eine eigene reguläre Datei ohne Links.')
    if size is not None and info.st_size != size:
        raise ValueError('LumaFS hat eine unerwartete Größe.')
    return info


@contextlib.contextmanager
def volume(path, password=ask, large=False, language='en', *, expand=False, guest_login=False):
    """Erst nach erfolgreichem Gaststart bekommt eine neue Datei ihren Namen."""
    words = selection.messages(language)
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
        growing = False
        target = EXPANDED_VAULT if expand else LARGE_VAULT if large else VAULT
        if new:
            if any(os.path.lexists(path.parent / f'LumaFS-{v}.img') for v in ('0.5', '0.4')):
                print(words['OLD_DISK'], flush=True)
            print(words['NEW_DISK'], flush=True)
            stream = stack.enter_context(tempfile.NamedTemporaryFile(dir=path.parent, prefix='.luma06-', delete=False))
            actual = Path(stream.name)
            stack.callback(actual.unlink, missing_ok=True)
            salt = secrets.token_bytes(32)
            stream.write(MAGIC + salt + bytes(HEADER-40))
            stream.truncate(target + HEADER)
            stream.flush()
            os.fsync(stream.fileno())
        else:
            info = host_file(path)
            size = info.st_size - HEADER
            if size not in VOLUME_SIZES:
                raise ValueError('LumaFS hat eine unerwartete Größe.')
            stream = stack.enter_context(os.fdopen(os.open(path, os.O_NOFOLLOW | os.O_RDWR), 'r+b'))
            if not os.path.samestat(info, os.fstat(stream.fileno())):
                raise ValueError('Laufwerksdatei während des Öffnens geändert.')
            actual = path
            header = stream.read(HEADER)
            volume_magic = b'LVAULT06' if size == VAULT else b'LVAULT07'
            # The host marker also rejects expanded images truncated to
            # exactly 512 MiB instead of mistaking them for legacy disks.
            marker = DB_MARK if size == EXPANDED_VAULT else bytes(8)
            if (header[:8] != MAGIC or header[40:48] != marker or any(header[48:])
                    or stream.read(8) != volume_magic):
                raise ValueError('Unbekannter oder beschädigter LumaFS-Kopf.')
            salt = header[8:40]
            if size < target:
                # Nur die Kopie vergrößern. Erst nach Freigabe durch den
                # Gast die alte Datei durch die neue Generation ersetzen.
                growing = True
                original = stream
                original.seek(0)
                stream = stack.enter_context(tempfile.NamedTemporaryFile(
                    dir=path.parent, prefix='.luma07-', delete=False))
                actual = Path(stream.name)
                stack.callback(actual.unlink, missing_ok=True)
                while stream.tell() < info.st_size:
                    n = min(1 << 20, info.st_size - stream.tell())
                    data = original.read(n)
                    if len(data) != n:
                        raise ValueError('Abbild während des Kopierens verändert.')
                    if data.count(0) == n:
                        stream.seek(n, os.SEEK_CUR)
                    else:
                        stream.write(data)
                stream.truncate(target + HEADER)
                stream.flush()
                os.fsync(stream.fileno())
        # Interactive desktops receive only the public salt. The Rust guest
        # asks for the password and derives the volume key in private memory.
        key = salt if guest_login else derive(ask(new, language) if password is ask else password(new), salt)

        def publish():
            if not (new or growing):
                return
            fd = stream.fileno()
            candidate = host_file(actual, target + HEADER)
            if not os.path.samestat(candidate, os.fstat(fd)):
                raise ValueError('Laufwerksdatei während des Öffnens geändert.')
            if target == EXPANDED_VAULT:
                # Only a successfully mounted LVAULT07 may replace an old
                # volume. Avoid the stream's read buffer after guest writes.
                if os.pread(fd, 8, HEADER) != b'LVAULT07':
                    raise ValueError('Die Umstellung auf LumaFS 0.7 wurde nicht bestätigt.')
                if os.pwrite(fd, DB_MARK, 40) != len(DB_MARK):
                    raise OSError('Die LumaDB-Kennung konnte nicht gespeichert werden.')
            os.fsync(fd)
            if new:
                os.link(actual, path)
                actual.unlink()
            else:
                current = host_file(path, info.st_size)
                if not os.path.samestat(info, current) or current.st_mtime_ns != info.st_mtime_ns:
                    raise ValueError('Abbild während des Umstiegs verändert.')
                os.replace(actual, path)
            directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
            try:
                os.fsync(directory)
            finally:
                os.close(directory)
        yield actual, key, new, publish


def drive(path):
    size = path.stat().st_size - HEADER
    if size not in VOLUME_SIZES:
        raise ValueError('Ungültige LumaFS-Größe.')
    flags = boot.flag(0xc300c050, int(size >= LARGE_VAULT))
    if size == EXPANDED_VAULT:
        flags += boot.flag(DB_FLAG, 1)
        with path.open('rb') as src:
            prefix = src.read(HEADER + 8)
        # A private copy has the legacy prefix and an existing guest
        # header. A new disk has an all-zero guest header until first boot.
        if prefix[40:48] == bytes(8) and prefix[HEADER:] in (b'LVAULT06', b'LVAULT07'):
            flags += boot.flag(DB_UPGRADE, 1)
            if prefix[HEADER:] == b'LVAULT06':
                flags += boot.flag(0xc300c058, 1)
    drive = dict(driver='raw', offset=HEADER, size=size, **{'node-name': 'luma'},
                 file=dict(driver='file', filename=str(path)))
    return (['-global', 'virtio-mmio.force-legacy=false', '-blockdev', json.dumps(drive),
             '-device', 'virtio-blk-device,drive=luma'] + boot.flag(0xc300c000, MODE)
            + flags)


def import_previous(folder):
    for version in ('0.5', '0.4'):
        previous = folder / f'LumaFS-{version}.img'
        if os.path.lexists(previous):
            host_file(previous, SIZE)
            return boot.blob(BUFFER, previous) + boot.flag(0xc300c038, 1)
    return []


def display_options(windowed):
    # Cocoa treats entering a full-screen Space and scaling the guest
    # surface as two independent operations. Request both explicitly.
    result = ['-name', 'LumaOS']
    if sys.platform == 'darwin':
        mode = 'off' if windowed else 'on'
        return result + ['-display', f'cocoa,full-screen={mode},zoom-to-fit=on']
    return result if windowed else result + ['-full-screen']


def viewport_flags():
    size = os.environ.get('LUMA_VIEWPORT', '')
    helper = ROOT / 'build' / 'viewport'
    if not size and sys.platform == 'darwin' and helper.is_file():
        try:
            size = subprocess.check_output([helper], timeout=3, text=True).strip()
        except (OSError, subprocess.SubprocessError):
            return []
    if not size and sys.platform.startswith('linux') and os.path.isfile('/usr/bin/xrandr'):
        try:
            monitors = subprocess.check_output(['/usr/bin/xrandr', '--listactivemonitors'],
                                               timeout=3, text=True, stderr=subprocess.DEVNULL)
            rows = monitors.splitlines()[1:]
            primary = next((line for line in rows if '*' in line), rows[0] if rows else '')
            geom = re.search(r' (\d+)/\d+x(\d+)/\d+[+-]', primary)
            if geom:
                size = 'x'.join(geom.groups())
        except (OSError, subprocess.SubprocessError):
            return []
    if not re.fullmatch(r'[0-9]{2,5}x[0-9]{2,5}', size):
        return []
    width, height = map(int, size.split('x'))
    return boot.flag(0xc300d088, (width << 32) | height) if width and height else []


def render_graphics(tmp):
    import pixels
    (tmp / 'screen.raw').write_bytes(pixels.raster(ROOT.parent / 'Desktop' / 'Morgenlicht.png'))
    (tmp / 'luma.raw').write_bytes(pixels.ppm_rgb(ROOT.parent / 'Desktop/Luma-Licht.png', 1344, 756))
    (tmp / 'evening.raw').write_bytes(pixels.raster(ROOT.parent / 'Desktop/Abendblau.png'))


def graphics(tmp):
    # Finder packages contain the same decoded frames as a source launch.
    # Only use them from the signed bundle, never a shared writable cache.
    if data_directory(ROOT) == ROOT / 'data':
        render_graphics(tmp)
    else:
        tmp = ROOT / 'build' / 'frames'
        for name, size in [('screen', 2720*1530*4), ('evening', 2720*1530*4), ('luma', 1344*756*3)]:
            path = tmp / (name + '.raw')
            if path.is_symlink() or not path.is_file() or path.stat().st_size != size:
                raise ValueError(f'Invalid desktop frame in LumaOS.app ({name})')
    now = time.localtime()
    return (['-device', 'ramfb', '-device', 'virtio-keyboard-device', '-device', 'virtio-tablet-device']
            + boot.blob(0xc5000000, tmp / 'evening.raw') + boot.flag(0xc300d040, 1)
            + boot.blob(0xc7900000, tmp / 'luma.raw') + boot.flag(0xc300d038, 1)
            + boot.blob(0xc4000000, tmp / 'screen.raw') + boot.flag(0xc2000010, 0x4c554d41)
            + boot.flag(0xc300d028, 1 + now.tm_hour*3600 + now.tm_min*60 + now.tm_sec))


def transfer(tmp, source, name, project=False):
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
    req.write_bytes(struct.pack('<QQQ', 4 if project else 1 if source is not None else 2, len(path), size) + path)
    return extra + boot.blob(0xc300e000, req)


def export(tmp, size, target):
    """Ausschließlich den vom Gast freigegebenen Puffer in eine neue Datei kopieren."""
    if not 0 <= size <= app_launch.MAX_ELF + 32:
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


def mac_wifi():
    """Einmalige Prüfung der aktiven IPv4-Route, ohne Netzverkehr oder Konfigurationsänderung."""
    if sys.platform != 'darwin':
        raise ValueError('--mac-wifi erfordert macOS.')

    def query(*args):
        try:
            return subprocess.check_output(args, stderr=subprocess.DEVNULL, timeout=5,
                                           env={'LC_ALL': 'C', 'PATH': '/usr/bin:/usr/sbin:/bin:/sbin'})
        except (OSError, subprocess.SubprocessError):
            raise ValueError('Die WLAN-Route konnte nicht geprüft werden. Der Gast bleibt aus.') from None

    ports = query('/usr/sbin/networksetup', '-listallhardwareports')
    wifi = re.findall(rb'^Hardware Port: (?:Wi-Fi|AirPort|WLAN)\r?\nDevice: (en[0-9]+)\r?$', ports, re.M)

    # Zwei lokale Routenabfragen aus verschiedenen IPv4-Hälften erfassen
    # auch verbreitete, der Standardroute vorgezogene geteilte VPN-Routen.
    def route(target):
        data = query('/sbin/route', '-n', 'get', '-inet', target)
        matches = re.findall(rb'^\s*interface:\s+(en[0-9]+)\s*$', data, re.M)
        return matches[0] if len(matches) == 1 else None

    device = route('default')
    if device not in wifi or any(route(ip) != device for ip in ('1.1.1.1', '208.67.222.222')):
        raise ValueError('Keine eindeutige IPv4-Route über das Mac-WLAN. Der Gast bleibt aus.')
    info = query('/sbin/ifconfig', device.decode('ascii'))
    flags = re.search(rb'flags=[0-9a-fA-F]+<([^>]+)>', info)
    if (not flags or not {b'UP', b'RUNNING'}.issubset(flags[1].split(b','))
            or not re.search(rb'^\s*status:\s+active\s*$', info, re.M)
            or not re.search(rb'^\s*inet\s+[0-9.]+\s', info, re.M)):
        raise ValueError('Das Mac-WLAN ist nicht aktiv oder hat keine IPv4-Adresse. Der Gast bleibt aus.')
    print('Mac-WLAN beim Start geprüft. QEMU folgt späteren Routenwechseln des Macs.', flush=True)
    return boot.flag(0xc300d030, 1)


def wifi_credentials():
    if not sys.stdin.isatty():
        raise ValueError('Die WLAN-Anmeldung erfordert ein interaktives Terminal.')
    ssid = getpass.getpass('WLAN-Name  ').encode('ascii')
    password = getpass.getpass('WLAN-Kennwort  ').encode('ascii')
    if not (1 <= len(ssid) <= 32 and 8 <= len(password) <= 63) or any(
            c < 32 or c > 126 or c in b'",\\' for c in ssid + password):
        raise ValueError('WLAN erfordert druckbares ASCII ohne Komma, Anführungszeichen oder Backslash.')
    return bytes((len(ssid), len(password))) + ssid + password


MAX_PINS = 8


def pin_targets(opts):
    targets = []
    if opts.tls_host is not None or opts.tls_cert is not None:
        if not opts.tls_host or not opts.tls_cert:
            raise ValueError('--tls-host HOST[:PORT] und --tls-cert DATEI zusammen angeben.')
        targets.append((opts.tls_host, opts.tls_cert))
    for arg in opts.tls_pin:
        authority, _, path = arg.partition('=')
        if not authority or not path:
            raise ValueError('--tls-pin erwartet HOST[:PORT]=DATEI.')
        targets.append((authority, Path(path)))
    if targets and not (opts.network or opts.mac_wifi):
        raise ValueError('Für HTTPS --network oder --mac-wifi angeben.')
    if len(targets) > MAX_PINS:
        raise ValueError('Höchstens acht TLS-Ziele sind möglich.')
    return targets


def pin_record(authority, cert, stamp):
    """Genau ein öffentliches DER/PEM-Blatt und sein vom Nutzer gewähltes Ziel."""
    host, sep, value = authority.lower().partition(':')
    if not host or len(host) > 253 or not authority.isascii() or any(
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
    header = struct.pack('<5Q', 0x4c554d41544c5308, len(raw), len(host), port, stamp)
    record = (header.ljust(64, b'\0') + host.encode('ascii')).ljust(512, b'\0') + raw
    return (host, port), record


def pinned_servers(tmp, targets):
    if not 1 <= len(targets) <= MAX_PINS:
        raise ValueError('Ein bis acht TLS-Ziele angeben.')
    stamp = int(time.time())
    records = {}
    for authority, cert in targets:
        target, record = pin_record(authority, cert, stamp)
        if target in records:
            raise ValueError('Jedes TLS-Ziel mit Port nur einmal angeben.')
        records[target] = record
    if len(records) == 1:
        path = tmp / 'tls.der'
        path.write_bytes(next(iter(records.values())))
        return boot.blob(0xc9000000, path)
    path = tmp / 'tls-pins.bin'
    header = struct.pack('<2Q', 0x4c554d41544c5309, len(records))
    path.write_bytes(header + b''.join(r.ljust(0x3000, b'\0') for r in records.values()))
    return boot.blob(0xc9020000, path)


def pinned_server(tmp, authority, cert):
    return pinned_servers(tmp, [(authority, cert)])


def public_roots(tmp):
    """Load only the bundled CA table. The guest validates each DER certificate."""
    source = ROOT / 'net/roots.bin'
    if not stat.S_ISREG(source.lstat().st_mode):
        raise ValueError('Missing TLS trust anchors')
    with source.open('rb') as stream:
        raw = stream.read((2 << 20) + 1)
    if (not 24 <= len(raw) <= 2 << 20 or raw[:16] != b'LUMA_CA1' + bytes(8)
            or not 1 <= struct.unpack_from('<Q', raw, 16)[0] <= 256):
        raise ValueError('Invalid TLS trust anchors')
    expected = os.environ.get('LUMA_CA_SHA512')
    if expected is not None and hashlib.sha512(raw).hexdigest() != expected:
        raise ValueError('TLS trust anchors differ from the signed desktop')
    path = tmp / 'tls-roots.bin'
    path.write_bytes(raw[:8] + struct.pack('<Q', int(time.time())) + raw[16:])
    return boot.blob(0xc9040000, path)


def seed_tls(uart):
    uart.until(b'TLS SEED\r\n', 15)
    uart.send(secrets.token_bytes(32))
    uart.until(b'TLS SELFTEST PASS\r\n', 15)


@contextlib.contextmanager
def running(args, tmp, key, wifi=None, tls=False, stderr=None, *, guest_login=False, enroll=None):
    # Schlüssel und frische 128 Zufallsbits über eine anonyme Pipe.
    # Auf der Kommandozeile stehen nur Modus, Adressen und Dateinamen.
    args = args + boot.flag(0xc300c048, 1) + ['-serial', 'stdio']
    if enroll is not None:
        if guest_login or not re.fullmatch(rb'[A-Za-z0-9_-]{3,20}', enroll):
            raise ValueError('Invalid terminal account')
        args += boot.flag(0xc300d078, 3)
    # Eigener Vorrat für AT_RANDOM und getrandom. Der Gast entnimmt
    # jedes Byte höchstens einmal. Kein Schlüsselmaterial aus LumaFS.
    entropy = tmp / 'app.random'
    entropy.write_bytes(struct.pack('<Q', 65536) + secrets.token_bytes(65536))
    args += boot.blob(0xcf01fff8, entropy)
    if wifi is not None:
        path = wifi.resolve(strict=True)
        if not stat.S_ISCHR(path.stat().st_mode):
            raise ValueError('Als WLAN-Schnittstelle ein serielles Gerät auswählen.')
        credentials = wifi_credentials()
        args += boot.flag(0xca000000, 0x57494649)
        args += ['-chardev', 'serial,id=esp,path=' + str(path).replace(',', ',,'), '-serial', 'chardev:esp']
    proc = subprocess.Popen(args, cwd=tmp, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr)
    try:
        uart = boot.Uart(proc)
        uart.until(b'SALT READY\r\n' if guest_login else b'KEY READY\r\n')
        uart.send(key + secrets.token_bytes(16))
        if enroll is not None:
            uart.until(b'ACCOUNT READY\r\n')
            uart.send(enroll.ljust(20, b'\0'))
        # A large encrypted log is verified before the unlock response.
        expanded = boot.flag(DB_FLAG, 1)[1] in args
        # Account setup is user-paced. Bound unattended launches only.
        try:
            if guest_login and boot.flag(0xc300d080, 7)[1] in args:
                # The trial may wait for a human, never indefinitely for the
                # first prompt or the filesystem after a successful login.
                uart.until(b'ACCOUNT NAME\r\n' if boot.flag(0xc300d078, 2)[1] in args
                           else b'ACCOUNT AUTH\r\n', 60)
                uart.until(b'ACCOUNT OPEN\r\n', None)
                uart.until(b'UNLOCK PASS\r\n', 300)
            else:
                uart.until(b'UNLOCK PASS\r\n', None if guest_login else (300 if expanded else 120))
        except boot.GuestClosed:
            # Closing the window during enrollment cancels the private
            # working image. Do not send Finder users to troubleshooting.
            if guest_login and proc.wait(timeout=5) == 0:
                raise SystemExit(0)
            raise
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
    updates = getattr(uart, 'updates', None)
    tty_mode = terminal and sys.stdin.isatty()
    old = termios.tcgetattr(sys.stdin) if tty_mode else None
    try:
        if tty_mode:
            tty.setcbreak(sys.stdin.fileno())
        if uart.pending:
            sys.stdout.buffer.write(updates.filter(uart.pending) if updates else uart.pending)
            sys.stdout.buffer.flush()
        sources = [proc.stdout, sys.stdin] if terminal else [proc.stdout]
        while True:
            ready = select.select(sources, [], [])[0]
            if proc.stdout in ready:
                chunk = os.read(proc.stdout.fileno(), 8192)
                if not chunk:
                    break
                sys.stdout.buffer.write(updates.filter(chunk) if updates else chunk)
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
    project = getattr(opts, 'code_project', False)
    if project and (not incoming or not opts.name or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]{0,14}', opts.name)):
        raise ValueError('--code-project requires --import-file and a project name of 1–15 characters.')
    installing = opts.install_app is not None
    cmd = app_launch.command(opts)
    app_mode = installing or cmd is not None or opts.apps
    if opts.apps:
        opts.terminal = True
    if bool(outgoing) != bool(opts.to) or (opts.name is not None and not incoming and not installing):
        raise ValueError('--export-file braucht --to, --name gehört zu --import-file oder --install-app.')
    if opts.to and os.path.lexists(opts.to):
        raise ValueError('Das Exportziel existiert bereits.')
    moving = incoming is not None or outgoing is not None
    targets = pin_targets(opts)
    zunder = getattr(opts, 'zunder', False)
    if zunder and opts.terminal:
        raise ValueError('Zunder network activation requires the desktop')
    network = opts.network or opts.mac_wifi or zunder
    if app_mode and (network or opts.wifi_serial or opts.model or opts.monitor):
        raise ValueError('App-Befehle offline ohne Zusatzmodell oder Monitor starten.')
    if moving and (network or opts.wifi_serial):
        raise ValueError('Dateitransfer erfordert einen Start ohne Netzwerk.')
    if cmd is not None and not os.path.lexists(disk):
        raise ValueError('Noch kein LumaFS-Laufwerk vorhanden. Zuerst eine App installieren oder normal starten.')
    if not KERNEL.is_file():
        subprocess.run(['sh', 'build.sh'], cwd=ROOT, check=True)
    ordinary = not (installing or moving or cmd is not None)
    guest_login = ordinary and not opts.terminal and password is ask
    prompt = ordinary and not guest_login and password is ask and sys.stdin.isatty()
    # Only the supervised Finder desktop uses this bridge. All update
    # policy, networking, signatures and persistence live in Rust.
    preference = disk
    service = 0
    if guest_login and disk == DISK and disk.parent != ROOT / 'data':
        service = int(os.environ.get('LUMA_SERVICE', '0'))
        if service not in range(9):
            raise ValueError('Invalid update status')
        if service == 7:
            disk = disk.parent / 'Updates' / 'trial.img'
    language = selection.choose(preference, opts.language, prompt)
    if guest_login and not opts.language and not selection.saved(preference):
        language = selection.detected()
    words = selection.messages(language)
    updates = selection.Updates(preference, service) if ordinary else None
    with tempfile.TemporaryDirectory(prefix='luma06-') as name:
        tmp = Path(name)
        image = Path(os.environ.get('LUMA_BOOT_IMAGE', KERNEL)) if service else KERNEL
        args = boot.machine(opts.model, opts.tokens, kernel=image, tmp=tmp, cores=opts.cores,
                            network=network, language=language,
                            accel=opts.accel or ('auto' if guest_login else 'tcg'))
        if updates:
            args += boot.flag(selection.COOKIE, updates.cookie)
        if service:
            args += boot.flag(0xc300d080, service)
        if guest_login and not opts.windowed:
            args += viewport_flags()
        if zunder:
            args += boot.flag(0xc300d098, 1)
        if installing:
            args += app_launch.install(tmp, opts.install_app, opts.name)
            args += ['-display', 'none']
        elif cmd is not None:
            args += app_launch.request(tmp, cmd) + ['-display', 'none']
        elif moving:
            args += transfer(tmp, incoming, outgoing or opts.name or incoming.name, project)
            args += ['-display', 'none', '-qmp', 'unix:monitor,server=on,wait=off']
        elif opts.terminal:
            args += ['-display', 'none']
        else:
            args += graphics(tmp)
            if guest_login:
                args += display_options(opts.windowed)
        large = installing and (tmp / 'input.elf').stat().st_size + 32 > MAX_FILE
        enroll = None

        def terminal_password(new):
            nonlocal enroll
            if new:
                enroll = account_name(language)
            return ask(new, language)

        if not guest_login and password is ask:
            password = terminal_password
        with volume(disk, password, large, language, expand=ordinary,
                    guest_login=guest_login) as (actual, key, new, publish):
            if guest_login:
                args += boot.flag(0xc300d078, 2 if new else 1)
            if large and not new and actual != disk.absolute():
                args += boot.flag(0xc300c058, 1)
            if new and cmd is not None:
                raise ValueError('Noch kein LumaFS-Laufwerk vorhanden. Zuerst eine App installieren oder normal starten.')
            if new and (moving or installing) and (outgoing or import_previous(disk.parent)):
                raise ValueError('Vor dem Transfer einmal regulär mit dem neuen Laufwerk starten.')
            if new and not moving and not installing:
                args += import_previous(disk.parent)
            if opts.mac_wifi:
                args += mac_wifi()
            if network:
                # A pin list is exclusive. Never broaden it with CA trust.
                args += pinned_servers(tmp, targets) if targets else public_roots(tmp)
            diagnostics = app_launch.diagnostics(tmp) if installing or cmd is not None else contextlib.nullcontext()
            with diagnostics as log, running(args + drive(actual), tmp, key, opts.wifi_serial, network, log,
                                            guest_login=guest_login, enroll=enroll) as uart:
                if installing:
                    app_launch.check_install(uart)
                    publish()
                    print(words['INSTALLED'] + '  ' + (opts.name or opts.install_app.name))
                    return
                if cmd is not None:
                    code = app_launch.result(uart)
                    if opts.remove_app:
                        print(words['REMOVED'] + '  ' + opts.remove_app)
                    return code
                if moving:
                    uart.until(b'TRANSFER IN ' if incoming else b'TRANSFER OUT ', 180)
                    size = int(uart.until(b'\r\n'), 16)
                    if outgoing:
                        export(tmp, size, opts.to)
                    publish()
                    print(words['TRANSFER'].format(size=size))
                    return
                uart.until(b'READY ')
                if service == 7:
                    uart.until(b'UPDATE COMMIT READY\r\n', 30)
                publish()
                if service == 7:
                    print('LUMA.TRIAL.READY', flush=True)
                    if sys.stdin.buffer.read(1) != b'Y':
                        raise RuntimeError('Update supervisor did not commit')
                    uart.send(b'Y')
                    uart.until(b'UPDATE COMMIT PASS\r\n')
                uart.updates = updates
                if (guest_login or prompt) and not opts.language and not selection.saved(preference):
                    selection.save(preference, language)
                print(words['UNLOCKED'] + '  ' + str(disk), flush=True)
                if opts.network or opts.mac_wifi or opts.wifi_serial:
                    print(words['HTTP'], flush=True)
                if opts.terminal:
                    uart.until(b'release A/B')
                    uart.until(b'\n')
                    if opts.apps:
                        uart.send(b'A')
                    elif not opts.monitor:
                        uart.send(b'o')
                    print(words['TERMINAL'], flush=True)
                relay(uart, opts.terminal)
                if service and updates.request:
                    return 81 if updates.request == 67 else 82


def cli_parser(description, language, factory, **kwargs):
    """Render help in the selected language without pre-parsing any arguments."""
    words = selection.messages(language)

    class Formatter(argparse.HelpFormatter):
        def start_section(self, heading):
            if heading in ('optional arguments', 'options'):
                heading = words['CLI_OPTIONS']
            elif heading == 'positional arguments':
                heading = words['CLI_ARGUMENTS']
            super().start_section(heading)

        def add_usage(self, usage, actions, groups, prefix=None):
            super().add_usage(usage, actions, groups, prefix or words['CLI_USAGE'] + ': ')

    class Help(argparse.Action):
        def __call__(self, parser, namespace, values, option_string=None):
            # Only argparse knows whether --help belongs to us or to --run-app.
            # Never open a disk or prompt for a saved preference to display help.
            requested = namespace.language or language
            if requested == 'auto':
                requested = selection.detected()
            target = parser if requested == language else factory(requested)
            target.print_help()
            parser.exit()

    parser = argparse.ArgumentParser(description=words[description], add_help=False,
                                     formatter_class=Formatter, **kwargs)
    parser.add_argument('-h', '--help', action=Help, nargs=0, default=argparse.SUPPRESS,
                        help=words['CLI_HELP'])
    parser.add_argument('--language', choices=selection.LANGUAGES + ('auto',), help=words['CLI_LANGUAGE'])
    return parser, words


def options(terminal=False, *, desktop=False, language='en'):
    p, words = cli_parser('CLI_DESKTOP' if desktop else 'CLI_LAUNCH', language,
                          lambda code: options(terminal, desktop=desktop, language=code))
    p.set_defaults(terminal=terminal)
    p.add_argument('--accel', choices=('auto', 'hvf', 'tcg'), help=words['CLI_ACCEL'])
    p.add_argument('--windowed', action='store_true', help=words['CLI_WINDOWED'])
    p.add_argument('--terminal', action='store_true', help=words['CLI_TERMINAL'])
    p.add_argument('--monitor', action='store_true', help=words['CLI_MONITOR'])
    p.add_argument('--model', type=Path, metavar=words['CLI_FILE'], help=words['CLI_MODEL'])
    p.add_argument('--tokens', type=int, default=8, help=words['CLI_TOKENS'])
    p.add_argument('--cores', type=int, choices=(1, 4), default=0, help=words['CLI_CORES'])
    net = p.add_mutually_exclusive_group()
    if desktop:
        net.add_argument('--zunder', action='store_true', help=words['CLI_ZUNDER'])
    net.add_argument('--network', action='store_true', help=words['CLI_NETWORK'])
    net.add_argument('--mac-wifi', action='store_true', help=words['CLI_MAC_WIFI'])
    net.add_argument('--wifi-serial', type=Path, metavar=words['CLI_DEVICE'], help=words['CLI_WIFI_SERIAL'])
    p.add_argument('--tls-pin', action='append', default=[], metavar='HOST[:PORT]=' + words['CLI_FILE'],
                   help=words['CLI_TLS_PIN'])
    p.add_argument('--tls-host', help=words['CLI_TLS_HOST'])
    p.add_argument('--tls-cert', type=Path, metavar=words['CLI_FILE'], help=words['CLI_TLS_CERT'])
    group = p.add_mutually_exclusive_group()
    app_launch.options(group, words)
    group.add_argument('--import-file', type=Path, metavar=words['CLI_FILE'], help=words['CLI_IMPORT_FILE'])
    group.add_argument('--export-file', metavar=words['CLI_FILE'], help=words['CLI_EXPORT_FILE'])
    p.add_argument('--code-project', action='store_true', help=argparse.SUPPRESS)
    p.add_argument('--name', help=words['CLI_NAME'])
    p.add_argument('--to', type=Path, metavar=words['CLI_FILE'], help=words['CLI_TO'])
    if desktop:
        p.add_argument('--check', action='store_true', help=words['CLI_CHECK'])
    return p


def run(opts):
    if opts.monitor:
        opts.terminal = True
    try:
        status = start(opts)
        if status:
            raise SystemExit(status)
    except KeyboardInterrupt:
        raise SystemExit(130)
    except (OSError, EOFError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(f'LumaOS  {error}') from error


if __name__ == '__main__':
    run(options(terminal=True).parse_args())
