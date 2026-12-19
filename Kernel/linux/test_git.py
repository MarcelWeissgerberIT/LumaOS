"""Privater Hosttest ab Kernel mit python3 -B linux/test_git.py.

Nur die Erzeugung lokaler Testdaten braucht das Git-Programm.
"""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import codex_git


GIT = shutil.which('git')


@unittest.skipUnless(GIT, 'Git fehlt zum Erzeugen privater Testdaten.')
class Git(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix='luma-git-test-')
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name).resolve()
        self.root = self.base / 'repo'
        self.root.mkdir()
        self.git = self.root / '.git'
        self.env = dict(HOME=str(self.base), PATH=os.defpath, GIT_CONFIG_NOSYSTEM='1',
                        GIT_CONFIG_GLOBAL=os.devnull, GIT_TERMINAL_PROMPT='0', LC_ALL='C')
        self.prepare('init', '-q', '--template=', '-b', 'test/topic')

    def prepare(self, *args, data=b''):
        return subprocess.check_output(
            [GIT, '-c', 'user.name=Test', '-c', 'user.email=test@example.invalid',
             '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=' + os.devnull, *args],
            cwd=self.root, env=self.env, input=data, timeout=15).strip()

    def file(self, name, data):
        file = self.root / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(data)
        self.prepare('add', '--', name)
        return file

    def commit(self):
        self.prepare('commit', '-qm', 'Do not reveal this private message')
        return self.prepare('rev-parse', 'HEAD').decode('ascii')

    def read(self, **items):
        with patch.object(subprocess, 'Popen', side_effect=AssertionError('kein Git-Prozess im Parser')):
            return codex_git.snapshot(self.root, tuple(items.keys()), tuple(items.values()))

    def test_exchanged_root(self):
        import codex_tree
        self.file('a', b'one')
        tree = codex_tree.Tree(self.root, [])
        self.root.rename(self.base / 'other')
        self.root.mkdir()
        self.prepare('init', '-q', '--template=', '-b', 'new')
        self.file('a', b'two')
        with self.assertRaises(ValueError):
            codex_git.snapshot(tree.root, tree.paths, tree.data, expected_root=tree.identity)

    def test_unborn(self):
        state = self.read(new=b'hello')
        self.assertEqual((state.branch, state.head, state.history), ('test/topic', '', b''))
        self.assertEqual(state.entries, {'new': ('?', None)})
        self.file('new', b'')
        state = self.read(new=b'hello')
        self.assertEqual(state.staged, {'new': 'A'})
        self.assertEqual(state.entries, {'new': ('M', b'')})

    def test_index_and_selected_only(self):
        self.file('src/lib.rs', b'plain')
        self.file('src/main.rs', b'first')
        self.file('private', b'never returned')
        first = self.commit()
        self.file('src/main.rs', b'staged')
        self.file('new', b'ok')
        files = {'src/lib.rs': b'plain', 'src/main.rs': b'edited', 'new': b'ok', 'other': b'hi'}
        for ver in (2, 4):
            self.prepare('update-index', '--index-version', str(ver))
            state = self.read(**files)
            self.assertEqual(state.history.decode(), first + '\n')
            self.assertEqual(state.staged, {'src/lib.rs': ' ', 'src/main.rs': 'M',
                                             'new': 'A', 'other': ' '})
            self.assertEqual(state.entries, {'src/lib.rs': (' ', b'plain'),
                                             'src/main.rs': ('M', b'staged'),
                                             'new': (' ', b'ok'), 'other': ('?', None)})
        self.prepare('update-index', '--skip-worktree', 'src/main.rs')
        self.assertEqual(self.read(**files).entries['src/main.rs'], ('!', None))

    def test_pack_and_detached(self):
        versions = []
        ids = []
        for i in range(6):
            versions.append(b'abcdef\n' * 500 + str(i).encode('ascii') + b'\n')
            self.file('notes', versions[-1])
            ids.append(self.commit())
        self.prepare('repack', '-adf')
        self.prepare('prune-packed')
        self.prepare('pack-refs', '--all')
        self.assertFalse((self.git / 'refs/heads/test/topic').exists())
        self.assertTrue(list((self.git / 'objects/pack').glob('*.idx')))
        for commit, previous in zip(ids, versions):
            self.prepare('read-tree', commit)
            state = self.read(notes=b'local')
            self.assertEqual(state.entries, {'notes': ('M', previous)})
            self.assertEqual(state.branch, 'test/topic')
            self.assertEqual(state.head, ids[-1])
            self.assertEqual(state.history.decode().splitlines(), ids[::-1])
            self.assertEqual(state.staged['notes'], ' ' if commit == ids[-1] else 'M')
        self.prepare('checkout', '--detach', '-qf', ids[0])
        self.assertEqual(self.read().branch, 'HEAD')
        pack = next((self.git / 'objects/pack').glob('*.pack'))
        corrupt = pack.read_bytes()[:-1]
        pack.unlink()
        pack.write_bytes(corrupt)
        state = self.read(notes=b'local')
        self.assertEqual((state.history, state.entries, state.staged),
                         (b'', {'notes': ('M', None)}, {'notes': '!'}))

    def test_no_sensitive_text(self):
        blocked = (b'password=example', b'\xff', b'\x1b]danger', b'a\0b', b'X' * 65537,
                   b'no\rrewrite', 'a\u2066b'.encode('utf-8'), b'sk-' + b'X' * 32)
        for i, contents in enumerate(blocked):
            self.file('a' + str(i), contents)
        state = self.read(**{'a' + str(i): b'ok' for i in range(len(blocked))})
        self.assertEqual(set(state.entries.values()), {('M', None)})
        for candidate in ('../outside', '.git/config', '/file', 'src/.hidden',
                          'secret.key', 'x//y', 'a\x00b', 'a' * 201):
            with self.assertRaises(ValueError):
                self.read(**{candidate: b''})

    def test_no_links_and_no_external_files(self):
        self.file('alpha', b'test')
        head = self.commit()
        for item in ('HEAD', 'index', 'refs', 'refs/heads', 'refs/heads/test/topic', ''):
            source = self.git / item
            old = self.base / 'moved'
            source.rename(old)
            source.symlink_to(old)
            with self.assertRaises(ValueError):
                self.read(alpha=b'x')
            source.unlink()
            old.rename(source)
        target = self.base / 'outside'
        (self.git / 'objects').rename(target)
        (self.git / 'objects').symlink_to(target)
        state = self.read(alpha=b'x')
        self.assertEqual(state.head, head)
        self.assertEqual(state.history, b'')
        self.assertEqual(state.entries['alpha'], ('M', None))
        (self.git / 'objects').unlink()
        (self.git / 'objects/info').mkdir(parents=True)
        (self.git / 'objects/info/alternates').write_text(str(target) + '\n')
        (self.git / 'config').write_text('[include]\npath = /outside\n')
        self.assertEqual(self.read(alpha=b'x').entries['alpha'], ('M', None))

    def test_invalid_metadata(self):
        self.file('a', b'content')
        index = self.git / 'index'
        raw = index.read_bytes()
        for broken in (raw[:-1], raw[:15], raw[:8] + bytes(8), bytes(64)):
            index.write_bytes(broken)
            with self.assertRaises(ValueError):
                self.read(a=b'ok')
        # Gültige Prüfsumme, aber eine unbekannte verpflichtende Erweiterung.
        bad = raw[:-20] + b'link' + bytes(4)
        index.write_bytes(bad + hashlib.sha1(bad, usedforsecurity=False).digest())
        with self.assertRaises(ValueError):
            self.read(a=b'ok')
        index.write_bytes(raw)
        for ref in ('../../outside', '.hidden', 'x\nother', 'x//y', 'x.lock', 'A' * 241):
            (self.git / 'HEAD').write_text('ref: refs/heads/' + ref + '\n')
            with self.assertRaises(ValueError):
                self.read(a=b'ok')

    def test_conflict_and_intent(self):
        ours = self.prepare('hash-object', '-w', '--stdin', data=b'local')
        theirs = self.prepare('hash-object', '-w', '--stdin', data=b'other')
        self.prepare('update-index', '--index-info',
                     data=b'100644 ' + ours + b' 2\tmerge\n100644 ' + theirs + b' 3\tmerge\n')
        (self.root / 'pending').write_bytes(b'draft')
        self.prepare('add', '--intent-to-add', 'pending')
        state = self.read(merge=b'local', pending=b'draft')
        self.assertEqual(state.entries, {'merge': ('!', None), 'pending': ('!', None)})
        self.assertEqual(state.staged, {'merge': '!', 'pending': '!'})

    def test_bound_and_verify_objects(self):
        self.file('a', b'content')
        digest = hashlib.sha1(b'blob 7\0content', usedforsecurity=False).hexdigest()
        file = self.git / 'objects' / digest[:2] / digest[2:]
        file.unlink()
        for raw in (b'bad', zlib.compress(b'blob 3\0bad'),
                    zlib.compress(b'blob 7\0content') + b'x', zlib.compress(bytes(4 * 1024**2))):
            file.write_bytes(raw)
            self.assertEqual(self.read(a=b'new').entries['a'], ('M', None))

    def test_project_limits(self):
        baseline = b'q' * 65536
        oid = self.prepare('hash-object', '-w', '--stdin', data=baseline)
        paths = ['docs/file%04d' % i for i in range(1024)]
        records = b''.join(b'100644 ' + oid + b'\t' + name.encode() + b'\n' for name in paths)
        self.prepare('update-index', '--index-info', data=records)
        items = dict.fromkeys(paths, b'new')
        state = self.read(**items)
        self.assertEqual(len(state.entries), 1024)
        self.assertEqual(sum(len(old or b'') for _, old in state.entries.values()), 16 << 20)
        self.assertEqual(state.entries[paths[255]], ('M', baseline))
        self.assertEqual(state.entries[paths[256]], ('M', None))
        self.assertEqual(state.entries[paths[-1]], ('M', None))
        self.assertEqual(state.staged[paths[-1]], 'A')
        for invalid in (dict(items, extra=b''), dict.fromkeys(paths[:257], baseline),
                        {'excess': baseline + b'x'}):
            with self.assertRaises(ValueError):
                self.read(**invalid)


if __name__ == '__main__':
    unittest.main()
