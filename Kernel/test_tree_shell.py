"""Offline-Gasttest nach sh build.sh mit python3 -B test_tree_shell.py.

Git erzeugt ausschließlich die private Testvorlage. Während der lsh-Sitzung
darf auf dem Host nur QEMU ohne Netzwerkkarte starten.
"""
import io
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from unittest.mock import patch

import boot
import codex
import codex_changes
import codex_tree


TARGET = 'src/a.txt'
BASE = b'Indexzeile\n'
BEFORE = b'Arbeitskopie Fundwort\n'
AFTER = 'Neue Zeile\nGrüße aus lsh\n'.encode()


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def fixture(tmp):
    root = tmp / 'probe'
    root.mkdir()
    empty = tmp / 'empty'
    empty.mkdir()
    binary = shutil.which('git')
    require(binary, 'Git für das lokale Testprojekt fehlt.')
    env = dict(PATH=os.defpath, HOME=str(tmp), XDG_CONFIG_HOME=str(tmp),
               GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_SYSTEM=os.devnull,
               GIT_CONFIG_NOSYSTEM='1', GIT_ATTR_NOSYSTEM='1', GIT_TEMPLATE_DIR=str(empty),
               GIT_TERMINAL_PROMPT='0', GIT_ALLOW_PROTOCOL='', GIT_CEILING_DIRECTORIES=str(tmp),
               GIT_AUTHOR_DATE='2000-01-01T00:00:00Z', GIT_COMMITTER_DATE='2000-01-01T00:00:00Z',
               LC_ALL='C')

    def git(*args):
        return subprocess.check_output(
            [binary, '-c', 'core.hooksPath=' + str(empty), '-c', 'core.fsmonitor=false',
             '-c', 'core.autocrlf=false', '-c', 'gc.auto=0', '-c', 'user.name=Luma Test',
             '-c', 'user.email=luma@example.invalid', *args],
            cwd=root, env=env, stdin=subprocess.DEVNULL, timeout=15).decode('ascii').strip()

    files = {f'notes/n{i:02}.txt': f'Notiz {i}\n'.encode() for i in range(40)}
    files['notes/n00.txt'] = b'x' * 8191 + 'Ö Ende\r\n'.encode()
    files['notes/n01.txt'] = b'y' * 8191 + b'\r\nCRLF\r\n'
    files.update({'docs/a.txt': b'Lesen\nFundwort in docs\n', TARGET: BASE})
    for path, data in files.items():
        file = root / path
        file.parent.mkdir(exist_ok=True)
        file.write_bytes(data)
    git('init', '-q', '-b', 'probe')
    git('add', '--', 'notes', 'docs', 'src')
    git('commit', '-q', '-m', 'Lokale Testbasis')
    head = git('rev-parse', 'HEAD')
    files[TARGET] = BEFORE
    files['staged.txt'] = b'Nur Index\n'
    files['untracked.txt'] = b'Nur Arbeitsbaum\n'
    for name in (TARGET, 'staged.txt', 'untracked.txt'):
        (root / name).write_bytes(files[name])
    git('add', '--', 'staged.txt')
    (root / '.hidden').write_bytes(b'Unsichtbar\n')
    (root / 'build').mkdir()
    (root / 'build/a.txt').write_bytes(b'Nicht freigegeben\n')
    return root, files, head


def session(root, files, commands, replacement, accept, *, git=True):
    disk = root.parent / 'absent.img'
    args = ['shell', '--language', 'de', '--project', str(root), '--write', TARGET]
    options = codex.options().parse_args(args + (['--git'] if git else []))
    require(not options.online and not disk.exists(), 'Unerwartetes Laufwerk oder Online-Zugriff.')
    paths = tuple(sorted(files))
    index = paths.index(TARGET)
    require(index > 32, 'Das Testziel muss jenseits der ersten 32 Einträge liegen.')
    target = root / TARGET
    original = target.stat()
    confirm_tree = codex_tree.Tree.confirm
    confirmed = reviewed = False
    replies = []
    steps = [*commands, ('exit', None)]

    def unchanged():
        return os.path.samestat(target.lstat(), original) and target.read_bytes() == files[TARGET]

    def confirm(tree):
        nonlocal confirmed
        require(not confirmed and tree.root == root and tree.paths == paths and tree.mask == 1 << index
                and tree.data == tuple(files[p] for p in paths) and unchanged(),
                'Unerwartete Projektauswahl. Keine Freigabe.')
        # Den echten Freigabedialog ausschließlich für die geprüfte Vorlage beantworten.
        inp, out = io.StringIO('ja\n'), io.StringIO()
        with patch.object(sys, 'stdin', inp), patch.object(sys, 'stdout', out), \
                patch.object(inp, 'isatty', return_value=True), patch.object(inp, 'fileno', return_value=0), \
                patch.object(out, 'isatty', return_value=True), patch.object(codex_tree.termios, 'tcflush'):
            confirmed = confirm_tree(tree)
        require(confirmed and all(p in out.getvalue() for p in paths), 'Freigabeliste unvollständig.')
        return True

    def review(file, data):
        nonlocal reviewed
        require(confirmed and not reviewed and len(replies) == len(steps) and file.path == str(target)
                and file.before == files[TARGET] and data == replacement and unchanged(),
                'Unerwarteter Änderungsvorschlag. Keine Übernahme.')
        reviewed = True
        return accept

    def question(prompt):
        require(confirmed and not reviewed and unchanged(), 'Verfrühte Änderung der Hostdatei.')
        # Die erste VM installiert lsh im temporären eigenen Volume.
        require(boots == 1 + len(replies), 'Jeder Befehl muss einen eigenen Gast starten.')
        require(prompt == 'lsh /project $ ' and len(replies) < len(steps),
                'Unerwartete Eingabeaufforderung der Shell.')
        command = steps[len(replies)][0]
        replies.append([])
        return command

    def display(text):
        if replies:
            replies[-1].append(text)

    emulator, popen = boot.emulator(), subprocess.Popen
    boots = 0

    def guest(argv, *args, **kwargs):
        nonlocal boots
        require(confirmed and isinstance(argv, list) and argv[0] == emulator
                and not kwargs.get('shell') and kwargs.get('executable') is None
                and '-netdev' not in argv and '-nic' in argv and argv[argv.index('-nic') + 1] == 'none',
                'Nur ein lokaler QEMU-Gast ohne Netzwerk darf starten.')
        boots += 1
        return popen(argv, *args, **kwargs)

    def forbidden(*args):
        raise RuntimeError('Kein Zugriff auf Kennwörter oder Anmeldedaten im Shelltest.')

    with patch.object(codex_tree.Tree, 'confirm', confirm), patch.object(codex_changes, '_ask', review), \
            patch.object(sys.stdin, 'isatty', return_value=True), patch.object(sys.stdout, 'isatty', return_value=True), \
            patch.object(subprocess, 'Popen', guest):
        code = codex.start(options, disk=disk, password=forbidden, prompt=forbidden,
                           question=question, display=display)
    require(code == 0 and not disk.exists() and reviewed and len(replies) == len(steps),
            'Shellsitzung unvollständig oder Laufwerk angelegt.')
    require(boots == len(commands) + 1, 'Unerwartete Anzahl von Gaststarts.')
    for (command, expected), output in zip(commands, replies):
        actual = '\n'.join(output).rstrip('\n')
        require(actual == expected, f'Falsche Gastantwort auf {command!r} {actual[:320]!r}')
    if accept:
        files[TARGET] = replacement
    require(all((root / p).read_bytes() == data for p, data in files.items()),
            'Unveränderte oder nicht freigegebene Datei überschrieben.')
    return boots


def diff(text):
    lines = text.decode().splitlines()
    return ('diff --git a/src/a.txt b/src/a.txt\n--- a/src/a.txt\n+++ b/src/a.txt\n'
            f'@@ -1,1 +1,{len(lines)} @@\n-Indexzeile\n' + '\n'.join('+' + s for s in lines))


def main():
    with tempfile.TemporaryDirectory(prefix='luma-shell-tree-') as name:
        root, files, head = fixture(Path(name).resolve())
        index = (root / '.git/index').read_bytes()
        branch = (root / '.git/refs/heads/probe').read_bytes()
        paths = sorted(files)
        invalid = 'Fehler: Befehl ungueltig. Hilfe mit help.'
        missing = 'Fehler: Pfad nicht freigegeben.'
        commands = [
            ('pwd', '/project'),
            ('ls', 'docs/\nnotes/\nsrc/\nstaged.txt\nuntracked.txt'),
            ('ls src', 'a.txt'),
            ('find', '\n'.join(paths)),
            ('grep Fundwort', 'docs/a.txt:2:Fundwort in docs\nsrc/a.txt:1:Arbeitskopie Fundwort'),
            ('grep Fundwort docs/a.txt', 'docs/a.txt:2:Fundwort in docs'),
            ('cat src/a.txt', BEFORE.decode().rstrip()),
            ('cat notes/n00.txt 1', 'x' * 8191),
            ('cat notes/n00.txt 2', 'Ö Ende'),
            ('cat notes/n01.txt 2', '\nCRLF'),
            ('cat notes/n01.txt 3', 'Fehler: Seite fehlt.'),
            ('cat notes/n01.txt 0', invalid),
            ('cat .git/HEAD', missing),
            ('cat ../absent.img', missing),
            ('uname', invalid),
            ('git --version', invalid),
            ('git branch', '* probe'),
            ('git rev-parse HEAD', head),
            ('git log --oneline', head),
            ('git status --short', ' M src/a.txt\nA  staged.txt\n?? untracked.txt'),
            ('git ls-files', '\n'.join(p for p in paths if p != 'untracked.txt')),
            ('git diff src/a.txt', diff(BEFORE)),
            ('write docs/a.txt verweigert', 'Fehler: Keine Schreibfreigabe.'),
            ('cat docs/a.txt', 'Lesen\nFundwort in docs'),
            ('write src/a.txt Neue Zeile', 'OK'),
            ('append src/a.txt Grüße aus lsh', 'OK'),
            ('cat src/a.txt', AFTER.decode().rstrip()),
            ('git diff src/a.txt', diff(AFTER)),
        ]
        boots = session(root, files, commands, AFTER, True)
        # Ein neuer Dialog muss die übernommene Fassung sehen. Diesmal ablehnen.
        boots += session(root, files, [('cat src/a.txt', AFTER.decode().rstrip()),
                                      ('git diff src/a.txt', diff(AFTER)),
                                      ('write src/a.txt verwerfen', 'OK')], b'verwerfen\n', False)
        require((root / '.git/index').read_bytes() == index
                and (root / '.git/refs/heads/probe').read_bytes() == branch,
                'Index oder Branch wurde verändert.')
        # Alle 1024 Indizes und 16 MiB. Der letzte Text benötigt wegen
        # eines UTF-8-Zeichens an der Grenze eine neunte Seite.
        full = root.parent / 'full'
        (full / 'src').mkdir(parents=True)
        large = b'x' * 65536
        files = {f'f{i:04}.txt': large if i < 255 else b'' for i in range(1023)}
        files[TARGET] = (b'x' * 8191 + 'Ö'.encode()).ljust(65535, b'y') + b'z'
        for path, data in files.items():
            (full / path).write_bytes(data)
        require(len(files) == 1024 and sum(map(len, files.values())) == 16 << 20,
                'Projektgröße für den Grenztest stimmt nicht.')
        boots += session(full, files, [
            ('git status', 'Fehler: Git ist nicht freigegeben.'),
            ('cat src/a.txt 9', 'z'),
            ('append src/a.txt gross', 'Fehler: Mehr als 64 KiB.'),
            ('write src/a.txt Ende', 'OK'),
            ('cat src/a.txt', 'Ende'),
        ], b'Ende\n', True, git=False)
        print(f'TREE SHELL PASS · {boots} Offline-Gaststarts, Git, 1024 Texte, 16 MiB, selektive Übernahme.')


if __name__ == '__main__':
    main()
