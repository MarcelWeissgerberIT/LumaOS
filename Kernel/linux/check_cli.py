"""ELF-Kopfbericht für die Portierungsplanung. Keine Freigabe und kein Programmstart."""
import argparse
from pathlib import Path
import struct
import tarfile
import urllib.request
import zlib

HEAD = struct.Struct('<16sHHIQQQIHHHHHH')
PH = struct.Struct('<II6Q')
CAP = 65536
REFS = [
    ('Codex CLI 0.179.0', '@openai/codex/-/codex-0.179.0-linux-arm64.tgz',
     'package/vendor/aarch64-unknown-linux-musl/bin/codex', 524288),
    ('Claude Code 2.1.353 (glibc)', '@anthropic-ai/claude-code-linux-arm64/-/claude-code-linux-arm64-2.1.353.tgz',
     'package/claude', 32768),
    ('Claude Code 2.1.353 (musl)', '@anthropic-ai/claude-code-linux-arm64-musl/-/claude-code-linux-arm64-musl-2.1.353.tgz',
     'package/claude', 32768),
]


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def reference(archive, member, count):
    """Nur den Anfang einer festen npm-Version im RAM lesen. Kein Entpacken auf Platte."""
    url = 'https://registry.npmjs.org/' + archive
    span = f'0-{count-1}'
    request = urllib.request.Request(url, headers={'Range': 'bytes=' + span, 'Accept-Encoding': 'identity'})
    with urllib.request.build_opener(NoRedirect()).open(request, timeout=15) as response:
        if response.status != 206 or not response.headers.get('Content-Range', '').startswith('bytes ' + span + '/'):
            raise ValueError('Kein passender Teilabruf verfügbar')
        data = response.read(count)
    # Der erste Eintrag kann ein anderes Werkzeug sein. Nur kurze reguläre
    # Tar-Einträge überspringen, nie symbolischen Verweisen oder Pfaden folgen.
    raw = zlib.decompressobj(31).decompress(data, 2 << 20)
    start = 0
    while start + 512 <= len(raw):
        entry = tarfile.TarInfo.frombuf(raw[start:start+512], 'utf-8', 'strict')
        if not entry.isreg() or entry.size < 0:
            raise ValueError('Unerwartetes Archivformat')
        start += 512
        if entry.name == member:
            return raw[start:start+min(CAP, entry.size)], entry.size
        start += (entry.size + 511) & ~511
    raise ValueError('Kein Programmkopf im Teilabruf gefunden')


def report(title, data, size):
    if len(data) < HEAD.size or data[:6] != b'\x7fELF\x02\x01':
        raise ValueError('Keine ELF64-Datei mit Little Endian')
    h = HEAD.unpack_from(data)
    if h[9] != PH.size or not 1 <= h[10] <= 1024 or h[5] + h[10]*PH.size > len(data):
        raise ValueError('Programmköpfe unvollständig oder zu groß')
    headers = [PH.unpack_from(data, h[5] + i*PH.size) for i in range(h[10])]
    loads = [p for p in headers if p[0] == 1]
    memory = sum(((p[3] % 4096 + p[6] + 4095) // 4096) * 4096 for p in loads)
    limit = max((p[3] + p[6] for p in loads), default=0)
    print(f'{title} | {size} Byte | ELF machine={h[2]} type={h[1]} | {len(headers)} PHDR')
    print(f'  PT_LOAD {len(loads)} | {memory} Byte in Seiten | Ende exklusiv {limit:#x}')
    reasons = []
    if h[2] != 183 or h[1] != 2:
        reasons.append('kein ARM64 ET_EXEC')
    if size > 16 << 20 or memory > 16 << 20:
        reasons.append('16-MiB-Grenze')
    if size + 32 > 120 << 20:
        reasons.append('LumaFS-Dateigrenze')
    if len(headers) > 16:
        reasons.append('mehr als 16 Programmköpfe')
    if not loads or limit > 0x08000000 or min(p[3] for p in loads) < 0x10000:
        reasons.append('Adressfenster')
    for kind, flags, offset, _, _, length, mem, _ in headers:
        if kind == 3:
            path = data[offset:offset+min(length, 256)].rstrip(b'\0')
            reasons.append('PT_INTERP ' + ascii(path.decode('ascii', 'replace')))
        elif kind == 7:
            reasons.append(f'PT_TLS ({mem} Byte)')
        elif kind == 2:
            reasons.append('PT_DYNAMIC')
        elif kind == 0x6474e551:
            if flags != 6 or mem:
                reasons.append('GNU_STACK mit Zusatzanforderungen')
        elif kind not in (1, 4, 6):
            reasons.append({0x6474e550: 'GNU_EH_FRAME', 0x6474e552: 'GNU_RELRO'}.get(kind, hex(kind)))
    if reasons:
        print('  Erkannte Hindernisse | ' + ', '.join(reasons))
    else:
        print('  Keine der untersuchten Hürden erkannt. Die vollständige ELF-Prüfung erfolgt im Gast.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', action='store_true',
                        help='Drei festgelegte ARM64-Paketanfänge von registry.npmjs.org abrufen')
    parser.add_argument('paths', type=Path, nargs='*', help='Lokale ELF-Datei')
    opts = parser.parse_args()
    if not opts.reference and not opts.paths:
        parser.error('Eine ELF-Datei oder --reference angeben.')
    for path in opts.paths:
        if not path.is_file():
            raise ValueError('Reguläre Datei erforderlich')
        with path.open('rb') as f:
            report(ascii(path.name), f.read(CAP), path.stat().st_size)
    if opts.reference:
        for name, archive, member, count in REFS:
            report(name, *reference(archive, member, count))


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, tarfile.TarError, tarfile.HeaderError, zlib.error) as error:
        raise SystemExit(f'Prüfung fehlgeschlagen. {error}')
