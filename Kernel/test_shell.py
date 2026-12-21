"""Echte lsh-Sitzungen mit privater PTY, Wegwerf-LumaFS und Testdateien.

Nach sh build.sh im Kernel-Verzeichnis mit python3 -B test_shell.py starten.
Kein Netzwerk, keine Anmeldung, kein Mitschnitt der Terminaldaten.
"""
import contextlib
import fcntl
import io
import os
from pathlib import Path
import pty
import secrets
import select
import stat
import struct
import sys
import tempfile
import termios
import threading
import time
from unittest.mock import patch

import boot
import codex
import launch
from locales import compile as texts


SHELL = launch.ROOT / 'build' / 'linux' / 'lsh'
PROMPT = b'lsh /project $ '
DECISION = b'[ja/Nein/abbrechen] '
ORIGINAL = b'Unveraendert\n'


def require(ok, label):
    if not ok:
        raise RuntimeError(label)


@contextlib.contextmanager
def offline():
    machine = boot.machine

    def checked(*args, **kwargs):
        command = machine(*args, **kwargs)
        require('-netdev' not in command and '-nic' in command
                and command[command.index('-nic') + 1] == 'none', 'Netzwerkkarte im Shell-Test')
        return command

    with patch.object(boot, 'machine', checked):
        yield


class Dialog:
    def __init__(self, fd, done):
        self.fd = fd
        self.done = done
        self.pending = b''
        self.deadline = time.monotonic() + 90

    def wait(self, marker, stage):
        while marker not in self.pending:
            if time.monotonic() > self.deadline or len(self.pending) > 262144:
                raise RuntimeError('Zeit- oder Ausgabelimit bei ' + stage)
            if select.select([self.fd], [], [], 0.1)[0]:
                data = os.read(self.fd, 8192)
                require(data, 'PTY beim Test geschlossen')
                self.pending += data
            elif self.done.is_set():
                raise RuntimeError('Sitzung vorzeitig beendet bei ' + stage)
        content, _, self.pending = self.pending.partition(marker)
        return content

    def send(self, data):
        require(os.write(self.fd, data) == len(data), 'Unvollständige PTY-Eingabe')

    def command(self, data, expected):
        self.send(data + b'\r')
        reply = self.wait(PROMPT, 'Befehl')
        require(b'\x1b' not in reply, 'Terminalsteuerung durch Eingabe')
        # Nur die Antwort nach dem Eingabeecho darf den Test erfüllen.
        echo, newline, body = reply.replace(b'\r\n', b'\n').partition(b'\n')
        require(newline and expected in body, 'Falsche Shell-Antwort bei ' + data.split()[0].decode('ascii'))
        return body


def session(tmp, password, case):
    path = tmp / 'notiz.txt'
    other = tmp / 'zweite.txt'
    shared = tmp / 'eingang.txt'
    hidden = tmp / 'unsichtbar.txt'
    for f in (path, other, shared, hidden):
        f.write_bytes(ORIGINAL)
        f.chmod(0o640)
    language = case if case in ('zh', 'fr', 'it', 'fi') else 'en' if case == 'interrupt' else 'de'
    opts = codex.options().parse_args(['shell', '--language', language, '--share', str(shared),
                                       '--write', str(path), '--write', str(other)])
    require(not opts.online, 'Online-Start gesperrt')
    disk = tmp / 'test.img'
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 30, 100, 0, 0))
    before = termios.tcgetattr(slave)
    done = threading.Event()
    outcome = []

    def never():
        raise RuntimeError('Unerwartete Anmeldung')

    def run():
        try:
            outcome.append(codex.start(opts, disk=disk, password=lambda _: password, prompt=never))
        except Exception as exc:
            outcome.append(exc)
        finally:
            done.set()

    def drive(dialog):
        welcome = dialog.wait(PROMPT, 'Start')
        words = texts.catalog(texts.ROOT / language / 'shell.json')
        require(words['WELCOME'].strip() in welcome, 'Shell locale ' + language)
        if case == language:
            dialog.command(b'help', words['HELP'].splitlines()[0])
            dialog.command(b'cat ../hidden', words['INVALID_FILENAME'].strip())
            dialog.send(b'exit\r')
            return ORIGINAL
        if language == 'en':
            dialog.command(b'help', b'Show the working directory')
            dialog.command(b'write eingang.txt denied', b'write access denied')
            dialog.command(b'cat ../unsichtbar.txt', b'invalid file name')
        if case == 'review':
            dialog.command(b'pwd', b'/project\n')
            names = dialog.command(b'ls', b'eingang.txt\n')
            require(set(names.splitlines()) == {b'eingang.txt', b'notiz.txt', b'zweite.txt'},
                    'Freigaben im Gast unvollständig oder zu weit')
            dialog.command(b'cat eingang.txt', ORIGINAL)
            dialog.command(b'write eingang.txt verweigert', b'keine Schreibfreigabe')
            dialog.command(b'cat eingang.txt', ORIGINAL)
            dialog.command(b'cat unsichtbar.txt', b'Datei fehlt')
            dialog.command(b'cat ../unsichtbar.txt', b'ungueltiger Dateiname')
            dialog.command(b'write neu.txt verboten', b'Datei fehlt')
            dialog.command(b'write notiz.txt \x1b[2J', b'ungueltige Zeile')
            dialog.command(b'write notiz.txt ' + b'x' * 1025, b'ungueltige Zeile')
            dialog.command(b'cat notiz.txt', ORIGINAL)
        dialog.command(b'write notiz.txt Erste Zeile', b'OK\n')
        dialog.command('append notiz.txt "Grüße aus LumaOS"'.encode(), b'OK\n')
        dialog.command(b'echo Ende >> notiz.txt', b'OK\n')
        expected = 'Erste Zeile\nGrüße aus LumaOS\nEnde\n'.encode()
        dialog.command(b'cat notiz.txt', expected)
        dialog.command(b'echo anderes > zweite.txt', b'OK\n')
        require(path.read_bytes() == other.read_bytes() == ORIGINAL, 'Vorzeitige Übernahme')
        if case == 'interrupt':
            dialog.send(b'\x1d')
            return ORIGINAL

        dialog.send(b'exit\r')
        first = dialog.wait(DECISION, 'erste Prüfung')
        require(b'notiz.txt' in first and b'-Unveraendert' in first and b'+Erste Zeile' in first,
                'Erste Änderung ohne vollständigen Diff')
        dialog.send(b'ja\n')
        second = dialog.wait(DECISION, 'zweite Prüfung')
        require(b'zweite.txt' in second and b'+anderes' in second, 'Zweite Änderung ohne Diff')
        require(path.read_bytes() == other.read_bytes() == ORIGINAL, 'Übernahme vor Ende der Prüfung')
        if case == 'conflict':
            path.write_bytes(b'Neuer Hostinhalt\n')
            dialog.send(b'ja\n')
            return b'Neuer Hostinhalt\n'
        dialog.send(b'nein\n' if case == 'review' else b'abbrechen\n')
        count = b'1' if case == 'review' else b'0'
        dialog.wait('Übernommene Dateien  '.encode() + count, 'Abschluss')
        return expected if case == 'review' else ORIGINAL

    # Beide Standardströme beziehen sich auf dieselbe private PTY. Damit
    # laufen auch tcflush und die Freigabeabfrage von Changes.review echt.
    try:
        with os.fdopen(os.dup(slave), 'r', encoding='utf-8') as src, \
                os.fdopen(os.dup(slave), 'w', buffering=1, encoding='utf-8') as dst, \
                patch.object(sys, 'stdin', src), contextlib.redirect_stdout(dst), \
                contextlib.redirect_stderr(io.StringIO()):
            worker = threading.Thread(target=run, daemon=True)
            worker.start()
            try:
                wanted = drive(Dialog(master, done))
                require(done.wait(15), 'Shell nicht beendet')
            finally:
                if not done.is_set():
                    os.write(master, b'\x1dabbrechen\n')
                worker.join(5)
        require(len(outcome) == 1, 'Kein Ergebnis der Shell')
        result = outcome[0]
        if case == 'conflict':
            require(isinstance(result, ValueError) and 'geändert' in str(result),
                    'Konflikt mit paralleler Änderung nicht erkannt')
        else:
            require(result == (130 if case == 'interrupt' else 0), 'Unerwarteter Shell-Status')
        # Darwin löscht PENDIN beim ersten Poll nach dem Wechsel zu ICANON.
        select.select([slave], [], [], 0)
        require(termios.tcgetattr(slave) == before, 'Terminal nicht wiederhergestellt')
        require(path.read_bytes() == wanted and stat.S_IMODE(path.stat().st_mode) == 0o640,
                'Falscher Inhalt oder geänderte Rechte')
        require(all(p.read_bytes() == ORIGINAL for p in (shared, hidden, other)),
                'Nicht genehmigte Datei verändert')
        require(not (tmp / 'neu.txt').exists(), 'Neue Datei angelegt')
        require(not list(tmp.glob('.luma-*')), 'Temporäre Datei übrig')
    finally:
        os.close(master)
        os.close(slave)


def main():
    require(launch.KERNEL.is_file() and SHELL.is_file(), 'Zuerst sh build.sh ausführen.')
    with tempfile.TemporaryDirectory(prefix='luma-shell-') as name, offline():
        tmp = Path(name).resolve()
        password = secrets.token_hex(18)
        install = launch.options(True).parse_args(['--install-app', str(SHELL)])
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            launch.start(install, tmp / 'test.img', lambda _: password)
        for case in ('review', 'cancel', 'conflict', 'interrupt', 'zh', 'fr', 'it', 'fi'):
            session(tmp, password, case)
            print('LSH PASS | offline | PTY | ' + case, flush=True)


if __name__ == '__main__':
    main()
