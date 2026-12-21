"""Generate typed, read-only byte strings for LumaOS with Python's standard library."""
import argparse
import json
from pathlib import Path
import re
import tempfile
import struct

ROOT = Path(__file__).resolve().parent
# Each binary can be built independently. Only referenced constants reach the linker.
TARGETS = {
    'shell': ('shell',),
    'summe': ('summe',),
    'apple': ('boot',),
    'apps': ('desktop', 'files', 'web', 'phrases'),
    'kernel': ('console', 'commands', 'agent', 'fly', 'phrases', 'desktop', 'web', 'fixtures', 'storage', 'wire'),
}
# Fixed test vectors, versioned protocol bytes and on-disk names must never change with the UI language.
FIXED = ('fixtures', 'storage', 'wire')
# A translation never selects a pointer convention or character encoding.
# All user interfaces consume UTF-8. Command parsers match ASCII bytes.
DISPLAY = ('desktop', 'web', 'files')
ASCII = ('commands', 'fixtures', 'phrases', 'storage', 'wire')


def unique(pairs):
    values = {}
    for key, value in pairs:
        if key in values:
            raise ValueError(f'duplicate key {key!r}')
        values[key] = value
    return values


def encode(domain, key, value):
    if not isinstance(value, str) or not value:
        raise ValueError('expected nonempty text')
    if any((ord(c) < 32 and c not in '\r\n\t') or 127 <= ord(c) <= 159 for c in value):
        raise ValueError('embedded NUL or control character')
    if any(0x202a <= ord(c) <= 0x202e or 0x2066 <= ord(c) <= 0x2069 for c in value):
        raise ValueError('bidirectional control character')
    if domain == 'fly' and key.startswith('VERB_') and not re.fullmatch('[a-z]+( [a-z]+)*', value):
        raise ValueError('Expected lowercase ASCII command words')
    if domain == 'fly' and key.startswith('OBS_'):
        if not all(re.fullmatch('[a-z]+( [a-z]+)*', item) for item in value.split('|')):
            raise ValueError('Expected pipe-separated ASCII phrases')
    data = value.encode('ascii' if domain in ASCII else 'utf-8')
    # Match the byte limits of app_abi.rs, the agent and the command buffers.
    if domain in DISPLAY:
        limit = 8192 if domain == 'web' and key.endswith('_HTML') else 104
    else:
        limit = {'agent': 256, 'fly': 256, 'phrases': 128, 'commands': 133, 'wire': 133, 'storage': 15}.get(domain)
    if limit is not None and len(data) > limit:
        raise ValueError(f'{len(data)} bytes exceed the limit of {limit}')
    return data


def catalog(path):
    try:
        values = json.loads(path.read_text(encoding='utf-8'), object_pairs_hook=unique)
        if not isinstance(values, dict) or not values:
            raise ValueError('expected a nonempty object')
        result = {}
        for key, value in values.items():
            if not re.fullmatch('[A-Z][A-Z0-9_]*', key) or key.endswith(('_LEN', '_RAW')):
                raise ValueError(f'invalid or reserved key {key!r}')
            try:
                result[key] = encode(path.stem, key, value)
            except ValueError as exc:
                raise ValueError(f'{key}: {exc}') from exc
        if path.stem == 'storage':
            if result.get('FLY_TEMPLATE') != b'Fly-000':
                raise ValueError('Invalid LumaFLY backup namespace')
            if not result.get('SNAPSHOT_TEMPLATE', b'').endswith(b'000'):
                raise ValueError('snapshot template needs a three-digit suffix')
            if result.get('APPS_PREFIX') != result.get('APPS_DIR', b'') + b'/':
                raise ValueError('applications directory and prefix disagree')
        return result
    except ValueError as exc:
        raise ValueError(f'{path}: {exc}') from exc


def registry():
    records = json.loads((ROOT / 'registry.json').read_text('utf-8'), object_pairs_hook=unique)
    if not 2 <= len(records) <= 10 or [row['code'] for row in records[:2]] != ['en', 'de']:
        raise ValueError('Boot IDs 0 and 1 belong to English and German')
    for row in records:
        if not re.fullmatch('[a-z]{2}', row['code']) or not re.fullmatch('[A-Z]', row['key']):
            raise ValueError('Invalid language code or shortcut')
        if row['key'] == 'A':
            raise ValueError('The monitor reserves A for apps')
        encode('desktop', 'NAME', row['name'])
    for field in ('code', 'key'):
        if len({r[field] for r in records}) != len(records):
            raise ValueError(f'Duplicate {field}')
    return records


LANGUAGES = registry()


def translations(root, name):
    """English defines the schema. Missing languages and keys fall back to English."""
    filename = name + '.json'
    english = catalog(root / 'en' / filename)
    result = {'en': english}
    for record in LANGUAGES[1:]:
        code = record['code']
        path = root / code / filename
        items = catalog(path) if path.is_file() else {}
        extra = items.keys() - english.keys()
        if extra:
            raise ValueError(f'{path}: unknown keys {sorted(extra)}')
        result[code] = {**english, **items}
    return result


def pack(values):
    # Identical messages and fallback translations share the same bytes.
    header = bytearray()
    strings = bytearray()
    offsets = {}
    base = 4 * len(values)
    for value in values:
        if value not in offsets:
            offsets[value] = base + len(strings)
            strings.extend(value + bytes(1))
        if base + len(strings) > 65535:
            raise ValueError('catalog entry exceeds 16-bit offsets')
        header.extend(struct.pack('<HH', offsets[value], len(value)))
    return bytes(header + strings)


def literal(data):
    # Escape every byte. Text cannot introduce Rust syntax or a second literal.
    return 'b"' + ''.join(f'\\x{byte:02x}' for byte in data) + '"'


def lookups():
    lines = [f'pub const COUNT: u64 = {len(LANGUAGES)};']
    for method in ('code', 'environment', 'name', 'key', 'shortcut'):
        lines.append(f'pub fn {method}(id: u64) -> u64 {{ match id {{')
        for index, row in enumerate(LANGUAGES):
            if method == 'code':
                result = int.from_bytes(row['code'].encode('ascii'), 'little')
            elif method == 'key':
                result = ord(row['key'].lower())
            else:
                value = {'environment': 'LUMA_LANG=' + row['code'], 'name': row['name'],
                         'shortcut': row['key']}[method]
                result = literal(value.encode('utf-8') + bytes(1)) + ' as *const _ as u64'
            lines.append(f'    {index} => {result},')
        lines.extend(['    _ => 0,', '} }'])
    return lines


def render(domains, root=ROOT, apple_language='en'):
    lines = ['// Generated by locales/compile.py. Edit the JSON sources.']
    if any(name not in FIXED and name != 'boot' for name in domains):
        lines += ['#[path = "../../locales/entry.rs"]', 'pub mod entry;'] + lookups()
    count = 0
    for name in domains:
        fixed = name in FIXED or name == 'boot'
        if name in FIXED:
            items = catalog(root / (name + '.json'))
        else:
            packs = translations(root, name)
            items = packs[apple_language if name == 'boot' else 'en']
        lines.append(f'pub mod {name} {{')
        for key, data in sorted(items.items()):
            if fixed:
                lines += [
                    f'    pub const {key}: &[u8; {len(data)+1}] = {literal(data + bytes(1))};',
                    f'    pub const {key}_RAW: &[u8; {len(data)}] = {literal(data)};',
                    f'    pub const {key}_LEN: u64 = {len(data)};',
                ]
            else:
                data = pack([table[key] for table in packs.values()])
                lines += [
                    f'    pub const {key}: super::entry::Entry = super::entry::Entry {{',
                    f'        data: {literal(data)} as *const _ as *const u8,',
                    '    };',
                ]
        count += len(items)
        lines.append('}')
    return ('\n'.join(lines) + '\n').encode('ascii'), count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('target', choices=TARGETS)
    parser.add_argument('--apple-language', choices=[row['code'] for row in LANGUAGES], default='en')
    args = parser.parse_args()
    try:
        data, _ = render(TARGETS[args.target], apple_language=args.apple_language)
        dest = ROOT.parent / 'build' / 'text' / (args.target + '.inc')
        dest.parent.mkdir(parents=True, exist_ok=True)
        if dest.is_file() and dest.read_bytes() == data:
            return
        with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
            out = Path(tmp) / 'catalog'
            out.write_bytes(data)
            out.replace(dest)
    except (OSError, ValueError) as exc:
        parser.error(str(exc))


if __name__ == '__main__':
    main()
