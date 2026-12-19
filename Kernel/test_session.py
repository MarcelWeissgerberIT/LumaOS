"""Echte Codex-Sitzung in QEMU mit temporärem Laufwerk und privater PTY.

Standardmäßig ohne Netz, echten Schlüssel, Projekt oder Host-Anmeldung.
--device-check startet getrennt die Geräteanmeldung ohne Bestätigung.
Kein Terminalmitschnitt, keine Ausgabe von Schlüsseln oder Anmeldecodes.
"""
import argparse
import contextlib
import fcntl
import io
import mmap
import os
from pathlib import Path
import pty
import re
import secrets
import select
import shutil
import struct
import subprocess
import tempfile
import termios
import threading
import time

import codex
import launch
from linux import fetch_codex
from linux.test_memory import linker


def require(condition, label):
    if not condition:
        raise RuntimeError(label)


def terminal_test(invoke, project=None):
    """Eingaben durch die PTY schicken. Keine Emulation von Gastantworten."""
    master, slave = pty.openpty()
    original = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 30, 100, 0, 0))
    done = threading.Event()
    passed = []
    device = project is None

    def driver():
        deadline = time.monotonic() + 150
        screen = bytearray()

        def wait_for(*markers):
            while time.monotonic() < deadline and not done.is_set():
                if select.select([master], [], [], 0.1)[0]:
                    screen.extend(os.read(master, 8192))
                    if len(screen) > 1024 * 1024:
                        return False
                    view = re.sub(rb'\x1b\[[0-9;:<=>?]*[ -/]*[@-~]', b'', screen)
                    if b'panicked' in view.lower() or b'failed to spawn thread' in view.lower():
                        passed.append('thread-error')
                        return False
                    if all(marker in view for marker in markers):
                        return True
            return False

        def send(data, pause=0.25):
            if not done.wait(pause):
                os.write(master, data)

        def type_command(word, description):
            # Die CLI unterscheidet schnelle Einfügungen von Tastenfolgen.
            # Erst bestätigen, wenn die Befehlsauswahl tatsächlich sichtbar ist.
            for c in word:
                send(bytes([c]), 0.18)
            if not wait_for(description):
                return False
            send(b'\r', 0.4)
            return True

        try:
            if device:
                if wait_for(b'https://auth.openai.com/codex/device') and b'error' not in screen.lower():
                    passed.append('device')
                return
            if not wait_for(b'OpenAI Codex', b'/project', b'Ask Codex', b'default'):
                return
            passed.append('startup')
            send(b'@probe', 2)
            if not wait_for(project.name.encode('ascii')):
                return
            require(b'probe_hidden.txt' not in screen, 'Nicht freigegebene Datei sichtbar')
            passed.append('project')
            print('CODEX PROJECT PASS | selected filename visible through @probe')
            send(b'\x1b')
            send(b'\x15', 0.9)
            done.wait(0.7)
            if not type_command(b'/status', b'current session'):
                return
            # Die CLI zeichnet die Werte in der Tabelle teilweise als Deltas.
            if not wait_for(b'Session status'):
                return
            passed.append('status')
            print('CODEX STATUS PASS | session panel opened by keyboard')
            send(b'\x1b', 0.6)
            send(b'\x15', 0.9)
            done.wait(0.7)
            if not type_command(b'/exit', b'exit Codex'):
                return
            if not wait_for(b'Shutting down'):
                return
            passed.append('exit')
            done.wait(20)
        finally:
            # Auch bei fehlenden Markern den Gast geordnet verwerfen.
            if not done.is_set():
                os.write(master, b'\x1d')
            screen.clear()

    thread = threading.Thread(target=driver, daemon=True)
    thread.start()
    try:
        args = ('device', '--online') if device else ('start', '--share', str(project))
        result = invoke(*args, terminal=lambda: codex.Console(slave, slave))
        # Darwin löscht das vorübergehende PENDIN beim ersten Poll nach ICANON.
        select.select([slave], [], [], 0)
        require(termios.tcgetattr(slave) == original, 'Terminalzustand nicht wiederhergestellt')
        if device:
            require(result == 130 and passed == ['device'], 'Kein bestätigter Geräte-URL-Empfang')
            print('CODEX DEVICE PASS | HTTPS prompt received, cancelled before approval')
        else:
            require(result == 0 and passed == ['startup', 'project', 'status', 'exit'],
                    f'Terminaltest abgebrochen, Status {result}, erreichte Schritte {passed}')
            print('CODEX TTY PASS | PTY, /project, @probe, /status, /exit 0, termios restored')
    finally:
        done.set()
        thread.join(3)
        os.close(master)
        os.close(slave)


def ordinary_probe(tmp):
    obj = tmp / 'probe.o'
    elf = tmp / 'isolation'
    src = Path(__file__).resolve().parent / 'linux' / 'session_probe.S'
    subprocess.run([os.environ.get('CLANG') or 'clang', '-target', 'aarch64-linux-gnu',
                    '-c', src, '-o', obj], check=True)
    subprocess.run([linker(), '-flavor', 'gnu', '-m', 'aarch64elf', '-static', '-z', 'norelro',
                    '-z', 'max-page-size=4096', '-z', 'separate-code', '-z', 'noexecstack',
                    '--no-dynamic-linker', '-e', '_start', obj, '-o', elf], check=True)
    return elf


def run(tmp, elf, device):
    disk = tmp / 'test.img'
    password = secrets.token_hex(18)
    with elf.open('rb') as source:
        fetch_codex.verify_elf(source)

    def cli(*args):
        opts = launch.options(True).parse_args([str(arg) for arg in args])
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            return launch.start(opts, disk, lambda _: password)

    def denied():
        raise RuntimeError('Unerwartete Schlüsselfrage')

    def invoke(*args, prompt=denied, terminal=codex.Console):
        opts = codex.options().parse_args(args)
        require(not opts.online or (device and opts.action == 'device'), 'Unerwartetes Netzwerk')
        return codex.start(opts, disk, lambda _: password, prompt, terminal)

    # Gleiches Format, gleicher Name, gleiche Größe. Eine geänderte Datei
    # muss bereits vor der Abfrage des Schlüssels abgewiesen werden.
    bad = tmp / 'changed'
    shutil.copyfile(elf, bad)
    with bad.open('r+b') as f:
        f.seek(-1, 2)
        last = f.read(1)[0]
        f.seek(-1, 2)
        f.write(bytes([last ^ 1]))
    cli('--install-app', bad, '--name', 'codex')
    try:
        invoke('login')
    except ValueError as exc:
        require('Sitzung abgelehnt' in str(exc), 'Falsche Ablehnung')
    else:
        raise RuntimeError('Veränderte Datei konnte eine Sitzung starten')
    print('CODEX IDENTITY PASS | altered ELF refused before key input')
    cli('--remove-app', 'codex')
    cli('--install-app', elf, '--name', 'codex')
    require(invoke('status') == 1, 'Unerwartete Anmeldung')
    if device:
        terminal_test(invoke)
        require(invoke('status') == 1, 'Abgebrochene Anmeldung gespeichert')
    value = 'sk-' + secrets.token_hex(32)
    require(invoke('login', prompt=lambda: value) == 0, 'Lokale Anmeldung')
    with disk.open('rb') as src, mmap.mmap(src.fileno(), 0, access=mmap.ACCESS_READ) as image:
        require(image.find(value.encode('ascii')) == -1, 'Schlüssel im Klartext gefunden')
    require(invoke('status') == 0, 'Anmeldung nach Neustart fehlt')
    cli('--install-app', ordinary_probe(tmp))
    code = cli('--run-app', 'isolation')
    require(code == 0, f'Isolationsprobe fehlgeschlagen, Status {code}')
    print('CODEX LOGIN PASS | synthetic stdin, no plaintext match, reboot, ordinary profile denied')
    path = tmp / 'probe_Luma.txt'
    path.write_text('Nur die Testdatei.\n')
    (tmp / 'probe_hidden.txt').write_text('Nicht freigegeben.\n')
    terminal_test(invoke, path)
    require(path.read_text() == 'Nur die Testdatei.\n', 'Projektdatei verändert')
    require(invoke('logout') == 0 and invoke('status') == 1, 'Abmeldung nach Neustart')
    print('CODEX LOGOUT PASS | no local identity after reboot')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path, nargs='?', default=fetch_codex.DEST)
    parser.add_argument('--device-check', action='store_true')
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-tty-') as name:
        run(Path(name).resolve(), options.elf, options.device_check)
