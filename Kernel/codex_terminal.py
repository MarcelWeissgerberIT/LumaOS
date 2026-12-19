"""Private Terminalansicht für die interaktive LumaOS-Sitzung.

Nur bereits dekodierte TTY-Nutzdaten. Keine Gastabfragen an das echte
Terminal. Zu Position und Geräteklasse antwortet die lokale Ansicht.
"""
import codecs
import os
import re
import signal
import sys
import termios
import threading
import tty
import unicodedata


CSI = '\x1b['
ENTER = b'\x1b[?1049h\x1b[0m\x1b[2J\x1b[H'
LEAVE = b'\x1b[0m\x1b[r\x1b[?7h\x1b[?25h\x1b[?2004l\x1b[?1049l'
STRINGS = '\x90\x98\x9d\x9e\x9f'  # DCS, SOS, OSC, PM, APC


def _abort(number, _frame):
    raise SystemExit(128 + number)


class Console:
    def __init__(self, input_fd=None, output_fd=None):
        self.input = sys.stdin.fileno() if input_fd is None else input_fd
        self.output = sys.stdout.fileno() if output_fd is None else output_fd
        self.saved = None
        self.handlers = {}

    def size(self):
        try:
            cols, rows = os.get_terminal_size(self.output)
        except OSError:
            cols, rows = 0, 0
        # Identisch zur Startgröße der virtuellen Konsole in linux/tty.rs.
        return (cols if 20 <= cols <= 512 else 100,
                rows if 5 <= rows <= 256 else 30)

    def _output(self, payload):
        while payload:
            n = os.write(self.output, payload)
            if n <= 0:
                raise OSError('Terminal antwortet nicht.')
            payload = payload[n:]

    def __enter__(self):
        if self.saved is not None or not os.isatty(self.input) or not os.isatty(self.output):
            raise ValueError('Codex benötigt ein interaktives Terminal.')
        self.cols, self.rows = self.size()
        self.x, self.y = 1, 1
        self.top, self.bottom = 1, self.rows
        self.wrap, self.pending = True, False
        self.state, self.args = 'text', ''
        # Bei rohen 8-Bit-C1-Bytes denselben Filter wie bei UTF-8-C1 verwenden.
        self.decoder = codecs.getincrementaldecoder('utf-8')('surrogateescape')
        sys.stdout.flush()
        self.saved = termios.tcgetattr(self.input)
        try:
            if threading.current_thread() is threading.main_thread():
                for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT):
                    self.handlers[sig] = signal.signal(sig, _abort)
            termios.tcflush(self.input, termios.TCIFLUSH)
            tty.setraw(self.input, termios.TCSANOW)
            self._output(ENTER)
        except BaseException:
            self.__exit__(*sys.exc_info())
            raise
        return self

    def __exit__(self, kind, value, traceback):
        try:
            try:
                self._output(LEAVE)
            finally:
                # Bereits getippte Bytes nicht an die nachfolgende Shell geben.
                # TCSAFLUSH wartet auf jede ausstehende Ausgabe und könnte
                # bei einer blockierten PTY den Rohmodus hängen lassen.
                try:
                    termios.tcflush(self.input, termios.TCIFLUSH)
                finally:
                    termios.tcsetattr(self.input, termios.TCSANOW, self.saved)
        finally:
            self.saved = None
            for sig, old in self.handlers.items():
                signal.signal(sig, old)
            self.handlers.clear()

    def _line(self):
        if self.y != self.bottom:
            self.y = min(self.y + 1, self.rows)
        self.pending = False

    def _text(self, ch):
        if ch == '\r':
            self.x, self.pending = 1, False
        elif ch == '\n':
            self._line()
        elif ch == '\b':
            self.x, self.pending = max(1, self.x - 1), False
        elif ch == '\t':
            self.x, self.pending = min(self.cols, ((self.x - 1) // 8 + 1) * 8 + 1), False
        elif ch < ' ' or '\x7f' <= ch <= '\x9f':
            return ''
        elif unicodedata.category(ch) not in ('Mn', 'Me', 'Cf'):
            width = 2 if unicodedata.east_asian_width(ch) in ('W', 'F') else 1
            if self.wrap and (self.pending or self.x + width - 1 > self.cols):
                self._line()
                self.x = 1
            self.pending = self.x + width > self.cols
            self.x = min(self.cols, self.x + width)
        return ch

    def _csi(self, final, uart):
        a = self.args
        cmd = a + final
        # Keine Tastatur-Erweiterungen annoncieren. Auf die übliche Kombination
        # ?u + c antwortet nur die synthetische VT-Gerätekennung.
        reply = None
        if cmd in ('6n', '?6n'):
            prefix = '?' if a.startswith('?') else ''
            reply = f'{prefix}{self.y};{self.x}R'
        elif cmd == '5n':
            reply = '0n'
        elif cmd in ('c', '0c'):
            reply = '?1;2c'
        elif cmd in ('>c', '>0c'):
            reply = '>0;0;0c'
        elif cmd == '18t':
            reply = f'8;{self.rows};{self.cols}t'
        if reply is not None:
            uart.send((CSI + reply).encode('ascii'))
            return ''
        if cmd in ('?25h', '?25l', '?2004h', '?2004l', '?7h', '?7l'):
            if a == '?7':
                self.wrap, self.pending = final == 'h', False
            return CSI + cmd
        if final == 'm' and re.fullmatch(r'[0-9]{0,3}(?:[;:][0-9]{0,3}){0,31}', a):
            return CSI + cmd
        if not re.fullmatch(r'[0-9]{0,4}(?:;[0-9]{0,4})?', a):
            return ''
        if ';' in a and final not in 'Hfr':
            return ''
        one, _, two = a.partition(';')
        n = int(one or 0) or 1
        if final in 'JK':
            return CSI + cmd if a in ('', '0', '1', '2') else ''
        if final in 'Hf':
            self.y = min(n, self.rows)
            self.x = min(int(two or 0) or 1, self.cols)
        elif final == 'r':
            end = int(two or 0) or self.rows
            if not 1 <= n < end <= self.rows:
                return ''
            self.top, self.bottom = n, end
            self.x, self.y = 1, 1
        elif n > max(self.rows, self.cols):
            return ''
        elif final in 'ABEF':
            self.y = max(1, min(self.rows, self.y + (-n if final in 'AF' else n)))
            if final in 'EF':
                self.x = 1
        elif final in 'CD':
            self.x = max(1, min(self.cols, self.x + (n if final == 'C' else -n)))
        elif final == 'G':
            self.x = min(n, self.cols)
        elif final == 'd':
            self.y = min(n, self.rows)
        elif final not in '@LMPSTX':
            return ''
        self.pending = False
        return CSI + cmd

    def _feed(self, ch, uart):
        if self.state in ('string', 'terminator'):
            if ch in ('\x07', '\x9c') or (self.state == 'terminator' and ch == '\\'):
                self.state = 'text'
            else:
                self.state = 'terminator' if ch == '\x1b' else 'string'
        elif ch == '\x1b':
            self.state = 'escape'
        elif ch in STRINGS:
            self.state = 'string'
        elif ch == '\x9b' or (self.state == 'escape' and ch == '['):
            self.state, self.args = 'csi', ''
        elif self.state == 'escape':
            if ch in ']PX^_':
                self.state = 'string'
            elif not ' ' <= ch <= '/':
                self.state = 'text'
        elif self.state in ('csi', 'drop'):
            if '@' <= ch <= '~':
                active = self.state == 'csi'
                self.state = 'text'
                if active:
                    return self._csi(ch, uart)
            elif not ' ' <= ch <= '?' or len(self.args) >= 128:
                self.state = 'drop'
            elif self.state == 'csi':
                self.args += ch
        else:
            return self._text(ch)
        return ''

    def write(self, data, uart):
        if self.saved is None:
            raise RuntimeError('Terminal ist geschlossen.')
        parts = []
        for ch in self.decoder.decode(data):
            if '\udc80' <= ch <= '\udcff':
                byte = ord(ch) - 0xdc00
                ch = chr(byte) if byte < 160 else '\ufffd'
            parts.append(self._feed(ch, uart))
        self._output(''.join(parts).encode('utf-8'))
