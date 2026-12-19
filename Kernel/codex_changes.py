"""Explizite Einzeldateien nach einem erfolgreichen Gastlauf übernehmen.

Erst alle Diffs bestätigen, anschließend jede ausgewählte Datei einzeln
atomar ersetzen. Das Dateisystem bietet keine gemeinsame Transaktion über
mehrere Dateien. Eine bereits übernommene Datei bleibt bei einem späteren
E/A-Fehler erhalten. Der Inhaltsfilter erkennt nur typische Geheimnisformate.
"""
import contextlib
import difflib
import os
import secrets
import stat
import sys
import termios
import unicodedata

import codex_project as project

_FLAGS = os.O_CLOEXEC | os.O_NOFOLLOW
_DIR = _FLAGS | os.O_RDONLY | os.O_DIRECTORY
_CONFLICT = 'Pfad, Rechte oder Inhalt der Projektdatei haben sich geändert.'


def _text(data):
    if not isinstance(data, bytes) or len(data) > project.MAX_BYTES:
        raise ValueError('Erwartet werden höchstens 64 KiB Text pro Datei.')
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        raise ValueError('Die Änderung enthält ungültiges UTF-8.') from None
    if (project.CONTROL.search(text) or '\r' in text.replace('\r\n', '')
            or any(unicodedata.category(c) in ('Cf', 'Zl', 'Zp') for c in text)):
        raise ValueError('Steuerzeichen und unsichtbare Formatwechsel sind gesperrt.')
    if project.MATERIAL.search(data):
        raise ValueError('Mögliche Zugangsdaten im Änderungsvorschlag erkannt.')
    return text


def _identity(info):
    return project._identity(info), info.st_mode, info.st_uid, info.st_gid


def _directory(info):
    return info.st_dev, info.st_ino, info.st_mode, info.st_uid, info.st_gid


@contextlib.contextmanager
def _parent(root, parts):
    """Jede Pfadkomponente ohne Linkauflösung öffnen und identifizieren."""
    fd = os.open(root, _DIR)
    try:
        chain = []
        for component in [None, *parts[:-1]]:
            if component is not None:
                child = os.open(component, _DIR, dir_fd=fd)
                os.close(fd)
                fd = child
            info = os.fstat(fd)
            chain.append(_directory(info))
        yield fd, chain
    finally:
        os.close(fd)


def _stat(fd, name):
    return os.stat(name, dir_fd=fd, follow_symlinks=False)


class _File:
    def __init__(self, path, label=None):
        self.path = path
        self.root, self.parts = project._parts(path)
        self.name = self.parts[-1]
        self.label = label or self.name
        with _parent(self.root, self.parts) as (fd, self.parents):
            info = _stat(fd, self.name)
            self.original = _identity(info)
            self.mode = stat.S_IMODE(info.st_mode)
            self.group = info.st_gid
            if info.st_uid != os.geteuid() or not self.mode & stat.S_IWUSR or self.mode & 0o7000:
                raise ValueError('Nur eigene, beschreibbare Dateien ohne Sonderrechte freigeben.')

    @contextlib.contextmanager
    def checked(self):
        with _parent(self.root, self.parts) as (fd, parents):
            if parents != self.parents or _identity(_stat(fd, self.name)) != self.original:
                raise ValueError(_CONFLICT)
            flags = _FLAGS | os.O_RDONLY | os.O_NONBLOCK | os.O_NOCTTY
            source = os.open(self.name, flags, dir_fd=fd)
            with os.fdopen(source, 'rb') as current:
                if (_identity(os.fstat(source)) != self.original
                        or current.read(project.MAX_BYTES + 1) != self.before
                        or _identity(os.fstat(source)) != self.original
                        or _identity(_stat(fd, self.name)) != self.original):
                    raise ValueError(_CONFLICT)
            yield fd

    def verify(self):
        with self.checked():
            pass

    @contextlib.contextmanager
    def prepare(self, after):
        # Den Ordner bis zum Ersetzen geöffnet halten. Keine temporären Pfade
        # aus dem Gast, kein Folgen bereits vorhandener Verknüpfungen.
        with self.checked() as parent:
            name = '.luma-' + secrets.token_hex(16)
            flags = _FLAGS | os.O_CREAT | os.O_EXCL | os.O_WRONLY
            fd = os.open(name, flags, 0o600, dir_fd=parent)
            with os.fdopen(fd, 'wb') as stream:
                created = os.fstat(fd)
                try:
                    stream.write(after)
                    stream.flush()
                    if created.st_gid != self.group:
                        os.fchown(fd, -1, self.group)
                    os.fchmod(fd, self.mode)
                    os.fsync(fd)
                    info = os.fstat(fd)
                    if (info.st_size != len(after) or stat.S_IMODE(info.st_mode) != self.mode
                            or info.st_gid != self.group or info.st_uid != os.geteuid()):
                        raise ValueError('Datei oder Zugriffsrechte konnten nicht übernommen werden.')
                    yield parent, name, _identity(info)
                finally:
                    with contextlib.suppress(FileNotFoundError):
                        if os.path.samestat(created, _stat(parent, name)):
                            os.unlink(name, dir_fd=parent)

    def validate(self, prepared):
        parent, name, expected = prepared
        self.verify()
        if _identity(_stat(parent, name)) != expected:
            raise ValueError(_CONFLICT)

    def commit(self, prepared):
        self.validate(prepared)
        parent, name, _ = prepared
        os.replace(name, self.name, src_dir_fd=parent, dst_dir_fd=parent)


def _ask(target, data):
    print(f'\nDatei {ascii(target.path)}')
    before = _text(target.before).splitlines(keepends=True)
    after = _text(data).splitlines(keepends=True)
    for line in difflib.unified_diff(before, after, 'a/' + target.label, 'b/' + target.label):
        # Sichtbare CR, Tabulatoren und Unicode-Escapes. Terminal und
        # Schreibrichtung dürfen durch den Inhalt nicht verändert werden.
        print(line.removesuffix('\n').encode('unicode_escape').decode('ascii'))
        if not line.endswith('\n'):
            print('\\ Kein Zeilenumbruch am Dateiende')
    sys.stdout.flush()
    termios.tcflush(sys.stdin.fileno(), termios.TCIFLUSH)
    print(f'{target.label} übernehmen? [ja/Nein/abbrechen] ', end='', flush=True)
    reply = sys.stdin.readline()
    if not reply.endswith('\n') or reply.strip().lower() in ('abbrechen', 'abbruch'):
        return None
    return reply.strip().lower() == 'ja'


class _Review:
    """Gemeinsame Übernahme für Einzeldateien und relative Projektpfade."""

    def __init__(self, targets, *, enabled=True):
        self._targets = targets
        self.mask = sum(1 << i for i in targets)
        self._changes = {}
        self._closed = not enabled

    def stage(self, index: int, data: bytes):
        if self._closed:
            raise ValueError('Diese Änderungssitzung ist geschlossen.')
        try:
            if type(index) is not int or index not in self._targets or index in self._changes:
                raise ValueError('Fehlende oder bereits genutzte Schreibfreigabe.')
            _text(data)
            self._changes[index] = data
        except ValueError:
            self._closed = True
            raise

    def review(self) -> int:
        """Nur nach erfolgreichem Sitzungsende aufrufen. Gibt die Anzahl ersetzter Dateien zurück."""
        if self._closed:
            raise ValueError('Diese Änderungssitzung ist geschlossen.')
        self._closed = True
        edits = [(file, self._changes[i]) for i, file in self._targets.items()
                 if i in self._changes and file.before != self._changes[i]]
        if not edits:
            return 0
        if not sys.stdin.isatty() or not sys.stdout.isatty():
            raise ValueError('Die Übernahme erfordert ein interaktives Terminal.')
        approved = []
        for target, data in edits:
            target.verify()
            answer = _ask(target, data)
            if answer is None:
                return 0
            if answer:
                approved.append((target, data))
        for file, _ in approved:
            file.verify()
        with contextlib.ExitStack() as stack:
            pending = [(file, stack.enter_context(file.prepare(data))) for file, data in approved]
            for file, prepared in pending:
                file.validate(prepared)
            for file, prepared in pending:
                file.commit(prepared)
        return len(approved)


class Changes(_Review):
    def __init__(self, read_paths, write_paths):
        if not isinstance(read_paths, list) or not isinstance(write_paths, list):
            raise ValueError('Lese- und Schreibfreigaben als Listen angeben.')
        self.count = len(read_paths) + len(write_paths)
        if self.count > project.MAX_FILES:
            raise ValueError('Bitte höchstens 32 Projektdateien auswählen.')
        try:
            paths = [os.fspath(p) for p in read_paths + write_paths]
        except TypeError:
            raise ValueError('Ein Pfad muss eine Zeichenkette oder ein Pfadobjekt sein.') from None
        first = len(read_paths)
        targets = {i: _File(paths[i]) for i in range(first, self.count)}
        self.snapshot = project.snapshot(paths)
        for index, target in targets.items():
            _, n, _, payload = project.RECORD.unpack_from(self.snapshot, index * project.RECORD.size)
            target.before = payload[:n]
            _text(target.before)
            target.verify()
        super().__init__(targets)
