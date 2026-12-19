"""Explizite, flache Auswahl lesbarer Textdateien für eine Codex-Sitzung.

snapshot(paths) nimmt eine Folge einzelner Pfade und liefert die fertigen
Datensätze in Eingabereihenfolge. Der Aufrufer übergibt die Anzahl separat.
Keine Suche, Verzeichnisfreigabe, Namensauflösung über Symlinks oder Rückkopie.
Nur der Dateiname wird im Gast sichtbar. Die Vorsortierung nach verdächtigen
Namen und Inhalten kann Geheimnisse in beliebigem Freitext nicht erkennen.
Daher nur Dateien auswählen, die für die gesamte Sitzung bestimmt sind.
"""
import os
import re
import stat
import struct

MAX_FILES = 32
MAX_BYTES = 65536
RECORD = struct.Struct('<QQ64s65536s')
PREFIX = b'/project/'
NAME = re.compile(r'[A-Za-z0-9_][A-Za-z0-9_.-]{0,53}')
SENSITIVE = re.compile(
    r'(?:^|[_.-])(?:env(?:rc)?|auth|credentials?|secrets?|passw(?:or)?ds?|'
    r'api[-_]?keys?|access[-_]?keys?|private[-_]?keys?|(?:access[-_]?)?tokens?|'
    r'id_(?:rsa|dsa|ecdsa|ed25519)|netrc|npmrc|pypirc|cookies?|shadow|'
    r'wallet|keychain|keystore|kubeconfig|service[-_]?account|'
    r'pem|key|crt|cer|der|p12|pfx|p8|ppk|jks|gpg|kdbx|sqlite3?|db)(?:$|[_.-])',
    re.I,
)
MATERIAL = re.compile(
    rb'-----BEGIN [A-Z0-9 ]{0,32}PRIVATE KEY-----|'
    rb'(?:authorization|proxy-authorization)[ \t]*:[ \t]*(?:bearer|basic)[ \t]+\S+|'
    rb'(?:api[_-]?key|client[_-]?secret|access[_-]?token|refresh[_-]?token|'
    rb'private[_-]?key|password)["\x27]?[ \t]*[:=][ \t]*["\x27]?[A-Za-z0-9_/+.-]{4,}|'
    rb'(?:sk-|gh[pousr]_|github_pat_)[a-z0-9_-]{20,}|AKIA[A-Z0-9]{16}',
    re.I,
)
CONTROL = re.compile(r'[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]')


def _parts(path):
    try:
        raw = os.fspath(path)
    except TypeError:
        raise ValueError('Ein Pfad muss eine Zeichenkette oder ein Pfadobjekt sein.') from None
    if not isinstance(raw, str) or not raw or '\0' in raw or raw.endswith(('/', '/.')):
        raise ValueError('Bitte einzelne Textdateien mit vollständigem Namen angeben.')
    # Nicht normalisieren. Insbesondere darf kein Link durch resolve() oder
    # eine Kombination aus Verzeichnis und .. vor der Prüfung verschwinden.
    items = [p for p in raw.split('/') if p and p != '.']
    if not items or any(p.startswith('.') for p in items):
        raise ValueError('Versteckte Pfade und übergeordnete Verzeichnisse sind gesperrt.')
    name = items[-1]
    if not NAME.fullmatch(name) or name.endswith('.') or '..' in name:
        raise ValueError('Dateinamen benötigen 1 bis 54 ASCII-Zeichen aus A–Z, a–z, 0–9, _, - und .')
    if SENSITIVE.search(name):
        raise ValueError('Eine Datei mit diesem Namen kann vertrauliche Daten enthalten.')
    return ('/' if raw.startswith('/') else '.'), items


def _identity(info):
    if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
        raise ValueError('Nur reguläre Dateien ohne weitere Verknüpfungen sind erlaubt.')
    if info.st_size < 0 or info.st_size > MAX_BYTES:
        raise ValueError('Eine Projektdatei darf höchstens 64 KiB groß sein.')
    return (info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns)


def _read(start, items):
    # Der jeweils offene Verzeichnisdeskriptor verankert den nächsten
    # Schritt auch dann, wenn ein anderer Prozess ein Verzeichnis umbenennt.
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC
    parent = os.open(start, flags | os.O_DIRECTORY)
    try:
        for part in items[:-1]:
            child = os.open(part, flags | os.O_DIRECTORY, dir_fd=parent)
            os.close(parent)
            parent = child
        name = items[-1]
        before = _identity(os.stat(name, dir_fd=parent, follow_symlinks=False))
        fd = os.open(name, flags | os.O_NONBLOCK | os.O_NOCTTY, dir_fd=parent)
        try:
            if _identity(os.fstat(fd)) != before:
                raise ValueError('Projektdatei wurde beim Öffnen ersetzt.')
            data = bytearray()
            while len(data) <= before[2]:
                part = os.read(fd, before[2] + 1 - len(data))
                if not part:
                    break
                data.extend(part)
            if (len(data) != before[2] or _identity(os.fstat(fd)) != before
                    or _identity(os.stat(name, dir_fd=parent, follow_symlinks=False)) != before):
                raise ValueError('Projektdatei wurde während des Lesens geändert.')
        finally:
            os.close(fd)
    finally:
        os.close(parent)
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        raise ValueError('Projektdateien müssen UTF-8-Text enthalten.') from None
    if CONTROL.search(text):
        raise ValueError('Binärdaten und Steuersequenzen sind im Projekt nicht erlaubt.')
    if MATERIAL.search(data):
        raise ValueError('Mögliche Zugangsdaten in einer ausgewählten Textdatei erkannt.')
    return bytes(data)


def snapshot(paths) -> bytes:
    """Bis zu 32 Dateien kopieren. Pro Eintrag 65 616 Bytes ohne globalen Kopf.

    Zwei Little-Endian-u64 geben die Bytezahl des Gastpfads und der Daten an.
    Dann folgen 64 Bytes für /project/name und 65 536 Bytes für den Inhalt,
    jeweils mit Nullen aufgefüllt. Ungültige Eingaben lösen ValueError aus.
    Fehler des Dateisystems lösen OSError aus. Es gibt keine Teilergebnisse.
    """
    if isinstance(paths, (str, bytes, os.PathLike)):
        raise ValueError('Eine Liste einzelner Projektdateien angeben.')
    try:
        paths = iter(paths)
    except TypeError:
        raise ValueError('Eine Liste einzelner Projektdateien angeben.') from None
    selected = {}
    for path in paths:
        if len(selected) >= MAX_FILES:
            raise ValueError('Bitte höchstens 32 Projektdateien auswählen.')
        root, items = _parts(path)
        key = items[-1].lower()
        if key in selected:
            raise ValueError('Dateinamen im Projekt müssen auch ohne Großschreibung eindeutig sein.')
        selected[key] = root, items
    result = bytearray(len(selected) * RECORD.size)
    for i, (root, items) in enumerate(selected.values()):
        name = PREFIX + items[-1].encode('ascii')
        data = _read(root, items)
        RECORD.pack_into(result, i * RECORD.size, len(name), len(data), name, data)
    return bytes(result)
