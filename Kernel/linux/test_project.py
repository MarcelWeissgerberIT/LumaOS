"""Hosttest ohne VM und Netzwerk, mit python3 -B linux/test_project.py ab Kernel."""
import os
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from codex_project import snapshot


class Project(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix='luma-files-')
        self.addCleanup(tmp.cleanup)
        # macOS stellt sein temporäres Verzeichnis teils über /var bereit.
        self.root = Path(tmp.name).resolve()

    def file(self, name, data=b'alpha'):
        p = self.root / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)
        return p

    def reject(self, *paths):
        with self.assertRaises((ValueError, OSError)):
            snapshot(paths)

    def test_wire(self):
        first = self.file('ordner A/Datei.txt', 'Grüße\n'.encode('utf-8'))
        second = self.file('README', b'')
        self.file('anderes.txt', b'unsichtbar')
        self.assertEqual(snapshot([]), b'')
        data = snapshot([first, second])
        self.assertEqual(len(data), 2 * 65616)
        for i, p in enumerate((first, second)):
            name = b'/project/' + p.name.encode('ascii')
            content = p.read_bytes()
            offset = i * 65616
            self.assertEqual(struct.unpack_from('<QQ', data, offset), (len(name), len(content)))
            self.assertEqual(data[offset+16:offset+80], name.ljust(64, b'\0'))
            self.assertEqual(data[offset+80:offset+65616], content.ljust(65536, b'\0'))
        self.assertNotIn(b'unsichtbar', data)
        self.assertNotIn(b'ordner A', data)
        first.write_bytes(b'changed')
        self.assertNotIn(b'changed', data)

    def test_limits(self):
        enough = self.file('x'*54, 'ä'.encode() * 32768)
        data = snapshot([enough])
        self.assertEqual(struct.unpack_from('<QQ', data), (63, 65536))
        self.assertEqual(data[79], 0)
        self.reject(self.file('x'*55))
        self.reject(self.file('long', b'x'*65537))
        files = [self.file(f'part-{i}.rs') for i in range(33)]
        self.assertEqual(len(snapshot(iter(files[:-1]))), 32 * 65616)
        self.reject(*files)

    def test_no_aliases(self):
        p = self.file('a/document.md')
        for invalid in (None, p, str(p), b'path'):
            with self.assertRaises(ValueError):
                snapshot(invalid)
        self.reject(None)
        self.reject(p, p)
        self.reject(p, self.file('b/document.md'))
        self.reject(p, self.file('c/DOCUMENT.md'))
        self.reject(self.root, self.root/'missing')
        self.reject(self.root/'a/../a/document.md')
        for name in ['.env', '.private/main.rs', 'föö.txt', '-bad', 'unsafe name', 'file..ext']:
            self.reject(self.file(name))

    def test_links_and_special_files(self):
        p = self.file('a/b/text.md')
        (self.root/'alias').symlink_to(p)
        (self.root/'other').symlink_to(self.root/'a', target_is_directory=True)
        self.reject(self.root/'alias')
        self.reject(self.root/'other/b/text.md')
        self.reject(p.parent)
        os.link(p, self.root/'hard')
        self.reject(p)
        self.reject(self.root/'hard')
        os.mkfifo(self.root/'pipe')
        with patch.object(os, 'read', side_effect=AssertionError('Spezialdatei gelesen')):
            self.reject(self.root/'pipe')

    def test_content(self):
        for name in ('id_rsa', 'server.key', 'service-account.json', 'AUTH.json',
                     'dev.env.local', 'credentials.ini', 'data.sqlite', 'secret.pem'):
            self.reject(self.file(name))
        for payload in (b'bad\xff', b'binary\0data', b'\x1b[0m', b'-----BEGIN PRIVATE KEY-----',
                        b'Authorization: Bearer synthetic', b'{"api_key":"synthetic"}'):
            self.reject(self.file('ordinary.txt', payload))

    def test_change_during_read(self):
        source = self.file('change.txt')
        read = os.read

        def changing(fd, length):
            data = read(fd, length)
            source.write_bytes(b'new and longer')
            return data

        with patch.object(os, 'read', side_effect=changing):
            self.reject(source)

    def test_swap_before_open(self):
        source = self.file('before.txt')
        other = self.file('private.data')
        original_open = os.open
        swapped = []

        def swapping(name, flags, **kwargs):
            if name == source.name:
                source.unlink()
                source.symlink_to(other)
                swapped.append(True)
            return original_open(name, flags, **kwargs)

        with patch.object(os, 'open', side_effect=swapping), \
                patch.object(os, 'read', side_effect=AssertionError('Datei nach Austausch gelesen')):
            self.reject(source)
        self.assertTrue(swapped)


if __name__ == '__main__':
    unittest.main()
