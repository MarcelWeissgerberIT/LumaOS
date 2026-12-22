"""QEMU-Prüfstand für den LumaOS-Desktop. Keine Bibliothek im Zielsystem.

Ein privater Arbeitsordner enthält das serielle Protokoll und kurzzeitig
den Bildschirmauszug. Nur QMP über anonyme Pipes steuert die virtuelle
Tastatur und die virtuellen Zeigegeräte. Alle Koordinaten sind Gastpixel.
"""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import select
import socket
import subprocess
import threading
import time


@contextmanager
def logged_console(path):
    # QEMU logs to a file AND writes to the connected console. If nobody
    # consumes that socket, its buffer fills and blocks guest UART writes.
    with socket.socket(socket.AF_UNIX) as channel:
        channel.connect(str(path))

        def drain():
            try:
                while channel.recv(65536):
                    pass
            except ConnectionError:
                pass  # The guest terminated.

        reader = threading.Thread(target=drain, daemon=True)
        reader.start()
        try:
            yield channel
        finally:
            try:
                channel.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass  # Already disconnected.
            reader.join(2)
            if reader.is_alive():
                raise RuntimeError('Console reader did not stop')


class Guest:
    WIDTH, HEIGHT = 1360, 768

    def __init__(self, args: list[str], tmp: Path):
        self.args = args + ['-serial', 'file:uart.log', '-qmp', 'stdio', '-display', 'none']
        self.tmp = tmp
        self.uart = tmp / 'uart.log'

    def __enter__(self):
        # Zwei Starts im selben Testverzeichnis dürfen keine alten Belege lesen.
        self.uart.unlink(missing_ok=True)
        self.uart.touch(exist_ok=False)
        self.pending = b''
        self.sequence = 0
        self.proc = subprocess.Popen(self.args, cwd=self.tmp, bufsize=0,
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        try:
            os.set_blocking(self.proc.stdin.fileno(), False)
            os.set_blocking(self.proc.stdout.fileno(), False)
            self._qmp('qmp_capabilities')
            return self
        except BaseException:
            self._close()
            raise

    def _close(self):
        if self.proc.poll() is None:
            self.proc.kill()
        self.proc.wait(timeout=5)
        self.proc.stdin.close()
        self.proc.stdout.close()

    def __exit__(self, kind, value, traceback):
        try:
            if self.proc.poll() is None:
                self._qmp('quit', timeout=5)
            if self.proc.wait(timeout=5):
                raise RuntimeError(f'QEMU endete mit Status {self.proc.returncode}.')
        except (ValueError, RuntimeError, OSError, subprocess.SubprocessError):
            if kind is None:
                raise
        finally:
            self._close()

    def _qmp(self, action, timeout=15, **arguments):
        self.sequence += 1
        request = {'execute': action, 'arguments': arguments, 'id': self.sequence}
        packet = json.dumps(request).encode() + b'\n'
        src, dst = self.proc.stdout.fileno(), self.proc.stdin.fileno()
        deadline = time.monotonic() + timeout
        # Eine gemeinsame Frist für das Senden und sämtliche Teilantworten.
        while time.monotonic() < deadline:
            if packet:
                if select.select([], [dst], [], max(0, deadline - time.monotonic()))[1]:
                    packet = packet[os.write(dst, packet):]
            elif b'\n' in self.pending:
                line, self.pending = self.pending.split(b'\n', 1)
                answer = json.loads(line)
                if answer.get('id') != self.sequence:
                    continue  # Begrüßung und asynchrone Ereignisse
                if 'error' in answer:
                    raise RuntimeError(f"QMP {action} meldet {answer['error']}")
                if 'return' not in answer:
                    raise RuntimeError(f'Ungültige Antwort auf {action}')
                return answer['return']
            elif select.select([src], [], [], max(0, deadline - time.monotonic()))[0]:
                data = os.read(src, 65536)
                if not data:
                    raise RuntimeError(f'QMP wurde während {action} geschlossen.')
                self.pending += data
                if len(self.pending) > 1024 * 1024:
                    raise RuntimeError('QMP-Antwort zu groß.')
        raise TimeoutError(f'Zeitüberschreitung bei QMP {action}.')

    def log(self) -> str:
        if self.uart.stat().st_size > 1024 * 1024:
            raise RuntimeError('Unerwartet umfangreiches Bootprotokoll.')
        return self.uart.read_text(encoding='utf-8', errors='replace')

    def wait(self, text: str, timeout=45):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            log = self.log()
            if text in log:
                return
            if self.proc.poll() is not None or any(
                    line.startswith(('FAIL ', 'FATAL ', 'BOOT ERROR')) for line in log.splitlines()):
                raise RuntimeError(f'Gastfehler vor {text!r}\n{log[-1000:]}')
            time.sleep(.02)
        raise TimeoutError(f'Keine Gastmeldung {text!r}\n{self.log()[-1000:]}')

    def _send(self, *events):
        self._qmp('input-send-event', events=list(events))
        time.sleep(.04)

    def _move(self, x, y):
        if not (0 <= x < self.WIDTH and 0 <= y < self.HEIGHT):
            raise ValueError(f'Außerhalb des Desktops ({x}, {y})')
        # Auf die Pixelmitte zielen, um Rundungsfehler an der Kante zu vermeiden.
        self._send(*({'type': 'abs', 'data': {'axis': axis, 'value': (2*p + 1)*16384 // size}}
                     for axis, p, size in [('x', x, self.WIDTH), ('y', y, self.HEIGHT)]))

    def _button(self, down):
        self._send({'type': 'btn', 'data': {'button': 'left', 'down': down}})

    def click(self, x: int, y: int):
        self._move(x, y)
        self._button(True)
        self._button(False)

    def relative_click(self, dx, dy):
        self._send(*({'type': 'rel', 'data': {'axis': axis, 'value': delta}}
                     for axis, delta in [('x', dx), ('y', dy)]))
        self._button(True)
        self._button(False)

    def drag(self, x, y, x2, y2):
        self._move(x, y)
        self._button(True)
        try:
            self._move((x + x2) // 2, (y + y2) // 2)
            self._move(x2, y2)
        finally:
            self._button(False)

    def key(self, qcode, mod=None):
        if mod:
            self.chord(mod, qcode)
        else:
            self.chord(qcode)

    def chord(self, *codes):
        # QMP send-key schedules a delayed release. The next input could
        # arrive while Ctrl or Shift is still held. Release in this batch.
        def event(code, down):
            return {'type': 'key', 'data': {'key': {'type': 'qcode', 'data': code}, 'down': down}}
        self._send(*(event(k, True) for k in codes), *(event(k, False) for k in reversed(codes)))

    def type(self, text: str):
        # QEMU benennt die physischen Tasten nach US-Belegung, der Gast nutzt QWERTZ.
        codes = {'y': 'z', 'z': 'y', ' ': 'spc', '\n': 'ret', ',': 'comma', '.': 'dot',
                 '-': 'slash', '+': 'bracket_right', '#': 'backslash'}
        shifted = {'?': 'minus', '!': '1', '/': '7', ':': 'dot', '_': 'slash', '=': '0',
                   '`': 'equal'}
        altgr = {'[': '8', ']': '9', '~': 'bracket_right'}
        for ch in text:
            if ch in altgr:
                self.key(altgr[ch], 'alt_r')
            elif ch in shifted:
                self.key(shifted[ch], 'shift')
            elif ch in codes or (ch.isascii() and ch.isalnum()):
                self.key(codes.get(ch.lower(), ch.lower()), 'shift' if ch.isupper() else None)
            else:
                raise ValueError(f'Zeichen {ch!r} ist nicht abgebildet.')

    def snap(self) -> bytes:
        path = self.tmp / 'guest-screen.ppm'
        path.touch(exist_ok=False)
        try:
            self._qmp('screendump', filename=path.name)
            return path.read_bytes()
        finally:
            path.unlink(missing_ok=True)
