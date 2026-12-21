"""Check the catalogs and rebuild a private lsh with a changed message."""
import contextlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest

from unittest.mock import patch
import launch
from locales import compile as texts, selection

ROOT = texts.ROOT.parent


class CatalogTests(unittest.TestCase):
    def test_markdown_budget(self):
        names = json.loads((texts.ROOT / 'storage.json').read_text('utf-8'))
        for code in selection.LANGUAGES:
            data = json.loads((texts.ROOT / code / 'agent.json').read_text('utf-8'))
            with self.subTest(language=code):
                # Project and goal files use a 256-byte Text buffer. Even
                # a full-size prompt must leave the final checklist intact.
                plan = data['PLAN_HEADING'] + 'X' * 15 + data['PLAN_TEMPLATE']
                self.assertLessEqual(len(plan.encode()), 256)
                self.assertIn('# ', plan)
                self.assertEqual(plan.count('\n## '), 3)
                for review in (data['STEPS_REVIEW_RESULTS'],
                               data['STEPS_REVIEW_ANSWER'] + max(
                                   names['MODEL'], names['REPLY'], key=len)):
                    steps = (data['STEPS_GOAL'] + 'X' * 128 + data['STEPS_COLLECT']
                             + max(names['MATERIAL'], names['COLLECTION'], key=len)
                             + review + data['STEPS_OPEN_QUESTIONS'])
                    self.assertLessEqual(len(steps.encode()), 256)
                    self.assertEqual(steps.count('\n- [ ] '), 3)

    def test_targets_and_references(self):
        def fields(value):
            return sorted(re.findall(rb'\{[^{}]*\}', value))

        domains = {name for domains in texts.TARGETS.values() for name in domains}
        paths = sorted(texts.ROOT / (name + '.json') for name in texts.FIXED) + sorted((texts.ROOT / 'en').glob('*.json'))
        domains.add('launcher')
        expected = {p.name for p in (texts.ROOT / 'en').glob('*.json')}
        self.assertEqual(selection.LANGUAGES, ('en', 'de', 'zh', 'fr', 'it', 'fi'))
        for code in selection.LANGUAGES:
            self.assertEqual(expected, {p.name for p in (texts.ROOT / code).glob('*.json')}, code)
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
                reference = texts.catalog(path)
                for code in selection.LANGUAGES:
                    locale = texts.catalog(texts.ROOT / code / path.name)
                    self.assertEqual(reference.keys(), locale.keys(), (code, path.name))
                    for key, value in locale.items():
                        self.assertEqual(fields(reference[key]), fields(value), (code, path, key))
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

    def test_display_coverage(self):
        desktop = ROOT.parent / 'Desktop'
        subprocess.run([sys.executable, '-B', str(desktop / 'cjk.py'), '--check'], check=True)
        latin = {int(code) for code in re.findall(r'^ +([0-9]+) => b"', (ROOT / 'typeface.rs').read_text(), re.M)}
        chars = {c for row in texts.LANGUAGES for c in row['name']}
        for domain in (*texts.DISPLAY, 'agent', 'fly'):
            for table in texts.translations(texts.ROOT, domain).values():
                for label in table.values():
                    chars.update(label.decode('utf-8'))
        for c in sorted(chars):
            if 32 < ord(c) < 256:
                for style in (0, 256, 512, 768):
                    self.assertIn(ord(c) + style, latin, (c, style))

    def test_invalid_input(self):
        with tempfile.TemporaryDirectory() as name:
            path = Path(name) / 'desktop.json'
            for raw in ('[]', '{}', '{"K":1}', '{"K":""}', '{"K":"a","K":"b"}',
                        '{"a":"x"}', '{"X_LEN":"x"}', '{"X_RAW":"x"}', '{"K":"a\\u0000b"}',
                        '{"K":"\\u001b[0m"}', '{"K":"\\u202e"}', '{"K":{"counted":"x"}}',
                        json.dumps({'TITLE': 'a' * 105})):
                with self.subTest(raw=raw):
                    path.write_text(raw, encoding='utf-8')
                    with self.assertRaises(ValueError):
                        texts.catalog(path)

    def test_encoding_and_lengths(self):
        self.assertEqual(texts.encode('desktop', 'NAME', 'Öffnen'), b'\xc3\x96ffnen')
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
            fallback = texts.translations(root, 'shell')
            self.assertEqual(list(fallback), list(selection.LANGUAGES))
            self.assertTrue(all(values['PRINT'] == b'x' for values in fallback.values()))
            path = root / 'de/shell.json'
            path.write_text('{"PRINT":"ä\\n"}', encoding='utf-8')
            tables = texts.translations(root, 'shell')
            self.assertEqual(tables['de']['HELP'], b'help')
            values = [table['PRINT'] for table in tables.values()]
            packed = texts.pack(values)
            data, _ = texts.render(['shell'], root)
            self.assertIn(texts.literal(packed).encode(), data)
            self.assertEqual(len(packed), 4 * len(values) + 2 + 4)
            for i, wanted in enumerate(values):
                at, length = struct.unpack_from('<HH', packed, i * 4)
                self.assertEqual(packed[at:at+length+1], wanted + b'\0')
            self.assertEqual(values[1], b'\xc3\xa4\n')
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
                                  ('zh-Hans-CN', 'zh'), ('zh_CN.UTF-8', 'zh'),
                                  ('fr_CA', 'fr'), ('it_IT', 'it'), ('fi_FI', 'fi'),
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
            for i, language in enumerate(selection.LANGUAGES):
                frame = events.prefix + str(i).encode('ascii') + b'\x1f'
                self.assertEqual(events.filter(frame), b'')
                self.assertEqual(selection.saved(disk), language)

    def test_update_requests(self):
        for state, command, expected in [(0, b'C', None), (1, b'P', None), (3, b'P', 80),
                                         (2, b'C', 67), (3, b'Z', None), (1, b'C', 67)]:
            events = selection.Updates(Path('/unused'), state)
            fake = b'\x1e0xnot-a-cookieC\x1f'
            self.assertEqual(events.filter(fake), fake)
            self.assertIsNone(events.request)
            msg = events.prefix + command + b'\x1f'
            for byte in msg:
                events.filter(bytes([byte]))
            self.assertEqual(events.request, expected)
            if expected:
                events.filter(events.prefix + b'C\x1f')
                self.assertEqual(events.request, expected)

    def test_release_labels(self):
        source = (ROOT / 'kernel.rs').read_text('utf-8')
        banner = re.search(r'LumaOS (\d+\.\d+\.\d+) \| AArch64 EL1', source)
        self.assertIsNotNone(banner)
        version = banner[1]
        checker = (ROOT / 'apple/check/main.rs').read_text('utf-8')
        self.assertIn(f'const VERSION: &str = "{version}";', checker)
        for language in selection.LANGUAGES:
            with self.subTest(language=language):
                folder = texts.ROOT / language
                label = f'LumaOS {version}'.encode()
                self.assertEqual(texts.catalog(folder / 'desktop.json')['OS_VERSION'], label)
                boot = texts.catalog(folder / 'boot.json')
                self.assertTrue(boot['TITLE'].startswith(label + b' '))
                for key in ('AIR_SIMULATED', 'AIR_EARLY'):
                    self.assertTrue(boot[key].endswith(b' /   ' + version.encode()))
                for key in ('CLI_LAUNCH', 'CLI_DESKTOP'):
                    self.assertIn(version, selection.messages(language)[key])

    def test_launcher_help(self):
        for language in selection.LANGUAGES:
            opts = [] if language == 'en' else ['--language', language]
            expected = 'CLI_LAUNCH'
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
                             'locales/entry.rs', 'locales/registry.json', 'linux/locale.rs', 'lang.rs',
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
