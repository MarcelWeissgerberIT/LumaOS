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
REGISTRY = json.loads((ROOT / 'registry.json').read_text('utf-8'))
LANGUAGES = tuple(item['code'] for item in REGISTRY)
COOKIE = 0xc300d050


def supported(tag):
    language = re.split(r'[-_.@]', tag.lower(), 1)[0]
    return language if language in LANGUAGES else 'en'


def detected():
    """Suggest the primary UI language. A region never selects a language."""
    if sys.platform == 'darwin':
        try:
            values = subprocess.check_output(
                ['/usr/bin/defaults', 'read', '-g', 'AppleLanguages'],
                timeout=2, stderr=subprocess.DEVNULL, text=True)
            match = re.search(r'(?m)^\s*"?([a-zA-Z]{2,3})(?=[-_",\s]|$)', values)
            if match:
                return supported(match[1])
        except (OSError, UnicodeError, subprocess.SubprocessError):
            pass
    for key in ('LC_ALL', 'LC_MESSAGES', 'LANG'):
        value = os.environ.get(key)
        if value:
            return supported(value)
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
    return next((code for code in LANGUAGES if value == code.encode('ascii') + b'\n'), None)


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
    print('\nLumaOS    Language / Sprache / 语言 / Langue / Lingua / Kieli\n')
    for index, row in enumerate(REGISTRY, 1):
        print(f"  {index}   {row['name']}  ({row['code']})")
    while True:
        reply = input(f'\n1–{len(REGISTRY)}  [{suggestion}]  ').strip().lower()
        if not reply:
            return suggestion
        if reply in LANGUAGES:
            return reply
        if reply in tuple(str(i) for i in range(1, len(REGISTRY) + 1)):
            return LANGUAGES[int(reply) - 1]


def messages(language):
    def load(code):
        return json.loads((ROOT / code / 'launcher.json').read_text('utf-8'))
    values = load('en')
    if language in LANGUAGES[1:] and (ROOT / language / 'launcher.json').is_file():
        values.update(load(language))
    return values


class Updates:
    """Only accept framed EL1 preference signals for this launch.

    No text from an app or a model is interpreted as a filesystem path or
    command. Each frame carries the boot cookie and a single language ID.
    """
    def __init__(self, disk, service=0):
        self.service = service
        self.request = None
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
            if (data.startswith(self.prefix) and 48 <= data[size] < 48 + len(LANGUAGES)
                    and data[size+1] == 31):
                save(self.disk, LANGUAGES[data[size] - 48])
                data = data[size+2:]
            elif (self.service and data.startswith(self.prefix) and data[size+1] == 31
                  and data[size] in b'CP'):
                # EL1 requests a fixed action only. Drop repeats and invalid
                # prepare requests. No guest text is passed to the supervisor.
                if self.request is None and (data[size] == 67 or self.service == 3):
                    self.request = data[size]
                data = data[size+2:]
            else:
                out.append(data[0])
                data = data[1:]
        return bytes(out)
