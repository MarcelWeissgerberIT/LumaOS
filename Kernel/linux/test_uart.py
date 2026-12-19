"""python3 -B linux/test_uart.py. Private anonyme Pipes ohne VM und Netzwerk."""
import os
from pathlib import Path
import select
import struct
import sys
import threading
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import boot


PAYLOAD = bytes(range(256)) * 1024


class SendTest(unittest.TestCase):
    def setUp(self):
        reader, writer = os.pipe()
        self.reader = os.fdopen(reader, 'rb', buffering=0)
        self.writer = os.fdopen(writer, 'wb')  # gepuffert wie subprocess.PIPE
        self.addCleanup(self.reader.close)
        self.addCleanup(self.writer.close)
        self.uart = boot.Uart(SimpleNamespace(stdin=self.writer))
        self.fd = writer

    def fill(self):
        os.set_blocking(self.fd, False)
        try:
            while True:
                try:
                    os.write(self.fd, PAYLOAD)
                except BlockingIOError:
                    break
            # Auch einen möglichen Rest unterhalb von PIPE_BUF füllen.
            with self.assertRaises(BlockingIOError):
                while True:
                    os.write(self.fd, b'.')
        finally:
            os.set_blocking(self.fd, True)

    def test_short_boot_messages_are_immediate(self):
        data = bytearray(range(48))
        self.uart.send(data)
        data.clear()
        self.uart.send(b'')
        self.uart.send(b'A')
        self.assertTrue(select.select([self.reader], [], [], 1)[0])
        self.assertEqual(self.reader.read(100), bytes(range(48)) + b'A')
        self.assertTrue(os.get_blocking(self.fd))

    def test_256_kib_with_slow_reader(self):
        received = bytearray()
        header = struct.pack('<I', len(PAYLOAD))

        def consume():
            time.sleep(0.03)
            while len(received) < len(PAYLOAD) + len(header):
                if not select.select([self.reader], [], [], 2)[0]:
                    return
                chunk = self.reader.read(1021)
                if not chunk:
                    return
                received.extend(chunk)

        worker = threading.Thread(target=consume, daemon=True)
        worker.start()
        self.uart.send(header)
        self.uart.send(PAYLOAD, seconds=3)
        worker.join(3)
        self.assertFalse(worker.is_alive())
        self.assertEqual(received, header + PAYLOAD)
        self.assertTrue(os.get_blocking(self.fd))

    def test_blocked_pipe_times_out_and_close_does_not_flush(self):
        self.fill()
        errors = []

        def send():
            try:
                self.uart.send(PAYLOAD, seconds=0.08)
            except Exception as exc:
                errors.append(exc)
            finally:
                errors.append(os.get_blocking(self.fd))
                self.writer.close()

        # Die Prüfung muss auch bei einer Regression selbst enden können.
        worker = threading.Thread(target=send, daemon=True)
        start = time.monotonic()
        worker.start()
        worker.join(2)
        if worker.is_alive():
            self.reader.close()
            worker.join(1)
            self.fail('send oder close hängt an voller Pipe')
        self.assertGreaterEqual(time.monotonic() - start, 0.06)
        self.assertEqual(len(errors), 2)
        self.assertIsInstance(errors[0], TimeoutError)
        self.assertIs(errors[1], True)

    def test_deadline_is_not_reset_by_partial_writes(self):
        original = os.write
        clock = [0.0]

        def short_write(fd, data):
            clock[0] += 0.25
            return original(fd, data[:1])

        with patch.object(boot.os, 'write', short_write), \
                patch.object(boot.time, 'monotonic', lambda: clock[0]):
            with self.assertRaises(TimeoutError):
                self.uart.send(b'abcdef', seconds=0.45)
        self.assertTrue(os.get_blocking(self.fd))
        self.assertEqual(self.reader.read(6), b'ab')

    def test_nonblocking_mode_preserved(self):
        os.set_blocking(self.fd, False)
        self.uart.send(b'A')
        self.assertEqual(self.reader.read(1), b'A')
        self.assertFalse(os.get_blocking(self.fd))
        with self.assertRaises(TimeoutError):
            self.uart.send(b'B', seconds=0)
        self.assertFalse(os.get_blocking(self.fd))
        self.assertFalse(select.select([self.reader], [], [], 0)[0])

    def test_closed_reader(self):
        self.reader.close()
        with self.assertRaises(BrokenPipeError):
            self.uart.send(PAYLOAD, seconds=1)
        self.assertTrue(os.get_blocking(self.fd))

    def test_restore_even_on_keyboard_interrupt(self):
        self.fill()
        with patch.object(boot.select, 'select', side_effect=KeyboardInterrupt):
            with self.assertRaises(KeyboardInterrupt):
                self.uart.send(bytearray(b'abc'))
        self.assertTrue(os.get_blocking(self.fd))


if __name__ == '__main__':
    unittest.main()
