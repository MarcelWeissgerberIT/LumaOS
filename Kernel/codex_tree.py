"""Begrenzte Projektaufnahme für eine Sitzung, mit expliziter TTY-Freigabe.

Nur relative Pfade und die bereits geprüften Bytes werden übergeben. Ein
ausgeschlossener Ordner zählt als ein übersprungener Eintrag. Der Filter
erkennt häufige Geheimnisformate, aber keine beliebigen vertraulichen Texte.
"""
import os
from pathlib import Path
import stat
import sys
import termios

import codex_changes as changes
import codex_project as project


MAX_FILES = 1024
MAX_TOTAL = 16 << 20
MAX_PATH = 200
MAX_ENTRIES = 16384
MAX_DEPTH = 32
MAX_SCAN = 64 << 20
GENERATED = frozenset({
    '__pycache__', 'node_modules', 'target', 'build', 'venv', 'dist', 'out',
    'coverage', 'vendor', 'cache', 'generated', 'tmp', 'bower_components',
})


def _name(part):
    return (project.NAME.fullmatch(part) and '..' not in part and not part.endswith('.')
            and not project.SENSITIVE.search(part))


def _path(value):
    try:
        raw = os.fspath(value)
    except TypeError:
        raise ValueError('Ein Pfad muss eine Zeichenkette oder ein Pfadobjekt sein.') from None
    if not isinstance(raw, str) or not raw or '\0' in raw:
        raise ValueError('Ungültiger Projektpfad.')
    return raw


def _writes(paths):
    if not isinstance(paths, (tuple, list)) or len(paths) > project.MAX_FILES:
        raise ValueError('Höchstens 32 relative Schreibpfade angeben.')
    selected = set()
    for path in paths:
        name = _path(path)
        if (len(name) > MAX_PATH or not all(_name(part) for part in name.split('/'))
                or name in selected):
            raise ValueError('Bitte eindeutige, relative Schreibpfade im Projekt angeben.')
        selected.add(name)
    return selected


def _read(fd, name, info):
    """Der Scan und seine Aufnahme müssen dieselbe verankerte Datei sehen."""
    expected = changes._identity(info)
    flags = changes._FLAGS | os.O_RDONLY | os.O_NONBLOCK | os.O_NOCTTY
    with os.fdopen(os.open(name, flags, dir_fd=fd), 'rb') as current:
        if changes._identity(os.fstat(current.fileno())) != expected:
            raise ValueError(changes._CONFLICT)
        data = current.read(info.st_size + 1)
        if (len(data) != info.st_size or changes._identity(os.fstat(current.fileno())) != expected
                or changes._identity(changes._stat(fd, name)) != expected):
            raise ValueError(changes._CONFLICT)
    return data


class Tree(changes._Review):
    """Einmalige Aufnahme. Erst nach confirm() == True an den Gast übergeben."""

    def __init__(self, root, writes):
        selected = _writes(writes)
        # Niemals resolve() verwenden. Auch ein Link in einem Vorfahren ist tabu.
        self.root = Path(_path(root)).absolute()
        parts = self.root.parts[1:]
        if (not parts or any(part.startswith('.') for part in parts)
                or self.root.name.lower() in GENERATED or project.SENSITIVE.search(self.root.name)):
            raise ValueError('Bitte einen sichtbaren Projektordner angeben.')
        self.skipped = self._entries = self._scanned = self._size = 0
        self._asked = False
        records = {}
        with changes._parent('/', [*parts, None]) as (fd, chain):
            self.identity = chain[-1][:2]
            self._walk(fd, '', chain, 0, selected, records)
        with changes._parent('/', [*parts, None]) as (_, current):
            if current != chain:
                raise ValueError(changes._CONFLICT)
        if selected.difference(records):
            raise ValueError('Schreibziel fehlt oder wurde bei der Prüfung ausgeschlossen.')
        self.paths = tuple(sorted(records))
        self.count = len(self.paths)
        self.data = tuple(records[p][0] for p in self.paths)
        self.modes = tuple(records[p][1] for p in self.paths)
        targets = {i: records[p][2] for i, p in enumerate(self.paths) if p in selected}
        super().__init__(targets, enabled=False)

    def _walk(self, fd, prefix, chain, depth, selected, records):
        if depth > MAX_DEPTH:
            raise ValueError('Projekt überschreitet 32 Verzeichnisebenen.')
        seen = set()
        with os.scandir(fd) as entries:
            for entry in entries:
                self._entries += 1
                if self._entries > MAX_ENTRIES:
                    raise ValueError('Zu viele Einträge für die Projektprüfung.')
                name = entry.name
                relative = prefix + name
                if len(relative) > MAX_PATH or not _name(name):
                    self.skipped += 1
                    continue
                if name.lower() in seen:
                    raise ValueError('Projektpfade müssen auch ohne Großschreibung eindeutig sein.')
                seen.add(name.lower())
                info = changes._stat(fd, name)
                if info.st_dev != chain[-1][0]:
                    self.skipped += 1
                elif stat.S_ISDIR(info.st_mode):
                    if name.lower() in GENERATED:
                        self.skipped += 1
                        continue
                    identity = changes._directory(info)
                    child = os.open(name, changes._DIR, dir_fd=fd)
                    try:
                        if changes._directory(os.fstat(child)) != identity:
                            raise ValueError(changes._CONFLICT)
                        self._walk(child, relative + '/', chain + [identity], depth + 1, selected, records)
                        if changes._directory(changes._stat(fd, name)) != identity:
                            raise ValueError(changes._CONFLICT)
                    finally:
                        os.close(child)
                elif (not stat.S_ISREG(info.st_mode) or info.st_nlink != 1
                      or info.st_size > project.MAX_BYTES):
                    self.skipped += 1
                else:
                    self._scanned += info.st_size
                    if self._scanned > MAX_SCAN:
                        raise ValueError('Mehr als 64 MiB Prüfdaten im Projekt.')
                    data = _read(fd, name, info)
                    try:
                        changes._text(data)
                    except ValueError:
                        self.skipped += 1
                        continue
                    self._size += len(data)
                    if self._size > MAX_TOTAL or len(records) >= MAX_FILES:
                        raise ValueError('Höchstens 1024 Textdateien und 16 MiB pro Projekt.')
                    target = None
                    if relative in selected:
                        target = changes._File(str(self.root / relative), label=relative)
                        if target.parents != chain or target.original != changes._identity(info):
                            raise ValueError(changes._CONFLICT)
                        target.before = data
                    records[relative] = data, bool(info.st_mode & 0o111), target

    def confirm(self) -> bool:
        if self._asked:
            raise ValueError('Projektfreigabe bereits abgefragt.')
        self._asked = True
        if not sys.stdin.isatty() or not sys.stdout.isatty() or not self.count:
            return False
        print(f'Projekt {ascii(str(self.root))}')
        for i, name in enumerate(self.paths):
            rights = 'Lesen + Änderungsvorschlag' if i in self._targets else 'Nur lesen'
            mode = ' +x' if self.modes[i] else ''
            print(f'  {name}  {len(self.data[i])} Bytes  {rights}{mode}')
        print(f'{self.count} Dateien, {self._size} Bytes, {len(self._targets)} Schreibfreigaben, '
              f'{self.skipped} Einträge übersprungen.')
        print('Die Freigabe umfasst alle aufgeführten Dateien. .gitignore wird nicht ausgewertet. '
              'Der Filter erkennt nicht jedes Geheimnis.')
        sys.stdout.flush()
        termios.tcflush(sys.stdin.fileno(), termios.TCIFLUSH)
        print('Gesamte Auswahl freigeben? [ja/Nein] ', end='', flush=True)
        reply = sys.stdin.readline()
        if not reply.endswith('\n') or reply.strip().lower() != 'ja':
            return False
        for target in self._targets.values():
            target.verify()
        self._closed = False
        return True
