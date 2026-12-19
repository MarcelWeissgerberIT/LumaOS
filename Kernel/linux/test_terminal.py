"""python3 -B linux/test_terminal.py. Nur eine private PTY und eine UART-Attrappe."""
import fcntl
import os
from pathlib import Path
import select
import signal
import struct
import sys
import termios
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from codex_terminal import Console, ENTER, LEAVE


class FakeUART:
    def __init__(self):
        self.sent = []

    def send(self, data):
        self.sent.append(data)


class TerminalTest(unittest.TestCase):
    def setUp(self):
        self.master, self.slave = os.openpty()
        self.addCleanup(os.close, self.master)
        self.addCleanup(os.close, self.slave)
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack('HHHH', 30, 100, 0, 0))
        self.attrs = termios.tcgetattr(self.slave)
        self.handler = signal.getsignal(signal.SIGTERM)
        self.console = Console(self.slave, self.slave)
        self.uart = FakeUART()

    def tearDown(self):
        # Darwin markiert den Wechsel nach ICANON mit PENDIN bis zur
        # nächsten Prüfung, ob eine Eingabe zum Lesen bereitsteht.
        select.select([self.slave], [], [], 0)
        self.assertEqual(self.attrs, termios.tcgetattr(self.slave))
        self.assertEqual(self.handler, signal.getsignal(signal.SIGTERM))

    def rendered(self):
        chunks = []
        while select.select([self.master], [], [], 0.02)[0]:
            chunks.append(os.read(self.master, 4096))
        return b''.join(chunks)

    def verify(self, source, expected, replies=()):
        for pieces in ((source,), (bytes([x]) for x in source)):
            self.uart.sent.clear()
            with self.console as view:
                self.assertEqual(view.size(), (100, 30))
                for piece in pieces:
                    view.write(piece, self.uart)
            self.assertEqual(self.rendered(), ENTER + expected + LEAVE)
            self.assertEqual(self.uart.sent, list(replies))

    def test_utf8_and_position(self):
        text = 'λü界e\u0301'.encode()
        self.verify(b'\x1b[3;4H\x1b[38;2;8;9;10m' + text + b'\x1b[6n\x1b[0m\r\n\x1b[?6n',
                    b'\x1b[3;4H\x1b[38;2;8;9;10m' + text + b'\x1b[0m\r\n',
                    (b'\x1b[3;9R', b'\x1b[?4;1R'))

    def test_queries_stay_in_guest(self):
        self.verify(b'\x1b[?u\x1b[c\x1b[>0c\x1b[5n\x1b[18t', b'',
                    (b'\x1b[?1;2c', b'\x1b[>0;0;0c', b'\x1b[0n', b'\x1b[8;30;100t'))

    def test_block_strings_and_c1(self):
        self.verify(b'a\x1b]52;c;AAAA\x07b\x1bPqhidden\x1b\\c\x1b_hidden\x1b\\d'
                    b'\x1b^hidden\x1b\\e\x1bXhidden\x1b\\f\x9dtitle\x9cg\xc2\x90hidden\xc2\x9ch'
                    b'\x1b]title\x1b[6n\x07i\x07\x0f\x7f', b'abcdefghi')

    def test_no_terminal_escape(self):
        self.verify(b'<\x1bc\x1b[?1049l\x1b[?1000h\x1b[?1004h\x1b[8;1;1t\x1b[3J'
                    b'\x1b[>4;2m\x1b[?25;2004h\x1b[' + b'5' * 2048 + b'm>', b'<>')

    def test_closed_lists(self):
        allowed = b'\x1b[?25l\x1b[1;24r\x1b[3A\x1b[2J\x1b[K\x1b[?25h\x1b[r'
        self.verify(allowed, allowed)
        self.verify(b'\x1b[30;100H1a\x1b[6n', b'\x1b[30;100H1a', (b'\x1b[30;2R',))

    def test_reentry_drops_partial_strings(self):
        with self.console as view:
            view.write(b'\x1b]unterminated', self.uart)
        with self.console as view:
            view.write(b'visible', self.uart)
        self.assertEqual(self.rendered(), ENTER + LEAVE + ENTER + b'visible' + LEAVE)

    def test_raw_and_interrupt(self):
        with self.assertRaises(KeyboardInterrupt):
            with self.console:
                mode = termios.tcgetattr(self.slave)[3]
                self.assertFalse(mode & (termios.ICANON | termios.ECHO | termios.ISIG))
                os.write(self.master, b'\x03')
                self.assertTrue(select.select([self.slave], [], [], 1)[0])
                self.assertEqual(os.read(self.slave, 1), b'\x03')
                raise KeyboardInterrupt
        self.assertEqual(self.rendered(), ENTER + LEAVE)

    def test_termination_handler(self):
        with self.assertRaises(SystemExit):
            with self.console:
                signal.getsignal(signal.SIGTERM)(signal.SIGTERM, None)
        self.assertEqual(self.rendered(), ENTER + LEAVE)

    def test_restore_even_when_output_fails(self):
        with self.assertRaises(OSError):
            with patch.object(self.console, '_output', side_effect=OSError('PTY')):
                with self.console:
                    self.fail('Fehlgeschlagener Einstieg')


if __name__ == '__main__':
    unittest.main()
