"""Check the catalogs and rebuild a private lsh with a changed message."""
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

from locales import compile as texts

ROOT = texts.ROOT.parent


class CatalogTests(unittest.TestCase):
    def test_targets_and_references(self):
        domains = {name for domains in texts.TARGETS.values() for name in domains}
        paths = sorted(texts.ROOT.glob('*.json')) + sorted((texts.ROOT / 'de').glob('*.json'))
        self.assertEqual({p.stem for p in paths}, domains)
        aliases = {'agent': 'messages', 'files': 'labels', 'phrases': 'lexicon', 'storage': 'names'}
        used = set()
        for src in ROOT.rglob('*.rs'):
            if src.relative_to(ROOT).parts[0] in ('build', 'data') or src.is_symlink():
                continue
            used.update(re.findall(r'\b([a-z]+)::([A-Z][A-Z_0-9]*)\b', src.read_text('utf-8')))
        for path in paths:
            module = aliases.get(path.stem, path.stem)
            for key in texts.catalog(path):
                self.assertTrue((module, key) in used or (module, key + '_RAW') in used,
                                f'unreferenced {path.name} {key}')
        for domains in texts.TARGETS.values():
            data, count = texts.render(domains)
            self.assertGreater(count, 0)
            self.assertEqual(data.count(b'_LEN: u64'), count)

    def test_invalid_input(self):
        with tempfile.TemporaryDirectory() as name:
            path = Path(name) / 'desktop.json'
            for raw in ('[]', '{}', '{"K":1}', '{"K":""}', '{"K":"a","K":"b"}',
                        '{"a":"x"}', '{"X_LEN":"x"}', '{"X_RAW":"x"}', '{"K":"a\\u0000b"}',
                        '{"K":"\\u001b[0m"}', '{"K":"λ"}', '{"K":{"counted":"x"}}',
                        json.dumps({'TITLE': 'a' * 105})):
                with self.subTest(raw=raw):
                    path.write_text(raw, encoding='utf-8')
                    with self.assertRaises(ValueError):
                        texts.catalog(path)

    def test_encoding_and_lengths(self):
        self.assertEqual(texts.encode('desktop', 'NAME', 'Öffnen'), b'\xd6ffnen')
        self.assertEqual(texts.encode('web', 'HELP_HTML', 'Öffnen'), b'\xc3\x96ffnen')
        self.assertEqual(texts.encode('shell', 'OK', 'OK\r\n'), b'OK\r\n')
        with self.assertRaises(ValueError):
            texts.encode('commands', 'LIST', 'ä')
        with self.assertRaises(ValueError):
            texts.encode('web', 'HELP_HTML', 'ü' * 4097)
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            (root / 'de').mkdir()
            (root / 'de/shell.json').write_text('{"PRINT":"ä\\n"}', encoding='utf-8')
            data, _ = texts.render(['shell'], root)
            self.assertIn(b'PRINT: &[u8; 4] = b"\\xc3\\xa4\\x0a\\x00"', data)
            self.assertIn(b'PRINT_RAW: &[u8; 3] = b"\\xc3\\xa4\\x0a"', data)
            self.assertIn(b'PRINT_LEN: u64 = 3;', data)

    def test_shell_messages(self):
        # Formatting, terminal controls and the path printed by pwd are not translations.
        for filename in ('main.rs', 'run.rs'):
            source = (ROOT / 'linux/shell' / filename).read_text('utf-8')
            literals = re.findall(r'(?:say!\(\s*|msg!\(\s*m\s*,\s*)b"([^"]*)"', source)
            self.assertLessEqual(set(literals), {r'\n\0', r'\x08 \x08\0', r'/project\n\0', r':\0'})

    def test_shell_rebuild(self):
        with tempfile.TemporaryDirectory() as name:
            tmp = Path(name)
            for filename in ('locales/compile.py', 'locales/de/shell.json', 'lang.rs',
                             'linux/shell/main.rs', 'linux/shell/run.rs', 'linux/shell/git.rs',
                             'linux/shell/build.sh', 'linux/shell/start.S'):
                dest = tmp / filename
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / filename, dest)

            def build():
                subprocess.run(['sh', 'linux/shell/build.sh'], cwd=tmp, check=True, timeout=90)
                return (tmp / 'build/linux/lsh').read_bytes()

            path = tmp / 'locales/de/shell.json'
            values = json.loads(path.read_text('utf-8'))
            before = build()
            old = values['SEARCH_FAILED'].encode() + b'\0'
            self.assertIn(old, before)
            values['SEARCH_FAILED'] = 'Katalogprüfung "lsh"\\\n'
            path.write_text(json.dumps(values), encoding='utf-8')
            after = build()
            self.assertNotIn(old, after)
            self.assertIn(values['SEARCH_FAILED'].encode() + b'\0', after)


if __name__ == '__main__':
    unittest.main()
