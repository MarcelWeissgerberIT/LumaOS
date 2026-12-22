"""python3 -B linux/test_bridge.py. Hostprotokoll ohne VM, Netzwerk oder Anmeldung."""
import contextlib
import io
import json
from pathlib import Path
import stat
import struct
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import codex
import codex_changes


READY = b'CODEX READY\r\n'
ASK = b'CODEX KEY\r\n'
PROMPT = b'CODEX PROMPT\r\n'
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
                   ['logout', '--share', 'dummy.txt'], ['shell', '--online'],
                   ['ask'], ['edit', '--write', 'dummy.txt'], ['edit', '--online'],
                   ['edit', '--online', '--share', 'dummy.txt'],
                   ['ask', '--online', '--write', 'dummy.txt'],
                   ['start', '--write', 'dummy.txt'], ['login', '--write', 'dummy.txt'],
                   ['device', '--online', '--write', 'dummy.txt'])
        for args in actions:
            # A mock disk has no filesystem-backed language preference.
            opts = codex.options().parse_args([*args, '--language', 'en'])
            with self.subTest(args=args), self.assertRaises(ValueError):
                codex.start(opts, disk=disk, prompt=self.prompt, terminal=Screen)
        disk.exists.assert_not_called()
        self.prompt.assert_not_called()

    def test_refuse_new_or_missing_volume(self):
        opts = codex.options().parse_args(['login', '--language', 'en'])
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

    def test_query_and_result_order(self):
        response = b'LUMA RESULT 0x20 0x1 0x0 61\r\n'
        for action, lines, sent in (
            ('shell', PROMPT, False),
            ('shell', READY + response, False),
            ('shell', READY + ASK, False),
            ('ask', b'CODEX SIGNIN\r\n', False),
            ('ask', READY + PROMPT, False),
            ('ask', READY + response, False),
            ('ask', PROMPT + PROMPT, True),
            ('ask', PROMPT + response, True),
            ('ask', PROMPT + READY + b'TTY 41\r\n', True),
            ('ask', PROMPT + READY + b'APP STATUS 0x109\r\n', True),
            ('edit', PROMPT + READY + PROMPT, True),
            ('edit', PROMPT + READY + b'LUMA RESULT 0x1 0x1 0x0 61\r\n', True),
            ('edit', PROMPT + READY + response + response, True),
            ('edit', PROMPT + READY + b'LUMA RESULT wrong\r\n', True),
        ):
            with self.subTest(action=action, lines=lines):
                uart = UART(lines + DONE)
                query = None if action == 'shell' else b'Frage'
                result = codex.Results(action, question=query)
                with self.assertRaises(ValueError):
                    codex.exchange(uart, action, self.view if action == 'shell' else None,
                                   self.prompt, result)
                self.assertEqual(uart.sent, [struct.pack('<I', len(query)), query] if sent else [])
        self.assertEqual(self.view.frames, [])
        self.prompt.assert_not_called()

    def test_shell_grants_and_proposal(self):
        self.check_results('shell', 0)

    def test_ask_answer_only(self):
        self.check_results('ask', 0)

    def test_edit_proposal_only(self):
        self.check_results('edit', 0)

    def test_nonzero_exit_drops_even_complete_results(self):
        for action in ('ask', 'edit', 'shell'):
            for code in (1, 130):
                with self.subTest(action=action, status=code):
                    self.check_results(action, code)

    def check_results(self, action, status):
        query = action != 'shell'
        editing = action != 'ask'
        args = [action, '--share', 'lese.txt']
        if query:
            args.append('--online')
        if editing:
            args.extend(['--write', 'ziel.txt'])
        opts = codex.options().parse_args(args)
        question = Mock(return_value='Was ändert sich?')
        display = Mock()
        files = codex.codex_project.RECORD.pack(17, 4, b'/project/lese.txt', b'Info')
        if editing:
            files += codex.codex_project.RECORD.pack(17, 3, b'/project/ziel.txt', b'Alt')
        changes = Mock(snapshot=files, mask=2, count=2)
        changes.review.return_value = 1
        data = {'shell': b'Neu\n', 'ask': 'Grüße'.encode(),
                'edit': b'{"changes":[{"index":1,"text":"Neu\\n"}]}'}[action]
        frame = f'LUMA RESULT {32 if query else 1:#x} {len(data):#x} 0x0 {data.hex()}\r\n'
        uart = UART((PROMPT if query else b'') + READY + frame.encode()
                    + f'APP STATUS {status:#x}\r\n'.encode())
        send = uart.send

        def guarded_send(data):
            self.assertEqual(uart.line, PROMPT)
            send(data)

        uart.send = guarded_send

        @contextlib.contextmanager
        def running(argv, tmp, key, stderr):
            self.assertNotIn('ziel.txt', ' '.join(argv))
            self.assertNotIn(question.return_value, ' '.join(argv))
            meta = struct.unpack('<8Q', (tmp / 'session').read_bytes())
            self.assertEqual(meta[1:3], (7, 1) if query else (6, 0))
            self.assertEqual(meta[6:], (0, 2) if query else (2, 0))
            command = (tmp / 'app.cmd').read_bytes()[16:]
            if query:
                # Nur die Anfrage trägt Momentaufnahmen. Der Modellprozess
                # bekommt weder Projektlaufwerk noch Schreibmaske.
                self.assertEqual(command, b'start codex exec --ephemeral --skip-git-repo-check '
                                 b'--ignore-user-config -s read-only -o /tmp/answer -')
                self.assertFalse((tmp / 'project').exists())
                self.assertNotIn('0xcd800090', ' '.join(argv))
            else:
                self.assertEqual(command, b'start lsh')
                self.assertEqual((tmp / 'project').read_bytes(), files)
                self.assertIn(codex.boot.flag(0xcd800090, 2)[1], argv)
            yield uart
            # Erst nach dem Sitzungsende darf irgendein Ergebnis erscheinen.
            display.assert_not_called()
            changes.stage.assert_not_called()
            changes.review.assert_not_called()

        with tempfile.TemporaryDirectory() as name, contextlib.ExitStack() as stack:
            disk = Path(name) / 'disk'
            disk.touch()
            volume = contextlib.nullcontext((disk, b'test', False, None))
            stack.enter_context(patch.object(codex.launch, 'volume', return_value=volume))
            stack.enter_context(patch.object(codex.launch, 'running', running))
            stack.enter_context(patch.object(codex.launch, 'drive', return_value=[]))
            machine = stack.enter_context(patch.object(codex.boot, 'machine', return_value=[]))
            create = stack.enter_context(patch.object(codex_changes, 'Changes', return_value=changes))
            snapshot = stack.enter_context(patch.object(codex.codex_project, 'snapshot', return_value=files))
            certs = stack.enter_context(patch.object(codex, 'certificate_bundle', return_value=b'CA'))
            code = codex.start(opts, disk=disk, prompt=self.prompt, terminal=Screen,
                               question=question, display=display)
        self.assertEqual(code, status)
        self.assertEqual(machine.call_args.kwargs['network'], query)
        self.assertEqual(certs.call_count, int(query))
        self.prompt.assert_not_called()
        if editing:
            create.assert_called_once_with(['lese.txt'], ['ziel.txt'])
            snapshot.assert_not_called()
        else:
            create.assert_not_called()
            snapshot.assert_called_once_with(['lese.txt'])
        if query:
            question.assert_called_once()
            self.assertEqual(len(uart.sent), 2)
            self.assertEqual(uart.sent[0], struct.pack('<I', len(uart.sent[1])))
            request = json.loads(uart.sent[1].decode().split('\n')[-1])
            self.assertEqual(request['instruction'], question.return_value)
            self.assertEqual([x['writable'] for x in request['files']], [False, True] if editing else [False])
        else:
            question.assert_not_called()
            self.assertEqual(uart.sent, [])
        if status:
            display.assert_not_called()
            changes.stage.assert_not_called()
            changes.review.assert_not_called()
        elif editing:
            changes.stage.assert_called_once_with(1, b'Neu\n')
            changes.review.assert_called_once_with()
            display.assert_called_once_with('Übernommene Dateien  1')
        else:
            changes.stage.assert_not_called()
            changes.review.assert_not_called()
            display.assert_called_once_with('Grüße')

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
