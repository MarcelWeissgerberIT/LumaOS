"""Language preference for one virtual machine. Only the numeric ID goes into guest RAM."""
import json
import os
from pathlib import Path
import re
import secrets
import stat
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent
LANGUAGES = ('en', 'de')
COOKIE = 0xc300d050


def detected():
    """Suggest the primary UI language. A region never selects a language."""
    if sys.platform == 'darwin':
        try:
            values = subprocess.check_output(
                ['/usr/bin/defaults', 'read', '-g', 'AppleLanguages'],
                timeout=2, stderr=subprocess.DEVNULL, text=True)
            match = re.search(r'(?m)^\s*"?([a-zA-Z]{2,3})(?=[-_",\s]|$)', values)
            if match:
                return 'de' if match[1].lower() == 'de' else 'en'
        except (OSError, UnicodeError, subprocess.SubprocessError):
            pass
    for key in ('LC_ALL', 'LC_MESSAGES', 'LANG'):
        value = os.environ.get(key)
        if value:
            return 'de' if re.match(r'^de(?:[-_.@]|$)', value.lower()) else 'en'
    return 'en'


def saved(disk):
    path = disk.with_suffix('.language')
    try:
        info = path.lstat()
        if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or info.st_nlink != 1:
            return None
        with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), 'rb') as src:
            if not os.path.samestat(info, os.fstat(src.fileno())):
                return None
            value = src.read(4)
    except FileNotFoundError:
        return None
    return {b'en\n': 'en', b'de\n': 'de'}.get(value)


def save(disk, language):
    if language not in LANGUAGES or disk.parent.is_symlink():
        raise ValueError('Invalid language preference or directory')
    path = disk.with_suffix('.language')
    with tempfile.TemporaryDirectory(dir=path.parent, prefix='.luma-lang-') as name:
        tmp = Path(name) / 'language'
        tmp.write_bytes(language.encode('ascii') + b'\n')
        tmp.chmod(0o600)
        os.replace(tmp, path)


def choose(disk, requested=None, interactive=False):
    if requested == 'auto':
        return detected()
    if requested in LANGUAGES:
        return requested
    stored = saved(disk)
    if stored or not interactive:
        return stored or 'en'
    suggestion = detected()
    print('\nLumaOS    Language / Sprache\n\n  1   English\n  2   Deutsch\n')
    while True:
        reply = input(f'English (en) / Deutsch (de)  [{suggestion}]  ').strip().lower()
        choice = {'1': 'en', '2': 'de', '': suggestion}.get(reply, reply)
        if choice in LANGUAGES:
            return choice


def messages(language):
    def load(code):
        return json.loads((ROOT / code / 'launcher.json').read_text('utf-8'))
    values = load('en')
    if language == 'de' and (ROOT / 'de/launcher.json').is_file():
        values.update(load('de'))
    return values


class Updates:
    """Only accept framed EL1 preference signals for this launch.

    No text from an app or a model is interpreted as a filesystem path or
    command. Each frame carries the boot cookie and a single language ID.
    """
    def __init__(self, disk):
        self.disk = disk
        self.cookie = secrets.randbits(64) or 1
        self.prefix = b'\x1e' + hex(self.cookie).encode('ascii')
        self.pending = b''

    def filter(self, data):
        data = self.pending + data
        self.pending = b''
        out = bytearray()
        while data:
            pos = data.find(b'\x1e')
            if pos == -1:
                out.extend(data)
                break
            out.extend(data[:pos])
            data = data[pos:]
            size = len(self.prefix)
            if len(data) < size + 2 and self.prefix.startswith(data[:size]):
                self.pending = data
                break
            if data.startswith(self.prefix) and data[size:size+2] in (b'0\x1f', b'1\x1f'):
                save(self.disk, LANGUAGES[data[size] - 48])
                data = data[size+2:]
            else:
                out.append(data[0])
                data = data[1:]
        return bytes(out)
