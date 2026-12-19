"""Private Hosttests für die Übernahme. Ab Kernel mit python3 -B linux/test_changes.py."""
import io
import os
from pathlib import Path
import pty
import select
import stat
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import codex_changes as changes
import codex_project


class ChangesTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix='luma-changes-')
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.a = self.file('a/alpha.md', b'alpha\n')
        self.b = self.file('b/beta.txt', b'beta\n')

    def file(self, name, data):
        p = self.root / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)
        p.chmod(0o600)
        return p

    def stage(self, *files):
        session = changes.Changes([], list(files))
        for index, file in enumerate(files):
            session.stage(index, file.read_bytes() + b'new\n')
        return session

    def review(self, session, *answers):
        with patch.object(sys.stdin, 'isatty', return_value=True), \
                patch.object(sys.stdout, 'isatty', return_value=True), \
                patch.object(changes, '_ask', side_effect=answers):
            return session.review()

    def test_wire_and_mask(self):
        third = self.file('c/last', b'old')
        session = changes.Changes([self.a], [self.b, third])
        self.assertEqual((session.count, session.mask), (3, 0b110))
        self.assertEqual(session.snapshot, codex_project.snapshot([self.a, self.b, third]))
        self.assertEqual(changes.Changes([], []).review(), 0)
        self.assertEqual(changes.Changes([self.a], []).mask, 0)
        session.stage(2, b'x' * 65536)
        session.stage(1, b'')
        self.assertEqual(self.review(session, True, True), 2)
        self.assertEqual(self.a.read_bytes(), b'alpha\n')
        self.assertEqual(self.b.read_bytes(), b'')
        self.assertEqual(third.read_bytes(), b'x' * 65536)

    def test_denials_cancel_pending_approvals(self):
        for invalid in [0, -1, 2, 1, True, 1.0, '1', None]:
            session = changes.Changes([self.a], [self.b])
            session.stage(1, b'valid')
            with self.assertRaises(ValueError):
                session.stage(invalid, b'denied')
            with self.assertRaises(ValueError):
                self.review(session, True)
            self.assertEqual(self.b.read_bytes(), b'beta\n')

    def test_invalid_content(self):
        for invalid in (b'a' * 65537, b'\xfe', 'text', bytearray(b'x'), b'a\0', b'\x1b[0m',
                        b'hello\rbye', b'\x7f', b'Authorization: Bearer synthetic',
                        b'password=example', b'-----BEGIN PRIVATE KEY-----',
                        *[x.encode() for x in ('\u009b', '\u061c', '\u200e', '\u202e', '\u2066',
                                              '\ufeff', '\u200b', '\u2028', '\u2029')]):
            with self.assertRaises(ValueError):
                changes.Changes([], [self.a]).stage(0, invalid)
        self.assertEqual(self.a.read_bytes(), b'alpha\n')

    def test_noop_replay_nonterminal(self):
        session = changes.Changes([], [self.a])
        session.stage(0, self.a.read_bytes())
        self.assertEqual(session.review(), 0)
        with self.assertRaises(ValueError):
            session.stage(0, b'new')
        with self.assertRaises(ValueError):
            session.review()
        for channel in ('stdin', 'stdout'):
            with patch.object(sys, channel, io.StringIO('ja\n')), self.assertRaises(ValueError):
                self.stage(self.a).review()
        self.assertEqual(self.a.read_bytes(), b'alpha\n')

    def test_aliases_and_permissions(self):
        link = self.root / 'alias'
        link.symlink_to(self.a)
        directory = self.root / 'dir'
        directory.symlink_to(self.a.parent, target_is_directory=True)
        fifo = self.root / 'pipe'
        os.mkfifo(fifo)
        for file in (link, directory / self.a.name, fifo, self.root, self.root / 'missing'):
            with self.assertRaises((ValueError, OSError)):
                changes.Changes([], [file])
        with self.assertRaises(ValueError):
            changes.Changes([self.a], [self.file('dup/ALPHA.MD', b'test')])
        self.a.chmod(0o400)
        with self.assertRaises(ValueError):
            changes.Changes([], [self.a])
        self.a.chmod(0o600)
        os.link(self.a, self.root / 'other')
        with self.assertRaises(ValueError):
            changes.Changes([], [self.a])

    def test_reject_changed_file_and_parent(self):
        for mutation in ('path', 'parent', 'mode', 'bytes', 'hardlink', 'symlink'):
            p = self.file(mutation + '/inner/code.rs', b'first')
            session = self.stage(self.a, p)
            if mutation == 'path':
                p.unlink()
                p.write_bytes(b'first')
            elif mutation == 'parent':
                # Dieselbe Datei im selben unmittelbaren Ordner, aber neuer Vorfahr.
                old = self.root / 'saved'
                p.parent.parent.rename(old)
                p.parent.parent.mkdir()
                (old / 'inner').rename(p.parent)
            elif mutation == 'mode':
                p.chmod(0o640)
            elif mutation == 'bytes':
                p.write_bytes(b'other')
            elif mutation == 'hardlink':
                os.link(p, self.root / 'copy')
            else:
                p.unlink()
                p.symlink_to(self.b)
            with self.assertRaises((ValueError, OSError)):
                self.review(session, True, True)
            self.assertEqual(self.a.read_bytes(), b'alpha\n')
            self.assertEqual(self.b.read_bytes(), b'beta\n')

    def test_change_during_review(self):
        session = self.stage(self.a, self.b)

        def answer(file, data):
            if file.path == str(self.b):
                self.a.write_bytes(b'outside')
            return True

        with patch.object(sys.stdin, 'isatty', return_value=True), \
                patch.object(sys.stdout, 'isatty', return_value=True), \
                patch.object(changes, '_ask', side_effect=answer), self.assertRaises(ValueError):
            session.review()
        self.assertEqual(self.a.read_bytes(), b'outside')
        self.assertEqual(self.b.read_bytes(), b'beta\n')

    def test_abort_and_io_failure(self):
        self.assertEqual(self.review(self.stage(self.a, self.b), True, None), 0)
        with patch.object(os, 'fsync', side_effect=[None, OSError('synthetic')]), self.assertRaises(OSError):
            self.review(self.stage(self.a, self.b), True, True)
        for p, expected in ((self.a, b'alpha\n'), (self.b, b'beta\n')):
            self.assertEqual(list(p.parent.iterdir()), [p])
            self.assertEqual(p.read_bytes(), expected)

    def test_atomic_and_selective(self):
        self.a.chmod(0o700)
        with self.a.open('rb') as old:
            self.assertEqual(self.review(self.stage(self.a, self.b), True, False), 1)
            self.assertEqual(old.read(), b'alpha\n')
            self.assertNotEqual(os.fstat(old.fileno()).st_ino, self.a.stat().st_ino)
        self.assertEqual(stat.S_IMODE(self.a.stat().st_mode), 0o700)
        self.assertEqual(self.a.read_bytes(), b'alpha\nnew\n')
        self.assertEqual(self.b.read_bytes(), b'beta\n')

    def terminal(self, answer):
        # Echte kanonische TTY. Der Test sendet erst nach der sichtbaren Rückfrage.
        program = """
import sys
from codex_changes import Changes
s = Changes([], [sys.argv[1]])
s.stage(0, 'rot\\tGrüße\\r\\nEnde'.encode())
print('COUNT', s.review())
"""
        master, slave = pty.openpty()
        try:
            with subprocess.Popen([sys.executable, '-B', '-c', program, self.a], cwd=ROOT,
                                  stdin=slave, stdout=slave, stderr=slave) as child:
                try:
                    output = bytearray()
                    end = time.monotonic() + 8
                    for marker in (b'[ja/Nein/abbrechen]', b'COUNT '):
                        while marker not in output:
                            remaining = max(0, end - time.monotonic())
                            if not select.select([master], [], [], remaining)[0]:
                                self.fail(f'Terminaldialog hängt {output!r}')
                            output.extend(os.read(master, 8192))
                        if marker != b'COUNT ':
                            os.write(master, answer)
                    self.assertEqual(child.wait(timeout=3), 0)
                    return bytes(output)
                finally:
                    if child.poll() is None:
                        child.kill()
        finally:
            os.close(slave)
            os.close(master)

    def test_real_terminal(self):
        self.a = self.file('odd\x1b\u202e/alpha.md', b'alpha\n')
        for answer in (b'\n', b'abbrechen\n', b'yes\n', b'\x04'):
            self.terminal(answer)
            self.assertEqual(self.a.read_bytes(), b'alpha\n')
        output = self.terminal(b'ja\n')
        for marker in (b'--- a/alpha.md', b'+++ b/alpha.md', b'@@ ', b'-alpha', b'+rot\\t',
                       b'\\r', b'Kein Zeilenumbruch'):
            self.assertIn(marker, output)
        self.assertNotIn(b'\x1b', output)
        self.assertNotIn('\u202e'.encode(), output)
        self.assertEqual(self.a.read_bytes(), 'rot\tGrüße\r\nEnde'.encode())
        self.assertEqual(stat.S_IMODE(self.a.stat().st_mode), 0o600)


if __name__ == '__main__':
    unittest.main()
