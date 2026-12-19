#!/usr/bin/env python3
"""LumaOS · Lokale Shell und originale Codex CLI. Standardmäßig offline."""
import argparse
import contextlib
import getpass
import os
from pathlib import Path
import re
import select
import struct
import sys
import tempfile
import time
import warnings

import app_launch
import boot
import codex_project
from codex_results import QUERY, Results, request
from codex_terminal import Console
import launch


AGENT = 'codex exec --ephemeral --skip-git-repo-check -s read-only -o /tmp/answer -'
COMMANDS = {
    'agent': (9, AGENT),
    'start': (1, 'codex --no-daemon'),
    'login': (2, 'codex login --with-api-key'),
    'status': (3, 'codex login status'),
    'logout': (4, 'codex logout'),
    'device': (5, 'codex login --device-auth'),
    'shell': (6, 'lsh'),
    'ask': (7, QUERY),
    'edit': (7, QUERY),
}
HEADER = struct.Struct('<8Q')
MAGIC = 0x4c554d41434c4931


def options():
    p = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    p.add_argument('action', nargs='?', choices=COMMANDS, default='start',
                   help='start öffnet Codex, shell startet lsh offline. device startet die Geräteanmeldung. '
                        'login liest einen API-Schlüssel verdeckt. status und logout arbeiten lokal. '
                        'ask stellt eine Frage, edit fragt nach Änderungen und agent bietet Codex die Projektshell an.')
    p.add_argument('--online', action='store_true',
                   help='Für start, ask, edit, agent oder device die OpenAI-Verbindung zulassen. Eingaben und freigegebene Inhalte können an OpenAI gehen.')
    p.add_argument('--share', action='append', metavar='DATEI', default=[],
                   help='Textdatei zum Lesen freigeben. Bei ask und edit geht der ganze Text an OpenAI.')
    p.add_argument('--write', action='append', metavar='DATEI', default=[],
                   help='Für shell, agent und edit Änderungsvorschläge erlauben. Bei --project relativ zum Projekt.')
    p.add_argument('--project', metavar='ORDNER',
                   help='Für shell oder agent den Projektbaum nach Vorschau freigeben.')
    p.add_argument('--git', action='store_true',
                   help='Mit --project auch Git-Status, Branch, Commit-IDs und Indextexte zulassen.')
    return p


def key_input():
    # Den unsicheren Fallback von getpass mit sichtbarer Eingabe verhindern.
    with warnings.catch_warnings():
        warnings.simplefilter('error', getpass.GetPassWarning)
        return getpass.getpass('OpenAI API-Schlüssel  ')


def send_key(uart, prompt):
    data = prompt()
    if not isinstance(data, str) or not re.fullmatch('[!-~]{8,1024}', data):
        raise ValueError('Ungültige Schlüssellänge oder ungültige Zeichen.')
    key = bytearray(data, 'ascii')
    del data
    try:
        uart.send(struct.pack('<H', len(key)))
        uart.send(key)
    finally:
        key[:] = b'\0' * len(key)


def certificate_bundle():
    # Nur die öffentlichen Vertrauensanker des Systems. Keine Clientzertifikate.
    for path in (Path('/etc/ssl/certs/ca-certificates.crt'), Path('/etc/ssl/cert.pem')):
        if path.is_file():
            with path.open('rb') as src:
                data = src.read(524289)
            if (len(data) <= 524288 and b'-----BEGIN CERTIFICATE-----' in data
                    and b'PRIVATE KEY' not in data):
                return data
    raise ValueError('Kein geeignetes System-CA-Bündel vorhanden. Online-Start abgebrochen.')


def exchange(uart, action, console, prompt, results=None, tools=None):
    """Eingaben nur zwischen Freigabe und Exit. Keine Ausgabe fremder Bootzeilen."""
    ready = False
    asked = False
    stop = time.monotonic() + 180
    while True:
        seconds = stop - time.monotonic()
        if seconds <= 0:
            raise TimeoutError('Zeitlimit der Sitzung erreicht.')
        if b'\n' not in uart.pending:
            inputs = [uart.p.stdout]
            if ready and console:
                inputs.append(console.input)
            readers = select.select(inputs, [], [], seconds)[0]
            if ready and console and console.input in readers:
                data = os.read(console.input, 512)
                if not data or b'\x1d' in data:
                    return 130
                uart.send(data)
            if uart.p.stdout not in readers:
                continue
        line = uart.until(b'\n', seconds)[:-1].removesuffix(b'\r')
        if b'\r' in line:
            raise ValueError('Ungültiger Zeilenabschluss der seriellen Konsole.')
        if line == b'CODEX SIGNIN':
            raise ValueError('Keine Anmeldung. Bitte zuerst device --online oder login verwenden.')
        if line == b'CODEX PROMPT':
            if ready or results is None or action not in ('ask', 'edit', 'agent'):
                raise ValueError('Unerwartete Frageanforderung.')
            results.send(uart)
        elif line.startswith(b'LUMA MCP'):
            if not ready or action != 'agent' or tools is None:
                raise ValueError('Unerwarteter Werkzeugaufruf.')
            tools.exchange(line, uart)
        elif line.startswith(b'LUMA RESULT'):
            if not ready or results is None:
                raise ValueError('Unerwartete Rückgabe.')
            results.accept(line)
        elif line == b'CODEX KEY':
            if action != 'login' or asked or ready:
                raise ValueError('Unerwartete Anmeldeanforderung.')
            asked = True
            send_key(uart, prompt)
            stop = time.monotonic() + 180
        elif line == b'CODEX READY':
            if ready or (action == 'login' and not asked):
                raise ValueError('Ungültige Sitzungsfreigabe.')
            ready = True
            stop = time.monotonic() + 930
        elif line.startswith(b'TTY '):
            if not ready or not console or not re.fullmatch(rb'(?:[0-9a-f]{2}){1,1024}', line[4:]):
                raise ValueError('Ungültige Terminalausgabe.')
            console.write(bytes.fromhex(line[4:].decode('ascii')), uart)
        elif line.startswith(b'APP STATUS '):
            if not re.fullmatch(rb'APP STATUS 0x[0-9a-f]{1,16}', line):
                raise ValueError('Ungültige Statusmeldung.')
            status = int(line.split()[-1], 16)
            if status == 266:
                raise ValueError('Keine Daten vom Anmelde- oder Modelldienst empfangen.')
            if status == 265:
                raise ValueError('Keine vollständige Modellantwort erhalten.')
            if status == 263:
                raise ValueError('Sitzung abgelehnt. Codex-Version, Daten und Startparameter prüfen.')
            if status > 255 or not ready:
                raise ValueError(app_launch.REASONS.get(status, 'Keine Freigabe durch den Kernel.'))
            return status


def start(opts, disk=launch.DISK, password=launch.ask, prompt=key_input, terminal=Console,
          question=input, display=print):
    action = opts.action
    if action == 'agent' or opts.project is not None or opts.git:
        from codex_workspace import project_session
        return project_session(opts, disk, password, question, display, run_guest, COMMANDS['agent'])
    if opts.online and action not in ('start', 'device', 'ask', 'edit'):
        raise ValueError('Für diese Aktion bleibt der Netzwerkzugriff gesperrt.')
    if action == 'device' and not opts.online:
        raise ValueError('Für die Geräteanmeldung bitte device --online verwenden.')
    if action in ('ask', 'edit') and not opts.online:
        raise ValueError('Für Modellanfragen ist --online erforderlich.')
    if opts.share and action not in ('start', 'shell', 'ask', 'edit'):
        raise ValueError('Diese Aktion erlaubt keine Projektfreigaben.')
    if opts.write and action not in ('shell', 'edit'):
        raise ValueError('Schreibfreigaben sind für shell und edit verfügbar.')
    if action == 'edit' and not opts.write:
        raise ValueError('Für edit mindestens eine Zieldatei mit --write freigeben.')
    if not disk.exists():
        if action == 'shell':
            raise ValueError('Bitte zuerst die Shell mit launch.py --install-app build/linux/lsh installieren.')
        raise ValueError('Bitte zuerst die originale CLI in LumaFS installieren.')
    mode, command = COMMANDS[action]
    screen = terminal() if action in ('start', 'device', 'shell') else None
    cols, rows = screen.size() if screen else (100, 30)
    changes = None
    if opts.write:
        from codex_changes import Changes
        changes = Changes(opts.share, opts.write)
    files = changes.snapshot if changes else codex_project.snapshot(opts.share)
    mask = changes.mask if changes else 0
    query = None
    if action in ('ask', 'edit'):
        query = request(question('Änderungswunsch  ' if mask else 'Frage  '), files, mask)
        # Die Momentaufnahmen sind in der Anfrage. Der Modellprozess erhält
        # keine beschreibbaren Dateien, auch nicht im Gast.
        files = b''
    results = Results(action, changes, query)
    status = run_guest(disk, password, mode, action, command, opts.online, results, screen,
                       prompt, cols, rows, files, mask, len(opts.share) + len(opts.write) if not query else 0)
    if status == 0:
        results.finish(display)
    return status


def run_guest(disk, password, mode, action, command, online, results, screen=None,
              prompt=None, cols=100, rows=30, files=b'', mask=0, count=0, tools=None):
    ca = certificate_bundle() if online else b''
    with tempfile.TemporaryDirectory(prefix='luma-cli-') as name, launch.volume(disk, password) as volume:
        actual, key, new, _ = volume
        if new:
            raise ValueError('Codex ist noch nicht installiert.')
        tmp = Path(name)
        args = boot.machine(tmp=tmp, network=online) + ['-display', 'none']
        args += app_launch.request(tmp, 'start ' + command)
        metadata = HEADER.pack(MAGIC, mode, online, int(time.time()), cols, rows,
                               count, len(ca))
        if mask and mode == 6:
            args += boot.flag(0xcd800090, mask)
        for addr, label, content in ((0xcd800000, 'session', metadata), (0xcd900000, 'project', files),
                                     (0xcdc00000, 'ca', ca)):
            if content:
                with (tmp / label).open('xb') as f:
                    os.fchmod(f.fileno(), 0o600)
                    f.write(content)
                args += boot.blob(addr, tmp / label)
        with app_launch.diagnostics(tmp) as log, launch.running(args + launch.drive(actual), tmp, key, stderr=log) as uart:
            (tmp / 'project').unlink(missing_ok=True)
            with screen if screen else contextlib.nullcontext():
                return exchange(uart, action, screen, prompt, results, tools)


def main():
    opts = options().parse_args()
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        raise ValueError('Bitte ein interaktives Terminal verwenden.')
    if opts.online:
        print('Online · Eingaben und freigegebene Inhalte können an OpenAI übertragen werden.')
    if opts.action in ('ask', 'edit', 'agent'):
        print('Die Anfrage kann Kontingent verbrauchen oder Kosten verursachen.')
        if opts.action != "agent" and (opts.share or opts.write):
            print('Vollständige Texte für die Anfrage')
            for path in opts.share + opts.write:
                print('  ' + ascii(path))
    if opts.write:
        print('Nur bestätigte Dateien werden ersetzt. Besondere ACLs und erweiterte Attribute '
              'können dabei verloren gehen.')
    if opts.action in ('start', 'device', 'shell') and opts.project is None:
        print('Zum Abbrechen Strg+] drücken. Die Sitzung dauert höchstens 15 Minuten.')
    code = start(opts)
    if code == 0:
        messages = {'login': 'API-Schlüssel in LumaFS gespeichert. Der Dienst prüft ihn bei der ersten Anfrage.',
                    'device': 'Geräteanmeldung in LumaFS gespeichert.',
                    'status': 'Codex erkennt eine lokale Anmeldung.',
                    'logout': 'Lokale Anmeldung entfernt.'}
        if opts.action in messages:
            print(messages[opts.action])
    elif code == 1 and opts.action == 'status':
        print('Keine Anmeldung erkannt. Bei Bedarf mit login oder device --online anmelden.')
    elif code == 130:
        print('Sitzung abgebrochen.')
    elif code == 131 and opts.action == 'agent':
        pass  # Antwort ohne ausgeführtes Werkzeug bereits angezeigt.
    elif code and opts.action in ('ask', 'edit', 'agent'):
        print(f'Keine Modellantwort (Status {code}). Anmeldung, Kontingent und Verbindung prüfen. '
              'Keine Änderungen übernommen.', file=sys.stderr)
    elif code:
        print(f'Programm mit Status {code} beendet. Keine Änderungen übernommen.', file=sys.stderr)
    return code


if __name__ == '__main__':
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
    except (OSError, EOFError, RuntimeError, ValueError, getpass.GetPassWarning) as exc:
        sys.exit(str(exc) or 'Eingabe konnte nicht sicher gelesen werden.')
