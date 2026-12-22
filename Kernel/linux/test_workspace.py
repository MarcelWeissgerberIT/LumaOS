"""python3 -B linux/test_workspace.py. Synthetische Projektdaten, keine VM oder Anmeldung."""
import contextlib
from pathlib import Path
import struct
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import codex
import codex_workspace as ws
from codex_results import Results


START = b'LUMA COMMAND\nCODEX READY\n'
DONE = b'APP STATUS 0x0\n'


def result(index, data, total=None, offset=0):
    size = len(data) if total is None else total
    return f'LUMA RESULT {index:#x} {size:#x} {offset:#x} {data.hex()}\n'.encode()


def tree():
    return SimpleNamespace(count=2, mask=2, paths=('a/x.txt', 'b/x.txt'),
                           data=(b'Lesen', b'Alt'), root=Path('synthetisch'),
                           stage=Mock(), review=Mock(return_value=1), confirm=Mock(return_value=True))


class Wire:
    def __init__(self, data):
        self.lines = iter(data.splitlines(keepends=True))
        self.sent = []

    def until(self, marker, seconds):
        if marker != b'\n' or seconds <= 0:
            raise AssertionError('Ungültiger Leseaufruf')
        return next(self.lines)

    def send(self, data):
        self.sent.append(bytes(data))


class WorkspaceTest(unittest.TestCase):
    def setUp(self):
        for name in ('socket.socket', 'subprocess.Popen', 'getpass.getpass',
                     'launch.start', 'launch.volume', 'codex_git.snapshot'):
            guard = patch(name, side_effect=AssertionError(name))
            guard.start()
            self.addCleanup(guard.stop)
        self.tree = tree()

    def test_image_indices_offsets_and_git_recalculation(self):
        git = SimpleNamespace(branch='main', head='f' * 40, history=b'id\n',
                              entries={'a/x.txt': ('M', b''), 'b/x.txt': ('M', b'Neu')},
                              staged={'a/x.txt': 'A', 'b/x.txt': 'M'})
        image = ws.image(self.tree, [b'Lesen', b'Neu'], git)
        self.assertEqual(struct.unpack_from('<4Q', image), (0x4c554d4154524531, 2, 1, len(image)))
        self.assertEqual(image[32:37], b'main\0')
        self.assertEqual(image[288:329], b'f' * 40 + b'\0')
        self.assertEqual(image[352:356], b'id\n\0')
        for i, current in enumerate((b'Lesen', b'Neu')):
            n, pos, size, allowed, base, old_size, flags, name = struct.unpack_from(
                '<6Q2s6x200s', image, 4608 + 256 * i)
            self.assertEqual((name[:n].decode(), allowed), (self.tree.paths[i], i))
            self.assertEqual(image[pos:pos + size], current)
            self.assertGreater(base, 0)  # auch bei vorhandenem, aber leerem Indextext
            self.assertEqual(image[base:base + old_size], (b'', b'Neu')[i])
            self.assertEqual(flags, (b'MA', b' M')[i])
        git.entries['b/x.txt'] = (' ', None)
        image = ws.image(self.tree, [b'Lesen', b'Neu'], git)
        self.assertEqual(struct.unpack_from('<QQ2s', image, 4608 + 256 + 32), (0, 0, b'!M'))
        for branch in ('x' * 241, 'x\0y'):
            git.branch = branch
            with self.assertRaises(ValueError):
                ws.image(self.tree, self.tree.data, git)

    def test_high_file_index_and_channel_32_are_distinct_from_answers(self):
        self.tree.mask = (1 << 32) | (1 << 1023)
        self.tree.count = 1024
        for index in (32, 1023):
            uart = Wire(START + b'LUMA OUT 410a\n' + result(index, b'') + DONE)
            self.assertEqual(ws.batch(uart, 'echo ä', self.tree), (0, 'A\n', {index: b''}))
            self.assertEqual(uart.sent, [struct.pack('<I', 7) + 'echo ä'.encode()])
        for mode, index in (('run', 1024), ('run', 1022), ('shell', 1023), ('shell', 32)):
            with self.subTest(mode=mode, index=index), self.assertRaises(ValueError):
                Results(mode, self.tree).accept(result(index, b'x').rstrip(b'\n'))
        self.tree.mask |= 1 << 1024
        with self.assertRaises(ValueError):
            Results('run', self.tree).accept(result(1024, b'x').rstrip(b'\n'))

    def test_write_mask_does_not_wrap_at_64_bits(self):
        names = tuple(f'src/file{i}.txt' for i in range(1024))
        data = (b'x',) * len(names)
        enabled = (0, 32, 63, 64, 511, 1023)
        snapshot = SimpleNamespace(paths=names, count=len(names), mask=sum(1 << i for i in enabled))
        blob = ws.image(snapshot, data, None)
        writable = tuple(i for i in range(1024)
                         if struct.unpack_from('<Q', blob, 4608 + 256 * i + 24)[0])
        self.assertEqual(writable, enabled)

    def test_incomplete_excluded_or_multiple_results(self):
        first = result(1, b'a' * 1024, 1025)
        for data in (first, result(0, b'gesperrt'), first + result(1, b'x', 1025, 1023),
                     first + result(1, b'x', 1026, 1024), result(1, b'a') * 2):
            with self.assertRaises(ValueError):
                ws.batch(Wire(START + data + DONE), 'write b/x.txt x', self.tree)
        self.tree.mask = 3
        with self.assertRaises(ValueError):
            ws.batch(Wire(START + result(0, b'x') + result(1, b'y') + DONE), 'pwd', self.tree)
        success = Wire(START + first + result(1, b'z', 1025, 1024) + DONE)
        self.assertEqual(ws.batch(success, 'append b/x.txt z', self.tree)[2], {1: b'a' * 1024 + b'z'})
        self.tree.review.assert_not_called()
        self.tree.stage.assert_not_called()

    def test_batch_status_error_and_protocol_order(self):
        uart = Wire(START + result(1, b'Neu') + b'LUMA OUT 4e6f\nAPP STATUS 0x2\n')
        self.assertEqual(ws.batch(uart, 'pwd', self.tree), (2, 'No', {}))
        for bad in (b'CODEX READY\n', b'LUMA OUT 00\n', START + START, START + b'TTY 41\n',
                    START + b'LUMA MCP OPEN\n', START + b'APP STATUS 0x107\n',
                    START + b'CODEX KEY\n', START + b'LUMA OUT zz\n', START + b'APP STATUS -1\n'):
            with self.subTest(line=bad), self.assertRaises(ValueError):
                ws.batch(Wire(bad + DONE), 'pwd', self.tree)
        for command in ('', 'echo X\nls', 'x' * 1025):
            uart = Wire(START + DONE)
            with self.assertRaises(ValueError):
                ws.batch(uart, command, self.tree)
            self.assertFalse(uart.sent)

    def test_batch_utf8_and_output_limit(self):
        uart = Wire(START + b'LUMA OUT c3\nLUMA OUT b60a\n' + DONE)
        self.assertEqual(ws.batch(uart, 'pwd', self.tree), (0, 'ö\n', {}))
        block = b'LUMA OUT ' + b'41' * 1024 + b'\n'
        uart = Wire(START + block * 256 + DONE)
        self.assertEqual(len(ws.batch(uart, 'pwd', self.tree)[1]), 262144)
        for data in (b'1b', b'00', b'c29b', b'ff', b'41' * 1025):
            with self.assertRaises(ValueError):
                ws.batch(Wire(START + b'LUMA OUT ' + data + b'\n' + DONE), 'pwd', self.tree)
        with self.assertRaises(ValueError):
            ws.batch(Wire(START + block * 257 + DONE), 'pwd', self.tree)

    def test_execute_keeps_copy_until_review(self):
        project = ws.Workspace(self.tree, None, (Path('test.img'), b'test'))
        images = []

        def running(argv, tmp, key, stderr):
            self.assertEqual((tmp / 'app.cmd').read_bytes()[16:], b'start lsh run')
            self.assertEqual(struct.unpack('<8Q', (tmp / 'session').read_bytes())[1:3], (8, 0))
            images.append((tmp / 'tree').read_bytes())
            return contextlib.nullcontext(Wire(START + result(1, b'Neu') + DONE))

        with patch.object(ws.boot, 'machine', return_value=[]) as machine, \
                patch.object(ws.launch, 'drive', return_value=[]), patch.object(ws.launch, 'running', running):
            self.assertEqual(project.execute('write b/x.txt Neu'), (0, ''))
            project.execute('write b/x.txt Neu')
        self.assertTrue(all(c.kwargs['network'] is False for c in machine.call_args_list))
        self.assertTrue(images[0].endswith(b'Alt') and images[1].endswith(b'Neu'))
        self.assertEqual(self.tree.data[1], b'Alt')
        self.tree.stage.assert_not_called()
        self.tree.review.assert_not_called()
        self.assertEqual(project.review(), 1)
        self.tree.stage.assert_called_once_with(1, b'Neu')
        self.tree.review.assert_called_once_with()

    def test_failed_or_unsafe_change_preserves_snapshot(self):
        project = ws.Workspace(self.tree, None, ('test.img', b'test'))
        with patch.object(ws.boot, 'machine', return_value=[]), \
                patch.object(ws.launch, 'drive', return_value=[]), patch.object(ws.launch, 'running') as run:
            run.return_value = contextlib.nullcontext(Wire(START + result(1, b'Neu') + b'APP STATUS 0x1\n'))
            self.assertEqual(project.execute('write b/x.txt Neu')[0], 1)
            run.return_value = contextlib.nullcontext(Wire(START + result(1, b'\x1b') + DONE))
            with self.assertRaises(ValueError):
                project.execute('pwd')
            run.return_value = contextlib.nullcontext(Wire(START + result(1, b'zu gross') + DONE))
            with patch.object(ws, 'MAX_TOTAL', 8):
                self.assertEqual(project.execute('pwd')[0], 2)
        self.assertEqual(tuple(project.data), self.tree.data)
        self.tree.stage.assert_not_called()
        self.tree.review.assert_not_called()

    def test_crlf_output(self):
        wire = Wire(START + b'LUMA OUT 410d0a420d0a\n' + DONE)
        self.assertEqual(ws.batch(wire, 'cat a/x.txt', self.tree), (0, 'A\nB\n', {}))
        with self.assertRaises(ValueError):
            ws.batch(Wire(START + b'LUMA OUT 410d42\n' + DONE), 'cat a/x.txt', self.tree)

    def test_approval_needs_two_terminals_and_fresh_yes(self):
        for tty_in, tty_out, reply, allowed in ((False, True, 'ja\n', False),
                                                (True, False, 'ja\n', False),
                                                (True, True, 'ja', False),
                                                (True, True, 'nein\n', False),
                                                (True, True, ' JA \n', True)):
            src, dst = Mock(), Mock()
            src.isatty.return_value, dst.isatty.return_value = tty_in, tty_out
            src.readline.return_value = reply
            with patch.object(sys, 'stdin', src), patch.object(sys, 'stdout', dst), \
                    patch.object(ws.termios, 'tcflush') as flush:
                self.assertIs(ws.approve('cat a/x.txt'), allowed)
            if tty_in and tty_out:
                flush.assert_called_once_with(src.fileno.return_value, ws.termios.TCIFLUSH)
            else:
                flush.assert_not_called()
                src.readline.assert_not_called()

    def test_invalid_profiles_before_tree_access(self):
        cases = (['shell', '--online'], ['agent'], ['agent', '--online', '--share', 'a'],
                 ['ask', '--online'], ['login'])
        with patch.object(ws, 'Tree') as create:
            for args in cases:
                opts = codex.options().parse_args([*args, '--project', 'test', '--language', 'en'])
                with self.assertRaises(ValueError):
                    codex.start(opts, disk=Mock())
            create.assert_not_called()

    def agent(self, allowed, status, invoke=True):
        opts = codex.options().parse_args(['agent', '--online', '--project', 'test', '--write', 'b/x.txt', '--language', 'de'])
        project = Mock()
        project.execute.return_value = (0, 'OK')
        project.review.return_value = 1
        display = Mock()

        def run(disk, password, mode, action, command, online, results, tools, language):
            self.assertEqual(language, 'de')
            self.assertEqual((mode, command), codex.COMMANDS['agent'])
            self.assertEqual((action, online), ('agent', True))
            self.assertNotIn(b'Lesen', results.question)
            self.assertNotIn(b'Alt', results.question)
            results.send(Mock())
            if invoke:
                reply = tools.call({'name': 'lsh', 'arguments': {'command': 'write b/x.txt Neu'}})
                self.assertEqual(reply['isError'], not allowed)
            results.accept(result(32, b'Antwort').rstrip(b'\n'))
            return status

        with patch.object(ws, 'Tree', return_value=self.tree), \
                patch.object(ws, 'offline_shell', return_value=contextlib.nullcontext(None)), \
                patch.object(ws, 'Workspace', return_value=project), \
                patch.object(ws, 'approve', return_value=allowed) as approve, \
                patch.object(codex, 'run_guest', run):
            code = codex.start(opts, disk=Mock(), question=lambda _: 'Prüfe die Datei', display=display)
        return code, project, display, approve

    def test_confirmation_aborted_before_any_guest(self):
        self.tree.confirm.return_value = False
        code, project, display, approve = self.agent(True, 0)
        self.assertEqual(code, 130)
        self.assertFalse(project.method_calls)
        approve.assert_not_called()

    def test_local_shell_never_starts_model(self):
        opts = codex.options().parse_args(['shell', '--project', 'test', '--write', 'b/x.txt', '--language', 'de'])
        project = Mock()
        project.execute.return_value = (0, 'Text\n')
        lines = Mock(side_effect=['', 'cat a/x.txt', 'exit'])
        with patch.object(ws, 'Tree', return_value=self.tree), \
                patch.object(ws, 'offline_shell', return_value=contextlib.nullcontext(None)), \
                patch.object(ws, 'Workspace', return_value=project), \
                patch.object(codex, 'run_guest') as model:
            code = codex.start(opts, disk=Mock(), question=lines, display=Mock())
        self.assertEqual(code, 0)
        self.assertEqual(project.method_calls, [call.execute('cat a/x.txt'), call.review()])
        model.assert_not_called()

    def test_agent_success(self):
        code, project, display, approve = self.agent(True, 0)
        self.assertEqual(code, 0)
        approve.assert_called_once_with('write b/x.txt Neu')
        self.assertEqual(project.method_calls, [call.execute('write b/x.txt Neu'), call.review()])
        display.assert_any_call('Antwort')

    def test_no_review_after_error(self):
        code, project, display, approve = self.agent(True, 9)
        self.assertEqual(code, 9)
        project.execute.assert_called_once()
        project.review.assert_not_called()
        self.assertNotIn(call('Antwort'), display.call_args_list)

    def test_no_review_without_execution(self):
        for invoke in (False, True):
            with self.subTest(invoke=invoke):
                code, project, display, approve = self.agent(False, 0, invoke)
                self.assertEqual(code, 131)
                self.assertEqual(approve.call_count, int(invoke))
                project.execute.assert_not_called()
                project.review.assert_not_called()


if __name__ == '__main__':
    unittest.main()
