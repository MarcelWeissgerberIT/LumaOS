"""Schreibgeschützte Git-Momentaufnahme für ausdrücklich ausgewählte Texte.

Nur ein eigenes .git-Verzeichnis und das SHA-1-Format. Keine Git-Prozesse,
Konfiguration, Hooks, externen Objektquellen, Filter oder Dateisuche.
Verglichen werden die übergebenen Bytes ohne Zeilenumbruch-Konvertierung.
Historie folgt dem ersten Elternteil und enthält nur verifizierte IDs.
Formate: https://git-scm.com/docs/gitformat-index und
https://git-scm.com/docs/gitformat-pack
"""
from contextlib import contextmanager
from dataclasses import dataclass
import hashlib
import os
from pathlib import Path
import re
import stat
import struct
from typing import Optional
import unicodedata
import zlib

import codex_project


@dataclass(frozen=True)
class Snapshot:
    branch: str
    head: str
    history: bytes
    entries: dict[str, tuple[str, Optional[bytes]]]
    staged: dict[str, str]


_MB = 1024 * 1024
_LIMIT = 2 * _MB
MAX_FILES = 1024
MAX_TOTAL = 16 * _MB
_FLAGS = os.O_CLOEXEC | os.O_NOFOLLOW | os.O_RDONLY
_HEX = re.compile(rb'[0-9a-f]{40}')
_FILE = (0o100644, 0o100755)
_BAD = 'Git-Daten fehlen, sind ungültig oder überschreiten die unterstützten Grenzen.'


def _check(ok):
    if not ok:
        raise ValueError(_BAD)


def _sha(data):
    return hashlib.sha1(data, usedforsecurity=False).digest()


def _oid(kind, data):
    return _sha(kind + b' ' + str(len(data)).encode('ascii') + b'\0' + data)


@contextmanager
def _dir(start, parts):
    fd = os.open(start, _FLAGS | os.O_DIRECTORY) if isinstance(start, str) else os.dup(start)
    try:
        for part in parts:
            _check(part not in ('', '.', '..') and '/' not in part)
            child = os.open(part, _FLAGS | os.O_DIRECTORY, dir_fd=fd)
            os.close(fd)
            fd = child
        yield fd
    finally:
        os.close(fd)


def _identity(meta):
    _check(stat.S_ISREG(meta.st_mode) and meta.st_nlink == 1)
    return meta.st_dev, meta.st_ino, meta.st_size, meta.st_ctime_ns, meta.st_mtime_ns


def _read(git, name, cap):
    *parts, leaf = name.split('/')
    try:
        with _dir(git, parts) as parent:
            before = _identity(os.stat(leaf, dir_fd=parent, follow_symlinks=False))
            _check(0 <= before[2] <= cap)
            fd = os.open(leaf, _FLAGS | os.O_NONBLOCK | os.O_NOCTTY, dir_fd=parent)
            with os.fdopen(fd, 'rb') as f:
                _check(before == _identity(os.fstat(fd)))
                data = f.read(before[2] + 1)
                _check(len(data) == before[2] and before == _identity(os.fstat(fd)))
                _check(before == _identity(os.stat(leaf, dir_fd=parent, follow_symlinks=False)))
                return data
    except FileNotFoundError:
        return None


def _head(git):
    raw = _read(git, 'HEAD', 512)
    _check(raw)
    line = raw.removesuffix(b'\n')
    if _HEX.fullmatch(line):
        _check(line != b'0' * 40)
        return 'HEAD', line.decode('ascii')
    _check(line.startswith(b'ref: refs/heads/'))
    ref, branch = line[5:], line[16:]
    _check(re.fullmatch(rb'[A-Za-z0-9_][A-Za-z0-9_./-]{0,239}', branch)
           and b'..' not in branch and not codex_project.MATERIAL.search(branch))
    _check(all(p and not p.startswith(b'.') and not p.endswith((b'.', b'.lock'))
               for p in branch.split(b'/')))
    value = _read(git, ref.decode('ascii'), 64)
    if value is not None:
        value = value.removesuffix(b'\n')
        _check(_HEX.fullmatch(value))
    else:
        packed = _read(git, 'packed-refs', 4 * _MB)
        if packed is not None:
            _check(packed.count(b'\n') <= 100000)
            for record in packed.split(b'\n'):
                if not record or record.startswith((b'#', b'^')):
                    continue
                oid, _, name = record.partition(b' ')
                _check(_HEX.fullmatch(oid) and name.startswith(b'refs/'))
                if name == ref:
                    _check(value is None)
                    value = oid
    _check(value != b'0' * 40)
    return branch.decode('ascii'), value.decode('ascii') if value else ''


def _offset(data, pos):
    """Gemeinsame Kodierung der Index-v4-Präfixe und OFS_DELTA-Abstände."""
    result = 0
    for _ in range(6):
        _check(pos < len(data))
        c = data[pos]
        pos += 1
        result = (result << 7) + (c & 127)
        if c < 128:
            return result, pos
        result += 1
    raise ValueError(_BAD)


def _index(raw, paths):
    _check(len(raw) >= 32 and _sha(raw[:-20]) == raw[-20:])
    magic, ver, count = struct.unpack_from('>4sII', raw)
    _check(magic == b'DIRC' and ver in (2, 3, 4) and count <= 100000)
    end, pos, prev, last_stage = len(raw) - 20, 12, b'', 0
    result = {}
    for _ in range(count):
        start = pos
        _check(pos + 62 < end)
        mode, digest, flags = struct.unpack_from('>I12x20sH', raw, pos + 24)
        stage = (flags >> 12) & 3
        pos += 62
        extension = 0
        if flags & 0x4000:
            _check(ver >= 3 and pos + 2 < end)
            extension = int.from_bytes(raw[pos:pos + 2], 'big')
            _check(extension & ~0x6000 == 0)
            pos += 2
        prefix = b''
        if ver == 4:
            drop, pos = _offset(raw, pos)
            _check(drop <= len(prev))
            prefix = prev[:len(prev) - drop]
        nul = raw.find(b'\0', pos, min(end, pos + 4097))
        _check(nul >= pos)
        name = prefix + raw[pos:nul]
        _check(0 < len(name) <= 4096 and min(len(name), 4095) == flags & 4095)
        _check(not name.startswith(b'/') and not name.endswith(b'/')
               and not re.search(rb'(?:^|/)(?:\.|\.\.|\.git)?(?:/|$)', name))
        _check(name > prev or (name == prev and 0 < last_stage < stage))
        prev, last_stage = name, stage
        pos = nul + 1
        if ver != 4:
            pos += (start - pos) % 8
            _check(pos <= end and not any(raw[nul:pos]))
        if name in paths:
            supported = (not stage and not extension and not flags & 0x8000
                         and mode in _FILE and digest != bytes(20))
            result[paths[name]] = (mode, digest) if supported else None
    while pos < end:
        _check(pos + 8 <= end and 65 <= raw[pos] <= 90)
        pos += 8 + int.from_bytes(raw[pos + 4:pos + 8], 'big')
    _check(pos == end)
    return result


def _size(raw, pos, low=0, shift=0):
    while shift < 35:
        _check(pos < len(raw))
        b = raw[pos]
        pos += 1
        low |= (b & 127) << shift
        if b < 128:
            return low, pos
        shift += 7
    raise ValueError(_BAD)


def _delta(base, program):
    old, pos = _size(program, 0)
    size, pos = _size(program, pos)
    _check(old == len(base) and size <= _LIMIT)
    data = bytearray()
    steps = 0
    while pos < len(program):
        steps += 1
        _check(steps <= 65536)
        op = program[pos]
        pos += 1
        if op & 128:
            args = 0
            for bit in range(7):
                if op & (1 << bit):
                    _check(pos < len(program))
                    args |= program[pos] << (8 * bit)
                    pos += 1
            start = args & 0xffffffff
            n = (args >> 32) or 65536
            _check(start + n <= old and len(data) + n <= size)
            data.extend(base[start:start + n])
        else:
            _check(op and pos + op <= len(program) and len(data) + op <= size)
            data.extend(program[pos:pos + op])
            pos += op
    _check(len(data) == size)
    return bytes(data)


class _Store:
    """Budget pro Aufruf, auch bei ungültigen Referenzen und Delta-Ketten."""
    def __init__(self, git):
        self.git = git
        self.indices = None
        self.packs = {}
        self.remaining = 64 * _MB
        self.loose = 64 * _MB
        self.steps = 8192
        self.expanded = 48 * _MB

    def _inflate(self, raw, limit, exact=True):
        # Auch defekte Streams verbrauchen das gemeinsame Ausgabelimit.
        decoder = zlib.decompressobj()
        limit = min(limit, self.expanded)
        _check(limit >= 0)
        result = bytearray()
        try:
            for pos in range(0, len(raw), 16384):
                result.extend(decoder.decompress(raw[pos:pos + 16384], limit + 1 - len(result)))
                _check(len(result) <= limit)
                if decoder.eof:
                    _check(not exact or (not decoder.unused_data and pos + 16384 >= len(raw)))
                    return bytes(result)
            raise ValueError(_BAD)
        finally:
            self.expanded -= len(result)

    def _indices(self):
        names = []
        try:
            with _dir(self.git, ['objects', 'pack']) as folder, os.scandir(folder) as listing:
                for i, item in enumerate(listing):
                    _check(i < 256)
                    if re.fullmatch(r'pack-[0-9a-f]{40}\.idx', item.name):
                        names.append('objects/pack/' + item.name[:-4])
                        _check(len(names) <= 16)
        except FileNotFoundError:
            return []
        indices = []
        limit = 12 * _MB
        for name in sorted(names):
            idx = _read(self.git, name + '.idx', limit)
            _check(idx and len(idx) >= 1072 and idx[:8] == b'\xfftOc\x00\x00\x00\x02')
            limit -= len(idx)
            count = int.from_bytes(idx[1028:1032], 'big')
            _check(len(idx) == 1072 + count * 28 and _sha(idx[:-20]) == idx[-20:])
            _check(idx[-40:-20].hex() == name[-40:])
            indices.append((name, idx, count))
        return indices

    def _packed(self, oid, depth):
        if self.indices is None:
            self.indices = []
            self.indices = self._indices()
        for name, idx, count in self.indices:
            low, high = 0, count
            while low < high:
                i = (low + high) // 2
                loc = 1032 + 20 * i
                candidate = idx[loc:loc + 20]
                if oid == candidate:
                    if name not in self.packs:
                        pack = _read(self.git, name + '.pack', self.remaining)
                        _check(pack and len(pack) >= 32)
                        self.remaining -= len(pack)
                        magic, ver, n = struct.unpack_from('>4sII', pack)
                        _check(magic == b'PACK' and ver in (2, 3) and n == count)
                        _check(_sha(memoryview(pack)[:-20]) == pack[-20:] == idx[-40:-20])
                        self.packs[name] = pack
                    pos = struct.unpack_from('>I', idx, 1032 + 24 * count + 4 * i)[0]
                    return self._unpack(self.packs[name], pos, depth)
                if oid < candidate:
                    high = i
                else:
                    low = i + 1
        raise ValueError(_BAD)

    def _unpack(self, pack, at, depth):
        _check(depth <= 16 and self.steps > 0 and 12 <= at < len(pack) - 20)
        self.steps -= 1
        byte = pack[at]
        kind, size, pos = (byte >> 4) & 7, byte & 15, at + 1
        if byte & 128:
            size, pos = _size(pack, pos, size, 4)
        _check(size <= min(_LIMIT, self.expanded))
        if kind == 6:
            distance, pos = _offset(pack, pos)
            _check(0 < distance <= at - 12)
            base = self._unpack(pack, at - distance, depth + 1)
        elif kind == 7:
            base = self._get(pack[pos:pos + 20], depth + 1)
            pos += 20
        else:
            _check(kind in (1, 2, 3, 4))
            base = None
        raw = memoryview(pack)[pos:min(pos + _LIMIT + 4096, len(pack) - 20)]
        data = self._inflate(raw, size, False)
        _check(len(data) == size)
        if base:
            result = _delta(base[1], data)
            self.expanded -= len(result)
            _check(self.expanded >= 0)
            return base[0], result
        return (b'', b'commit', b'tree', b'blob', b'tag')[kind], data

    def _get(self, oid, depth):
        _check(depth <= 16 and len(oid) == 20 and self.steps > 0 and self.expanded >= 0)
        self.steps -= 1
        name = oid.hex()
        raw = _read(self.git, 'objects/' + name[:2] + '/' + name[2:], min(_LIMIT + 4096, self.loose))
        if raw is not None:
            self.loose -= len(raw)
            obj = self._inflate(raw, _LIMIT + 32)
            head, sep, data = obj.partition(b'\0')
            kind = head.partition(b' ')[0]
            _check(sep and kind in (b'blob', b'tree', b'commit', b'tag')
                   and head == kind + b' ' + str(len(data)).encode('ascii'))
        else:
            kind, data = self._packed(oid, depth)
        _check(self.expanded >= 0 and _oid(kind, data) == oid)
        return kind, data

    def read(self, oid, expected):
        try:
            kind, data = self._get(oid, 0)
            if kind == expected:
                return data
        except (ValueError, zlib.error, OSError):
            pass
        return None


def _history(store, head):
    oid = bytes.fromhex(head)
    tree = None
    ids = []
    while oid and len(ids) < 32:
        commit = store.read(oid, b'commit')
        if not commit:
            break
        first, _, tail = commit.partition(b'\n')
        if not first.startswith(b'tree ') or not _HEX.fullmatch(first[5:]):
            break
        if not tree:
            tree = bytes.fromhex(first[5:].decode('ascii'))
        ids.append(oid.hex() + '\n')
        parent = tail.partition(b'\n')[0]
        if not parent.startswith(b'parent ') or not _HEX.fullmatch(parent[7:]):
            break
        oid = bytes.fromhex(parent[7:].decode('ascii'))
    return tree, ''.join(ids).encode('ascii')


def _tree(raw, names):
    # Nur die nächste Komponente freigegebener Pfade festhalten.
    found = {}
    pos = 0
    while pos < len(raw):
        space = raw.find(b' ', pos, pos + 7)
        nul = raw.find(b'\0', space + 1, space + 4098)
        _check(pos < space and space + 1 < nul and nul + 21 <= len(raw))
        mode = raw[pos:space]
        _check(mode in (b'40000', b'100644', b'100755', b'120000', b'160000'))
        name = raw[space + 1:nul]
        _check(b'/' not in name and name not in (b'.', b'..', b'.git'))
        if name in names:
            _check(name not in found)
            found[name] = int(mode, 8), raw[nul + 1:nul + 21]
        pos = nul + 21
    return found


def _staged(store, paths, index, head, root):
    status = {name: '!' for name in paths}
    waiting = {}
    for name in paths:
        if index.get(name):
            if not head:
                status[name] = 'A'
            elif root:
                waiting.setdefault(root, {})[name] = name.encode('ascii')
        elif name not in index and not head:
            status[name] = ' '
        elif name not in index and root:
            waiting.setdefault(root, {})[name] = name.encode('ascii')
    while waiting:
        tree, group = waiting.popitem()
        raw = store.read(tree, b'tree')
        if raw is None:
            continue
        try:
            items = _tree(raw, {p.partition(b'/')[0] for p in group.values()})
        except ValueError:
            continue
        for path, part in group.items():
            first, _, rest = part.partition(b'/')
            entry = items.get(first)
            if entry is None:
                status[path] = 'A' if path in index else ' '
            elif rest and entry[0] == 0o40000:
                waiting.setdefault(entry[1], {})[path] = rest
            elif not rest and entry[0] in _FILE and path in index:
                status[path] = ' ' if entry == index[path] else 'M'
    return status


def _text(data):
    if data is None or len(data) > 65536 or codex_project.MATERIAL.search(data):
        return None
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        return None
    if (codex_project.CONTROL.search(text) or '\r' in text.replace('\r\n', '')
            or any(unicodedata.category(c) in ('Cf', 'Zp', 'Zl') for c in text)):
        return None
    return data


def _snapshot(git, paths, data):
    branch, head = _head(git)
    raw = _read(git, 'index', 16 * _MB)
    selected = {name.encode('ascii'): name for name in paths}
    if raw is None:
        index = {name: None for name in paths} if head else {}
    else:
        index = _index(raw, selected)
    store = _Store(git)
    root, history = _history(store, head)
    entries = {}
    remaining = MAX_TOTAL
    for name, current in zip(paths, data):
        if name not in index:
            entries[name] = ('?', None)
        elif index[name] is None:
            entries[name] = ('!', None)
        else:
            oid = index[name][1]
            same = _oid(b'blob', current) == oid
            previous = current if same else store.read(oid, b'blob')
            old = _text(previous) if previous is not None and len(previous) <= remaining else None
            if old is not None:
                remaining -= len(old)
            entries[name] = (' ' if same else 'M', old)
    staged = _staged(store, paths, index, head, root)
    _check((branch, head) == _head(git) and raw == _read(git, 'index', 16 * _MB))
    return Snapshot(branch, head, history, entries, staged)


def snapshot(root: Path, paths: tuple[str, ...], data: tuple[bytes, ...], *, expected_root=None) -> Snapshot:
    """Nur die vorab freigegebenen Pfade vergleichen, nie Arbeitsdateien öffnen.

    entries enthält den Inhaltsvergleich zum Index und ggf. dessen Text.
    staged vergleicht den Index mit dem HEAD-Baum. ! heißt unbestimmt.
    Bei Konflikten, Sonderdateien oder unlesbaren Objekten kein Basistextexport.
    """
    _check(len(paths) == len(data) <= MAX_FILES)
    total = 0
    seen = set()
    for path, current in zip(paths, data):
        _check(isinstance(path, str) and 0 < len(path) <= 200 and path.lower() not in seen)
        _check(isinstance(current, bytes) and len(current) <= 65536)
        total += len(current)
        _check(total <= MAX_TOTAL)
        seen.add(path.lower())
        for part in path.split('/'):
            _check(codex_project.NAME.fullmatch(part) and '..' not in part
                   and not part.endswith('.') and not codex_project.SENSITIVE.search(part))
    root = Path(root)
    _check(root.anchor in ('', '/') and '..' not in root.parts and len(root.parts) <= 256)
    parts = root.parts[1:] if root.anchor else root.parts
    try:
        with _dir(root.anchor or '.', parts) as project:
            meta = os.fstat(project)
            _check(expected_root is None or expected_root == (meta.st_dev, meta.st_ino))
            with _dir(project, ('.git',)) as git:
                return _snapshot(git, paths, data)
    except OSError:
        raise ValueError(_BAD) from None
