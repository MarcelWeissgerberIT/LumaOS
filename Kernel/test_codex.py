"""Optionaler Offline-Test mit der unveränderten Codex CLI auf einem Wegwerfvolume.

Im Kernel-Ordner nach sh build.sh und python3 -B linux/fetch_codex.py
mit python3 -B test_codex.py starten. Alternativ einen lokalen ELF-Pfad angeben.
"""
import argparse
import contextlib
import io
from pathlib import Path
import secrets
import tempfile
from unittest.mock import patch

import app_launch
import launch
from linux import fetch_codex


EXPECTED = f'codex-cli {fetch_codex.VERSION}'
TIMEOUT = 240


def require(ok, label):
    if not ok:
        raise RuntimeError(label)


def run(tmp, elf):
    disk = tmp / 'test.img'
    password = secrets.token_hex(18)
    parser = launch.options(True)

    def cli(*args):
        opts = parser.parse_args([str(arg) for arg in args])
        require(not (opts.network or opts.mac_wifi or opts.wifi_serial), 'Netz im Test aktiviert')
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = launch.start(opts, disk, lambda _: password)
        return code, out.getvalue(), err.getvalue()

    def expect(args, expected):
        result = cli(*args)
        if result != expected:
            raise RuntimeError(f'Unerwartetes Ergebnis bei {args[0]} {result!r}')

    # Ein bestehendes kleines Laufwerk erst nach einem erfolgreichen Import ersetzen.
    note = tmp / 'vorher.txt'
    note.write_text('LumaFS vor der Erweiterung')
    cli('--import-file', note)
    require(disk.stat().st_size == launch.VAULT + launch.HEADER, 'Falsche Startgröße')
    old = disk.stat()
    bad = tmp / 'defekt'
    with bad.open('wb') as f:
        f.truncate(launch.MAX_FILE + 1)
    try:
        cli('--install-app', bad)
    except ValueError as exc:
        require(app_launch.REASONS[1] in str(exc), f'Falscher ELF-Fehler {exc}')
    else:
        raise RuntimeError('Defektes Paket akzeptiert')
    require(disk.stat().st_ino == old.st_ino and disk.stat().st_size == old.st_size
            and disk.stat().st_mtime_ns == old.st_mtime_ns, 'Altes Laufwerk verändert')
    cli('--install-app', elf, '--name', 'codex')
    require(disk.stat().st_size == launch.LARGE_VAULT + launch.HEADER, 'Falsche neue Größe')
    saved = tmp / 'danach.txt'
    cli('--export-file', note.name, '--to', saved)
    require(saved.read_bytes() == note.read_bytes(), 'Vorherige Datei verändert')
    print('CODEX UPGRADE PASS | rejected import preserved original, 256 to 512 MiB, previous text intact')
    copy = tmp / 'ausgabe.lx'
    cli('--export-file', 'Programme/codex.lx', '--to', copy)
    with copy.open('rb') as package:
        require(package.read(8) == b'LUMALX01', 'Unbekannter Paketkopf')
        package.seek(32)
        fetch_codex.verify_elf(package)
    print('CODEX BYTES PASS | SHA-256 after export', fetch_codex.ELF_SHA256)
    require(disk.is_file(), 'Nach Installation fehlt der Testdatenträger')
    expect(['--list-apps'], (0, 'codex\n', ''))
    print('CODEX INSTALL PASS | original ARM64 ELF, encrypted volume, restart', flush=True)
    status, stdout, stderr = cli('--run-app', 'codex', '--version')
    require((status, stdout) == (0, EXPECTED + '\n') and not stderr,
            f'Unerwartetes Codex-Ergebnis {status} {stdout!r} {stderr!r}')
    print(f'CODEX RUN PASS | cortex-a72 | {EXPECTED} | exit 0', flush=True)

    status, stdout, stderr = cli('--run-app', 'codex', '--help')
    require(status == 0 and not stderr and 'Usage: codex' in stdout and '--version' in stdout,
            'Hilfe lässt sich nicht ohne Fehler ausgeben.')
    print('CODEX HELP PASS | separate argument, usage and options, no stderr', flush=True)

    transcript = []

    def console(uart, terminal):
        require(terminal and '-netdev' not in uart.p.args, 'Konsole muss offline starten')
        uart.until(b'Apps > ', TIMEOUT)
        uart.send(b'codex --version\r')
        reply = uart.until(b'Apps > ', TIMEOUT)
        require(reply.endswith(b'| ' + EXPECTED.encode('ascii') + b'\r\nOK\r\nApps > '),
                f'Falsche Konsolenantwort {reply[-512:]!r}')
        transcript.append(reply.split(b'Apps > ')[0].decode('ascii').strip().replace('\r', ''))
        uart.send(b'ende\r')
        uart.until(b'APPS END\r\n', TIMEOUT)

    # launch.start verwendet launch.running und sendet selbst das Konsolenkürzel.
    # Nur die interaktive Tastatureingabe am Host wird durch den Test ersetzt.
    machine = launch.boot.machine

    def a53(*args, **kwargs):
        return machine(*args, cpu='cortex-a53', **kwargs)

    with patch.object(launch, 'relay', side_effect=console) as relay, patch.object(launch.boot, 'machine', a53):
        cli('--language', 'de', '--apps')
        relay.assert_called_once()
    print(transcript[0], flush=True)
    print('CODEX CONSOLE PASS | cortex-a53 | codex --version', flush=True)

    cli('--remove-app', 'codex')
    expect(['--list-apps'], (0, '', ''))
    try:
        cli('--run-app', 'codex', '--version')
    except ValueError as exc:
        require(app_launch.REASONS[261] in str(exc), f'Falscher Fehler nach Entfernen {exc}')
    else:
        raise RuntimeError('Start nach dem Entfernen wurde nicht abgewiesen.')
    print('CODEX REMOVE PASS | no stale launch')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path, nargs='?', default=fetch_codex.DEST)
    path = parser.parse_args().elf.absolute()
    if not path.is_file():
        parser.error('Erst python3 -B linux/fetch_codex.py ausführen oder einen ELF-Pfad angeben.')
    with path.open('rb') as source:
        fetch_codex.verify_elf(source)
    with tempfile.TemporaryDirectory(prefix='luma-codex-') as name:
        run(Path(name), path)


if __name__ == '__main__':
    main()
