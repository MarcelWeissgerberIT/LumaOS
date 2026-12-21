"""Check the catalogs and rebuild a private lsh with a changed message."""
import contextlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

from unittest.mock import patch
import launch
from locales import compile as texts, selection

ROOT = texts.ROOT.parent


class CatalogTests(unittest.TestCase):
    def test_targets_and_references(self):
        domains = {name for domains in texts.TARGETS.values() for name in domains}
        paths = sorted(texts.ROOT.glob('*.json')) + sorted((texts.ROOT / 'en').glob('*.json'))
        domains.add('launcher')
        self.assertEqual({p.name for p in (texts.ROOT / 'en').glob('*.json')},
                         {p.name for p in (texts.ROOT / 'de').glob('*.json')})
        self.assertEqual({p.stem for p in paths}, domains)
        aliases = {'agent': 'messages', 'files': 'labels', 'phrases': 'lexicon', 'storage': 'names'}
        used = set()
        for src in ROOT.rglob('*.rs'):
            if src.relative_to(ROOT).parts[0] in ('build', 'data') or src.is_symlink():
                continue
            used.update(re.findall(r'\b([a-z]+)::([A-Z][A-Z_0-9]*)\b', src.read_text('utf-8')))
        for path in paths:
            if path.stem not in texts.FIXED:
                # The renderer supports incomplete translations, but published
                # catalogs must match the complete reference language.
                self.assertEqual(texts.catalog(path).keys(),
                                 texts.catalog(texts.ROOT / 'de' / path.name).keys(), path.name)
            if path.stem == 'launcher':
                continue
            module = aliases.get(path.stem, path.stem)
            for key in texts.catalog(path):
                self.assertTrue((module, key) in used or (module, key + '_RAW') in used,
                                f'unreferenced {path.name} {key}')
        for domains in texts.TARGETS.values():
            data, count = texts.render(domains)
            self.assertGreater(count, 0)
            self.assertEqual(data.count(b'_LEN: u64') + data.count(b': super::entry::Entry = '), count)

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
            (root / 'en').mkdir()
            (root / 'de').mkdir()
            (root / 'en/shell.json').write_text('{"PRINT":"x","HELP":"help"}')
            fallback, _ = texts.render(['shell'], root)
            self.assertIn(b'en_len: 1', fallback)
            self.assertIn(b'de_len: 1', fallback)
            path = root / 'de/shell.json'
            path.write_text('{"PRINT":"ä\\n"}', encoding='utf-8')
            data, _ = texts.render(['shell'], root)
            self.assertIn(b'de: b"\\xc3\\xa4\\x0a\\x00"', data)
            self.assertIn(b'de_len: 3', data)
            self.assertEqual(texts.load_pair(root, 'shell')[1]['HELP'], b'help')
            path.write_text('{"UNKNOWN":"xy"}')
            with self.assertRaisesRegex(ValueError, 'unknown keys'):
                texts.render(['shell'], root)

    def test_first_boot(self):
        with tempfile.TemporaryDirectory() as name:
            disk = Path(name) / 'disk.img'
            self.assertEqual(selection.choose(disk), 'en')
            with patch.object(selection, 'detected', return_value='de'), \
                    patch('builtins.input', side_effect=['unknown', '']), contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(selection.choose(disk, interactive=True), 'de')
            self.assertIsNone(selection.saved(disk))  # Not committed until unlock.
            selection.save(disk, 'de')
            self.assertEqual(selection.choose(disk, interactive=True), 'de')
            self.assertEqual(selection.choose(disk, 'en'), 'en')
            self.assertEqual(selection.saved(disk), 'de')
            with self.assertRaises(ValueError):
                selection.save(disk, 'other')
            path = disk.with_suffix('.language')
            path.write_bytes(b'unknown')
            self.assertEqual(selection.choose(disk), 'en')
            path.unlink()
            disk.write_bytes(b'en\n')
            path.symlink_to(disk)
            self.assertIsNone(selection.saved(disk))
            selection.save(disk, 'de')
            self.assertEqual(disk.read_bytes(), b'en\n')

    def test_detection(self):
        with patch.object(selection.sys, 'platform', 'linux'):
            for tag, language in [('de_CH.UTF-8', 'de'), ('de-AT', 'de'), ('en_DE', 'en'),
                                  ('es_ES', 'en'), ('C', 'en')]:
                with patch.dict(os.environ, {'LANG': tag}, clear=True):
                    self.assertEqual(selection.detected(), language)
            with patch.dict(os.environ, {'LC_MESSAGES': 'de', 'LC_ALL': 'en_US'}, clear=True):
                self.assertEqual(selection.detected(), 'en')
        with patch.object(selection.sys, 'platform', 'darwin'), \
                patch.object(selection.subprocess, 'check_output', return_value='(\n    "de-CH",\n    "en"\n)\n'):
            self.assertEqual(selection.detected(), 'de')

    def test_framed_changes(self):
        with tempfile.TemporaryDirectory() as name:
            disk = Path(name) / 'disk.img'
            events = selection.Updates(disk)
            fake = b'WM LANGUAGE id=0x1\n\x1e0xzz1\x1f' + events.prefix + b'9\x1f'
            self.assertEqual(events.filter(fake), fake)
            self.assertIsNone(selection.saved(disk))
            data = b'a' + events.prefix + b'1\x1fb'
            self.assertEqual(b''.join(events.filter(bytes([i])) for i in data), b'ab')
            self.assertEqual(selection.saved(disk), 'de')
            self.assertEqual(events.filter(events.prefix + b'0\x1f'), b'')
            self.assertEqual(selection.saved(disk), 'en')

    def test_launcher_help(self):
        for opts, expected in (([], 'CLI_LAUNCH'), (['--language', 'de'], 'CLI_LAUNCH')):
            language = 'de' if opts else 'en'
            output = io.StringIO()
            with patch.object(selection, 'saved', side_effect=AssertionError('help read disk')), \
                    contextlib.redirect_stdout(output), self.assertRaises(SystemExit) as exit_code:
                launch.options().parse_args(opts + ['--help'])
            self.assertEqual(exit_code.exception.code, 0)
            self.assertIn(selection.messages(language)[expected], ' '.join(output.getvalue().split()))
        forwarded = ['codex', '--language', 'de', '--help']
        args = launch.options().parse_args(['--run-app', *forwarded])
        self.assertEqual(args.run_app, forwarded)
        self.assertIsNone(args.language)

    def test_shell_messages(self):
        # Formatting, terminal controls and the path printed by pwd are not translations.
        for filename in ('main.rs', 'run.rs'):
            source = (ROOT / 'linux/shell' / filename).read_text('utf-8')
            literals = re.findall(r'(?:say!\(\s*|msg!\(\s*m\s*,\s*)b"([^"]*)"', source)
            self.assertLessEqual(set(literals), {r'\n\0', r'\x08 \x08\0', r'/project\n\0', r':\0'})

    def test_shell_rebuild(self):
        with tempfile.TemporaryDirectory() as name:
            tmp = Path(name)
            for filename in ('locales/compile.py', 'locales/de/shell.json', 'locales/en/shell.json',
                             'locales/entry.rs', 'linux/locale.rs', 'lang.rs',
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
            english = texts.catalog(tmp / 'locales/en/shell.json')['SEARCH_FAILED'] + b'\0'
            self.assertIn(english, before)
            old = values['SEARCH_FAILED'].encode() + b'\0'
            self.assertIn(old, before)
            values['SEARCH_FAILED'] = 'Katalogprüfung "lsh"\\\n'
            path.write_text(json.dumps(values), encoding='utf-8')
            after = build()
            self.assertNotIn(old, after)
            self.assertIn(english, after)
            self.assertIn(values['SEARCH_FAILED'].encode() + b'\0', after)


if __name__ == '__main__':
    unittest.main()
