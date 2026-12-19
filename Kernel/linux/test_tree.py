"""Temporäre Projekte. Aus Kernel mit python3 -B linux/test_tree.py starten."""
import contextlib
import io
import os
from pathlib import Path
import stat
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import codex_tree as tree


@contextlib.contextmanager
def terminal(*answers):
    inp, out = io.StringIO(''.join(answers)), io.StringIO()
    with patch.object(sys, 'stdin', inp), patch.object(sys, 'stdout', out), \
            patch.object(inp, 'isatty', return_value=True), patch.object(inp, 'fileno', return_value=0), \
            patch.object(out, 'isatty', return_value=True), patch.object(tree.termios, 'tcflush'):
        yield out


class ProjectTest(unittest.TestCase):
    def setUp(self):
        private = tempfile.TemporaryDirectory(prefix='luma-tree-')
        self.addCleanup(private.cleanup)
        self.root = Path(private.name).resolve() / 'sample'
        self.root.mkdir()

    def file(self, path, data=b'original\n', mode=0o600):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(data)
        file.chmod(mode)
        return file

    def test_select(self):
        self.file('b/main.rs')
        self.file('a/main.rs', 'Grüße\r\n'.encode(), 0o700)
        self.file('README', b'')
        for path in ('.git/config', '.hidden', 'a/.b/code', 'build/a', 'target/b', 'vEnV/c',
                     'node_modules/lib/d', 'secret.yml', 'a/api-key.toml', 'a/credentials/key',
                     'b/env', 'funny name', 'file..ext', 'x.', 'x' * 55, 'täuschung', 'z\x1b'):
            self.file(path)
        for i, data in enumerate((b'password=example', b'Authorization: Bearer synthetic',
                                  b'-----BEGIN PRIVATE KEY-----', b'\xff', b'x\0', b'\x1b[0m',
                                  b'x' * 65537, b'\r', '\u202e'.encode())):
            self.file('text' + str(i), data)
        project = tree.Tree(self.root, ['b/main.rs', 'a/main.rs'])
        self.assertEqual(project.root, self.root)
        self.assertEqual(project.paths, ('README', 'a/main.rs', 'b/main.rs'))
        self.assertEqual(project.data, (b'', 'Grüße\r\n'.encode(), b'original\n'))
        self.assertEqual(project.modes, (False, True, False))
        self.assertEqual((project.count, project.mask, project.skipped), (3, 6, 26))
        with terminal('ja\n') as output:
            self.assertTrue(project.confirm())
        text = output.getvalue()
        for name in project.paths:
            self.assertIn(name, text)
        for marker in ('3 Dateien', '18 Bytes', '2 Schreibfreigaben', '26 Einträge', 'Nur lesen',
                       '+x', 'Änderungsvorschlag'):
            self.assertIn(marker, text)
        for marker in ('\x1b', 'original', 'Grüße', 'credentials', 'password'):
            self.assertNotIn(marker, text)

    def test_links_and_special_files(self):
        regular = self.file('a/file')
        link = self.root / 'link'
        link.symlink_to(regular)
        other = self.root / 'alias'
        other.symlink_to(regular.parent)
        os.link(self.file('hard'), self.root / 'hard2')
        os.mkfifo(self.root / 'pipe')
        project = tree.Tree(self.root, [])
        self.assertEqual(project.paths, ('a/file',))
        self.assertEqual(project.skipped, 5)
        for invalid in ('hard', 'link', 'hard2', 'alias/file', 'pipe'):
            with self.assertRaises((ValueError, OSError)):
                tree.Tree(self.root, [invalid])
        for invalid in (link, other, regular, other / '..', self.root / '..', regular.parent / '../a'):
            with self.assertRaises((ValueError, OSError)):
                tree.Tree(invalid, [])

    def test_exact_write_list(self):
        self.file('x.txt')
        self.file('y.txt', mode=0o400)
        self.file('z.txt', b'password=example')
        for invalid in ('x.txt', ['x.txt'] * 2, ['/x.txt'], [str(self.root / 'x.txt')], ['X.txt'],
                        ['./x.txt'], ['x.txt/'], ['a//b'], ['../x.txt'], ['a/../x.txt'], ['y.txt'],
                        ['z.txt'], ['gone'], ['.hidden'], [b'x.txt'], [None]):
            with self.assertRaises(ValueError):
                tree.Tree(self.root, invalid)
        names = [f'f{i:03}' for i in range(40)]
        for path in names:
            self.file(path)
        with self.assertRaises(ValueError):
            tree.Tree(self.root, names[:33])
        self.assertEqual(tree.Tree(self.root, names[-32:]).mask, ((1 << 32) - 1) << 8)

    def test_abort_before_release(self):
        f = self.file('x')
        for answer in ('', '\n', 'yes\n', 'ja', 'Nein\n'):
            project = tree.Tree(self.root, ['x'])
            with self.assertRaises(ValueError):
                project.stage(0, b'denied')
            with terminal(answer):
                self.assertFalse(project.confirm())
                with self.assertRaises(ValueError):
                    project.confirm()
                with self.assertRaises(ValueError):
                    project.review()
        with patch.object(sys, 'stdin', io.StringIO('ja\n')):
            self.assertFalse(tree.Tree(self.root, []).confirm())
        project = tree.Tree(self.root, ['x'])
        f.write_bytes(b'changed')
        with terminal('ja\n'), self.assertRaises(ValueError):
            project.confirm()

    def test_nested_edits(self):
        a = self.file('a/n', mode=0o700)
        b = self.file('b/n')
        project = tree.Tree(self.root, ['b/n', 'a/n'])
        with terminal('ja\n', 'nein\n', 'ja\n') as output:
            self.assertTrue(project.confirm())
            project.stage(1, b'new b\n')
            project.stage(0, b'new a\n')
            self.assertEqual(project.review(), 1)
            with self.assertRaises(ValueError):
                project.review()
        for marker in ('--- a/a/n', '+++ b/b/n', 'a/n übernehmen?', 'b/n übernehmen?'):
            self.assertIn(marker, output.getvalue())
        self.assertEqual(a.read_bytes(), b'original\n')
        self.assertEqual(b.read_bytes(), b'new b\n')
        self.assertEqual(stat.S_IMODE(b.stat().st_mode), 0o600)
        project = tree.Tree(self.root, ['a/n'])
        with terminal('ja\n'):
            project.confirm()
            project.stage(0, b'other\n')
            with self.assertRaises(ValueError):
                project.stage(1, b'unapproved\n')
            with self.assertRaises(ValueError):
                project.review()
        self.assertEqual(a.read_bytes(), b'original\n')

    def test_conflict_after_confirmation(self):
        a = self.file('a/file')
        b = self.file('b/file')
        project = tree.Tree(self.root, ['a/file', 'b/file'])
        with terminal('ja\n', 'ja\n', 'ja\n'):
            project.confirm()
            project.stage(0, b'other')
            project.stage(1, b'other')
            moved = self.root / 'renamed'
            b.parent.rename(moved)
            b.parent.mkdir()
            (moved / 'file').rename(b)
            with self.assertRaises(ValueError):
                project.review()
        self.assertEqual(a.read_bytes(), b.read_bytes())
        self.assertEqual(a.read_bytes(), b'original\n')

    def test_collision_and_scan_race(self):
        # Auch auf Dateisystemen testen, die diese Kombination nicht anlegen können.
        local = self.file('Test')
        fake = [SimpleNamespace(name='Test'), SimpleNamespace(name='test')]
        with patch.object(os, 'scandir', return_value=contextlib.nullcontext(fake)), \
                self.assertRaises(ValueError):
            tree.Tree(self.root, [])
        reader = tree._read

        def replaced(fd, name, info):
            local.rename(self.root / 'saved')
            self.file('Test', b'other')
            return reader(fd, name, info)

        with patch.object(tree, '_read', replaced), self.assertRaises(ValueError):
            tree.Tree(self.root, [])

    def test_boundaries(self):
        name = '/'.join(['a' * 49] * 3 + ['b' * 50])
        self.assertEqual(len(name), 200)
        self.file(name, b'x' * 65536)
        self.file(name + 'x')
        self.assertEqual(tree.Tree(self.root, [name]).paths, (name,))
        with patch.object(tree, 'MAX_ENTRIES', 3), self.assertRaises(ValueError):
            tree.Tree(self.root, [])
        with patch.object(tree, 'MAX_SCAN', 65535), self.assertRaises(ValueError):
            tree.Tree(self.root, [])
        self.file('dir/' * 33 + 'n')
        with self.assertRaises(ValueError):
            tree.Tree(self.root, [])

    def test_no_truncation(self):
        for i in range(1024):
            self.file(f'src/f{i:04}', b'')
        project = tree.Tree(self.root, ['src/f1023'])
        self.assertEqual(project.count, 1024)
        self.assertEqual(project.mask, 1 << 1023)
        self.file('extra')
        with self.assertRaises(ValueError):
            tree.Tree(self.root, [])

    def test_byte_budget(self):
        # Prüft exakt die Grenze und das erste Byte darüber ohne 16 MiB Testdaten.
        self.file('one', b'123')
        self.file('two', b'45')
        self.assertEqual(tree.MAX_TOTAL, 16 * 1024 ** 2)
        with patch.object(tree, 'MAX_TOTAL', 5):
            self.assertEqual(tree.Tree(self.root, []).count, 2)
            self.file('extra', b'6')
            with self.assertRaises(ValueError):
                tree.Tree(self.root, [])


if __name__ == '__main__':
    unittest.main()
