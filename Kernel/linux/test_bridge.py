"""python3 -B linux/test_bridge.py. Hostprotokoll ohne VM, Netzwerk oder Anmeldung."""
import contextlib
import io
from pathlib import Path
import stat
import struct
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import codex


READY = b'CODEX READY\r\n'
ASK = b'CODEX KEY\r\n'
DONE = b'APP STATUS 0x0\r\n'
SAMPLE = 'Beispiel-1234'


class UART:
    """Nur vorbereitete Zeilen. Ungeplante Lesezugriffe sind Fehler."""
    def __init__(self, data):
        self.pending = data
        self.p = Mock(stdout=91)
        self.sent = []
        self.line = None
        self.mutable = None

    def until(self, marker, seconds):
        text, sep, self.pending = self.pending.partition(marker)
        if not sep or seconds <= 0:
            raise AssertionError('Keine vollständige Protokollzeile')
        self.line = text + sep
        return self.line

    def send(self, data):
        if isinstance(data, bytearray):
            self.mutable = data
        self.sent.append(bytes(data))


class Screen:
    input = 92

    def __init__(self):
        self.frames = []

    def size(self):
        return 132, 43

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        pass

    def write(self, data, uart):
        self.frames.append(data)


class BridgeTest(unittest.TestCase):
    def setUp(self):
        # Auch eine künftige Änderung des Starters darf hier weder einen
        # Prozess noch eine Verbindung oder einen Kennwortdialog eröffnen.
        for name in ('subprocess.Popen', 'socket.socket', 'getpass.getpass'):
            guard = patch(name, side_effect=AssertionError(name))
            guard.start()
            self.addCleanup(guard.stop)
        self.prompt = Mock(return_value=SAMPLE)
        self.view = Screen()

    def test_guest_output_cannot_issue_commands(self):
        payload = ASK + READY + DONE + b'\x1b]52;c;test\x07'
        wire = b'unbekannt\r\n' + READY + b'TTY ' + payload.hex().encode() + b'\r\n'
        uart = UART(wire + b'APP STATUS 0x2a\r\n')
        self.assertEqual(codex.exchange(uart, 'start', self.view, self.prompt), 42)
        self.assertEqual(self.view.frames, [payload])
        self.assertEqual(uart.sent, [])
        self.prompt.assert_not_called()

    def test_lowercase_hex_and_frame_limit(self):
        uart = UART(READY + b'TTY 00\r\nTTY ' + b'fa' * 1024 + b'\r\n' + DONE)
        self.assertEqual(codex.exchange(uart, 'start', self.view, self.prompt), 0)
        self.assertEqual(self.view.frames, [b'\0', b'\xfa' * 1024])
        for bad in (b'', b'1', b'gg', b'FF', b'00 11', b'00\x1b', b'aa' * 1025):
            with self.subTest(length=len(bad)):
                uart = UART(READY + b'TTY ' + bad + b'\r\n' + DONE)
                with self.assertRaises(ValueError):
                    codex.exchange(uart, 'start', self.view, self.prompt)
        self.assertEqual(len(self.view.frames), 2)

    def test_order_and_status(self):
        for action, data in (
            ('start', DONE), ('start', b'TTY 41\r\n' + READY + DONE),
            ('start', READY + READY + DONE), ('status', READY + b'TTY 41\r\n' + DONE),
            ('login', READY + DONE), ('start', ASK + DONE),
            ('device', READY + ASK + DONE), ('logout', ASK + DONE),
            ('login', b'prefix CODEX KEY\r\n' + READY + DONE),
            ('login', b'CODEX KEY extra\r\n' + READY + DONE),
            ('login', b'CODEX KEY\r\r\n' + READY + DONE),
            ('start', b'status\rCODEX READY\r\n' + DONE),
        ):
            with self.subTest(action=action, data=data):
                uart = UART(data)
                with self.assertRaises(ValueError):
                    codex.exchange(uart, action, self.view if action in ('start', 'device') else None,
                                   self.prompt)
                self.assertEqual(uart.sent, [])
        for bad in (b'1', b'0x', b'0x00 extra', b'0xff\x00', b'0x100', b'0x107',
                    b'0x' + b'0' * 17, b'0x00\x1b[0m'):
            uart = UART(READY + b'APP STATUS ' + bad + b'\r\n' + DONE)
            with self.subTest(status=bad), self.assertRaises(ValueError):
                codex.exchange(uart, 'start', self.view, self.prompt)
        self.assertEqual(self.view.frames, [])
        self.prompt.assert_not_called()

    def test_key_only_once_and_only_after_request(self):
        for suffix in (READY + DONE, ASK + READY + DONE, READY + ASK + DONE):
            uart = UART(b'Gast startet\r\n' + ASK + suffix)

            def prompt():
                self.assertEqual(uart.line, ASK)
                self.assertEqual(uart.sent, [])
                return SAMPLE

            with self.subTest(suffix=suffix):
                if suffix == READY + DONE:
                    self.assertEqual(codex.exchange(uart, 'login', None, prompt), 0)
                else:
                    with self.assertRaises(ValueError):
                        codex.exchange(uart, 'login', None, prompt)
                self.assertEqual(uart.sent, [struct.pack('<H', len(SAMPLE)), SAMPLE.encode()])
                self.assertEqual(uart.mutable, bytearray(len(SAMPLE)))

    def test_key_validation_and_clear_on_io_failure(self):
        for bad in (None, b'not-text', 'a' * 7, 'a' * 1025, 'ä' * 8, SAMPLE + '\n',
                    SAMPLE + '\0', ' ' + SAMPLE, SAMPLE + '\x7f'):
            uart = UART(ASK + READY + DONE)
            with self.assertRaises(ValueError):
                codex.exchange(uart, 'login', None, lambda: bad)
            self.assertEqual(uart.sent, [])

        def broken(data):
            if isinstance(data, bytearray):
                uart.mutable = data
                raise OSError('Unterbrechung')

        uart = UART(ASK)
        uart.send = broken
        with self.assertRaises(OSError):
            codex.exchange(uart, 'login', None, self.prompt)
        self.assertEqual(uart.mutable, bytearray(len(SAMPLE)))

    def test_keyboard_after_ready_and_abort(self):
        uart = UART(b'')
        inputs = []

        def select(fds, *_):
            inputs.append(list(fds))
            if len(inputs) == 1:
                uart.pending = READY
                return [uart.p.stdout], [], []
            return [self.view.input], [], []

        with patch.object(codex.select, 'select', select), \
                patch.object(codex.os, 'read', side_effect=[b'abc', b'\x1drest']):
            self.assertEqual(codex.exchange(uart, 'start', self.view, self.prompt), 130)
        self.assertEqual(inputs, [[91], [91, 92], [91, 92]])
        self.assertEqual(uart.sent, [b'abc'])

    def test_timeout_before_login(self):
        uart = UART(ASK)
        with patch.object(codex.time, 'monotonic', side_effect=(0, 10000)):
            with self.assertRaises(TimeoutError):
                codex.exchange(uart, 'login', None, self.prompt)
        self.prompt.assert_not_called()
        self.assertEqual(uart.sent, [])

    def test_no_arbitrary_command_or_extra_options(self):
        for args in (['start', '--exec', 'cmd'], ['login', SAMPLE], ['start', 'logout'],
                     ['device;status'], ['--on'], ['--sh', 'name'], ['--online=true'],
                     ['--', 'start', 'status']):
            with self.subTest(args=args), contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit):
                    codex.options().parse_args(args)

    def test_incompatible_grants_stop_before_io(self):
        disk = Mock()
        actions = (['device'], ['login', '--online'], ['logout', '--online'],
                   ['status', '--online'], ['device', '--online', '--share', 'dummy.txt'],
                   ['login', '--share', 'dummy.txt'], ['status', '--share', 'dummy.txt'],
                   ['logout', '--share', 'dummy.txt'])
        for args in actions:
            opts = codex.options().parse_args(args)
            with self.subTest(args=args), self.assertRaises(ValueError):
                codex.start(opts, disk=disk, prompt=self.prompt, terminal=Screen)
        disk.exists.assert_not_called()
        self.prompt.assert_not_called()

    def test_refuse_new_or_missing_volume(self):
        opts = codex.options().parse_args(['login'])
        disk = Mock()
        disk.exists.return_value = False
        with patch.object(codex.launch, 'volume') as volume, patch.object(codex.boot, 'machine') as vm:
            with self.assertRaises(ValueError):
                codex.start(opts, disk=disk, prompt=self.prompt)
            volume.assert_not_called()
            disk.exists.return_value = True
            volume.return_value = contextlib.nullcontext((disk, b'test', True, None))
            with self.assertRaises(ValueError):
                codex.start(opts, disk=disk, prompt=self.prompt)
            vm.assert_not_called()
        self.prompt.assert_not_called()

    def test_ca_bundle_only_public_and_bounded(self):
        marker = b'-----BEGIN CERTIFICATE-----'
        with patch.object(Path, 'is_file', return_value=True):
            for data in (b'', marker + b'PRIVATE KEY', marker.ljust(524289, b'x')):
                with patch.object(Path, 'open', side_effect=lambda _: io.BytesIO(data)):
                    with self.assertRaises(ValueError):
                        codex.certificate_bundle()
            with patch.object(Path, 'open', return_value=io.BytesIO(marker)):
                self.assertEqual(codex.certificate_bundle(), marker)

    def test_mode_command_and_metadata(self):
        # Echte Dateien für die beiden Header und das Löschen der Freigabe.
        # Die Laufwerks-, Projekt-, CA- und VM-Schnittstellen sind Attrappen.
        cases = (
            ([], 1, b'codex --no-daemon'),
            (['start', '--online', '--share', 'test.txt'], 1, b'codex --no-daemon'),
            (['login'], 2, b'codex login --with-api-key'),
            (['status'], 3, b'codex login status'),
            (['logout'], 4, b'codex logout'),
            (['device', '--online'], 5, b'codex login --device-auth'),
        )
        with tempfile.TemporaryDirectory() as name:
            disk = Path(name) / 'disk'
            disk.touch()
            for args, mode, command in cases:
                with self.subTest(args=args):
                    self.check_launch(disk, args, mode, command)

    def check_launch(self, disk, args, mode, command):
        opts = codex.options().parse_args(args)
        online = '--online' in args
        sharing = '--share' in args
        uart = UART((ASK if mode == 2 else b'') + READY + DONE)
        ca = b'CA' if online else b''
        project = b'test' if sharing else b''
        blobs = {}
        original = codex.boot.blob

        def blob(addr, path):
            blobs[addr] = path.read_bytes()
            if path.name != 'app.cmd':
                self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
            return original(addr, path)

        def running(argv, tmp, key, stderr):
            self.assertNotIn(SAMPLE, ' '.join(argv))
            self.assertNotIn('test.txt', ' '.join(argv))
            self.assertEqual(set(blobs), {0xc300f000, 0xcd800000}
                             | ({0xcd900000} if sharing else set())
                             | ({0xcdc00000} if online else set()))
            saved = blobs[0xc300f000]
            self.assertEqual(struct.unpack('<QQ', saved[:16]), (0x4c554d4141505031, len(command) + 6))
            self.assertEqual(saved[16:], b'start ' + command)
            cols, rows = (132, 43) if mode in (1, 5) else (100, 30)
            self.assertEqual(struct.unpack('<8Q', blobs[0xcd800000]),
                             (0x4c554d41434c4931, mode, online, 123, cols, rows, int(sharing), len(ca)))
            self.assertEqual(blobs.get(0xcd900000, b''), project)
            self.assertEqual(blobs.get(0xcdc00000, b''), ca)
            return contextlib.nullcontext(uart)

        volume = contextlib.nullcontext((disk, b'test', False, None))
        with patch.object(codex.time, 'time', return_value=123), \
                patch.object(codex.launch, 'volume', return_value=volume), \
                patch.object(codex.launch, 'running', running), \
                patch.object(codex.launch, 'drive', return_value=[]), \
                patch.object(codex.boot, 'machine', return_value=[]) as machine, \
                patch.object(codex.boot, 'blob', blob), \
                patch.object(codex.codex_project, 'snapshot', return_value=project) as snapshot, \
                patch.object(codex, 'certificate_bundle', return_value=ca) as certs:
            self.assertEqual(codex.start(opts, disk=disk, prompt=self.prompt, terminal=Screen), 0)
        self.assertEqual(machine.call_args.kwargs['network'], online)
        self.assertFalse(machine.call_args.kwargs['tmp'].exists())
        snapshot.assert_called_once_with(['test.txt'] if sharing else [])
        self.assertEqual(certs.call_count, int(online))
        self.assertEqual(len(uart.sent), 2 if mode == 2 else 0)


if __name__ == '__main__':
    unittest.main()
