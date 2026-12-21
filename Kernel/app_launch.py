"""Offline-Steuerung des LumaOS-Programmladers. Keine Ausführung auf dem Host."""
import argparse
import contextlib
import os
from pathlib import Path
import re
import stat
import struct
import sys
import tempfile

import boot

MAX_ELF = 384 << 20
REASONS = {
    1: 'Keine ELF-Datei.',
    2: 'Nur ELF64 Little Endian für AArch64 mit System-V- oder Linux-ABI.',
    3: 'Positionsunabhängige Programme (PIE) werden noch nicht geladen.',
    4: 'Dynamischer Linker oder dynamische Segmente werden noch nicht unterstützt.',
    5: 'Abbild, Adressbereich oder Ladeumfang außerhalb der Grenzen.',
    6: 'Ungültige ELF-Struktur oder Ausrichtung.',
    7: 'Unzulässige Seitenrechte.',
    8: 'Überlappende Speicherseiten.',
    9: 'Ungültiger Programmeinstieg.',
    10: 'Nicht unterstützter ELF-Typ oder Segmenttyp.',
    256: 'Name oder Argumente ungültig.',
    257: 'Zu wenig Speicher für den Start.',
    258: 'Das Zeitlimit des Prozesses wurde erreicht.',
    259: 'Der Prozess wurde nach einer Ausnahme beendet.',
    260: 'Der Prozess wurde vom Kernel gestoppt.',
    261: 'App nicht installiert.',
    262: 'Laufwerksfehler oder zu wenig freier Speicher.',
    263: 'Ungültiges App-Paket.',
    264: 'Dieser App-Name ist bereits belegt.',
}


def options(group, words=None):
    if words is None:
        from locales import selection
        words = selection.messages('en')
    group.add_argument('--install-app', type=Path, metavar='ELF', help=words['CLI_INSTALL_APP'])
    group.add_argument('--apps', action='store_true', help=words['CLI_APPS'])
    group.add_argument('--list-apps', action='store_true', help=words['CLI_LIST_APPS'])
    group.add_argument('--remove-app', metavar='NAME', help=words['CLI_REMOVE_APP'])
    group.add_argument('--run-app', metavar=words['CLI_WORD'], nargs=argparse.REMAINDER,
                       help=words['CLI_RUN_APP'])


def identifier(label):
    if not re.fullmatch('[a-z][a-z0-9_-]{0,11}', label):
        raise ValueError('App-Name mit 1 bis 12 Zeichen aus a-z, 0-9, _ oder - und einem Kleinbuchstaben am Anfang.')
    return label


def command(opts):
    if opts.list_apps:
        return 'liste'
    if opts.remove_app is not None:
        return 'entfernen ' + identifier(opts.remove_app)
    if opts.run_app is not None:
        if not opts.run_app:
            raise ValueError('Nach --run-app den Namen und optional Argumente angeben.')
        identifier(opts.run_app[0])
        if any(not arg or not all(33 <= ord(c) <= 126 for c in arg) for arg in opts.run_app):
            raise ValueError('Für diese Laufzeit nur einzelne druckbare ASCII-Wörter verwenden.')
        args = ' '.join(opts.run_app)
        if len(args) > 127:
            raise ValueError('App-Name und Argumente zusammen höchstens 127 Zeichen.')
        return 'start ' + args
    return None


def request(tmp, cmd):
    path = tmp / 'app.cmd'
    path.write_bytes(struct.pack('<QQ', 0x4c554d4141505031, len(cmd)) + cmd.encode('ascii'))
    return boot.blob(0xc300f000, path)


@contextlib.contextmanager
def diagnostics(tmp):
    """Beim Einzelaufruf soll nur die App auf den Fehlerkanal schreiben.

    QEMU meldet auch das reguläre Beenden durch boot.stop auf stderr.
    Nur diese eine Meldung des eigenen Prozesses ausfiltern.
    """
    expected = f': terminating on signal 15 from pid {os.getpid()} '.encode('ascii')
    with tempfile.TemporaryFile(dir=tmp) as log:
        try:
            yield log
        finally:
            log.seek(0)
            for line in log:
                if expected not in line:
                    sys.stderr.write(line.decode('utf-8', 'replace'))


def install(tmp, source, label):
    # Die VM sieht genau die geprüfte Eingabelänge. Kein Nachladen über
    # einen wechselnden Hostpfad während der Gast noch startet.
    name = identifier(source.name if label is None else label).encode('ascii')
    if not stat.S_ISREG(source.stat().st_mode):
        raise ValueError('Nur eine reguläre ELF-Datei ist zulässig.')
    image = tmp / 'input.elf'
    size = 0
    with source.open('rb') as src, image.open('xb') as dst:
        while size <= MAX_ELF:
            block = src.read(1 << 20)
            if not block:
                break
            size += len(block)
            dst.write(block)
    if not 64 <= size <= MAX_ELF:
        raise ValueError('ELF-Dateien müssen zwischen 64 Bytes und 384 MiB groß sein.')
    req = tmp / 'request.raw'
    req.write_bytes(struct.pack('<QQQ', 3, len(name), size) + name)
    return boot.blob(0xe0000020, image) + boot.blob(0xc300e000, req)


def check_install(uart):
    uart.until(b'APP INSTALL ', 240)
    code = int(uart.until(b'\r\n'), 16)
    if code:
        raise ValueError(REASONS.get(code, 'Installation abgelehnt.'))


def result(uart):
    uart.until(b'APP DATA ', 240)
    data = uart.until(b'\r\n')[:-2]
    uart.until(b'APP STATUS ')
    status = int(uart.until(b'\r\n'), 16)
    if len(data) > 3 * 16384 or len(data) % 3:
        raise ValueError('Fehler in der Programmausgabe.')
    # Programmausgabe ist kein Steuerprotokoll. Kein ESC oder fremder
    # Steuerbefehl darf die Darstellung des Hostterminals ändern.
    def display(fd, raw):
        # Escape malformed bytes, terminal controls and direction overrides.
        text = raw.decode('utf-8', 'surrogateescape')
        target = sys.stdout if fd == 49 else sys.stderr
        for char in text:
            if char in '\t\n' or char.isprintable():
                target.write(char)
            else:
                for byte in char.encode('utf-8', 'surrogateescape'):
                    target.write(f'\\x{byte:02x}')

    channel = None
    raw = bytearray()
    for i in range(0, len(data), 3):
        fd = data[i]
        if fd not in (49, 50):
            raise ValueError('Unbekannter Ausgabekanal.')
        if channel != fd and raw:
            display(channel, raw)
            raw.clear()
        channel = fd
        raw.append(int(data[i+1:i+3], 16))
    if raw:
        display(channel, raw)
    if status > 255:
        raise ValueError(REASONS.get(status, 'Programmaufruf nicht möglich.'))
    return status
