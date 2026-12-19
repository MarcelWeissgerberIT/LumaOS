"""ELF64-Ladetest mit dem unveränderten Rust-Parser, ohne Gaststart.

Von Kernel aus mit python3 -B linux/test_elf.py starten. Alle ELF-Dateien
sind reine Eingabedaten. Die temporäre Hostbibliothek enthält nur den
Parser und die Leseprüfung aus test_elf.rs. Optional prüft --codex PFAD
das lokale Original aus @openai/codex 0.179.0-linux-arm64.
"""
import argparse
import ctypes
import hashlib
import mmap
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BASE = 0x10000
LIMIT = 384 * 1024 * 1024
END = 0x20000000
MAX = 2**64 - 1
ENTRY = BASE + 1020
PH = struct.Struct('<IIQQQQQQ')
STACK = PH.pack(0x6474e551, 6, 0, 0, 0, 0, 0, 0)
CODEX_SHA256 = 'ee3d5dc0b4aa3dd3ad758d580b91dac0e88a464d24e49c4e506d965969bbf6ac'


def build(tmp):
    rustc = os.environ.get('RUSTC')
    if not rustc and shutil.which('rustup'):
        rustc = subprocess.check_output(
            ['rustup', 'which', '--toolchain', 'nightly-2025-03-01', 'rustc'], text=True
        ).strip()
    subprocess.run(['sh', 'linux/examples/build.sh'], cwd=ROOT, check=True)
    obj = tmp / 'parser.o'
    lib = tmp / 'parser.so'
    subprocess.run([
        rustc or 'rustc', '--edition=2021', '--crate-type=lib', '--emit=obj',
        '-C', 'opt-level=2', '-C', 'panic=abort', '-C', 'overflow-checks=off',
        '-C', 'relocation-model=pic', '-Dwarnings', 'linux/test_elf.rs', '-o', obj
    ], cwd=ROOT, check=True)
    subprocess.run([os.environ.get('CLANG') or 'clang', '-shared', obj, '-o', lib], check=True)
    # PyDLL behält den GIL während der synchronen Testaufrufe.
    check = ctypes.PyDLL(str(lib)).check_elf
    check.argtypes = (ctypes.c_void_p, ctypes.c_uint64, ctypes.c_uint64)
    check.restype = ctypes.c_uint64
    return check


def load(va=BASE, off=0, files=1024, mem=1024, flags=5, align=4096):
    return PH.pack(1, flags, off, va, 0, files, mem, align)


def image(*segments, entry=ENTRY):
    ident = b'\x7fELF\x02\x01\x01'
    header = struct.pack('<16sHHIQQQIHHHHHH', ident, 2, 183, 1, entry, 64, 0, 0,
                         64, PH.size, len(segments), 0, 0, 0)
    return (header + b''.join(segments)).ljust(1024, b'\0')


def patch(data, offset, fmt, value):
    out = bytearray(data)
    struct.pack_into('<' + fmt, out, offset, value)
    return bytes(out)


def cases():
    simple = image(load())
    yield 'Minimaldatei', simple, 0
    yield 'Linux-ABI', patch(simple, 7, 'B', 3), 0
    yield '16 Segmente', image(*(load(va=BASE + i*4096) for i in range(16))), 0
    for offset, fmt, value, code in [
        (0, 'B', 0, 1), (4, 'B', 1, 2), (5, 'B', 2, 2), (6, 'B', 0, 6),
        (7, 'B', 99, 2), (8, 'B', 1, 2), (16, 'H', 3, 3), (16, 'H', 1, 10),
        (18, 'H', 62, 2), (20, 'I', 2, 6), (24, 'Q', MAX, 9), (32, 'Q', MAX, 6),
        (40, 'Q', MAX, 6), (48, 'I', 1, 2), (52, 'H', 0, 6), (54, 'H', 24, 6),
        (56, 'H', 0, 6), (56, 'H', 17, 6), (60, 'H', 65535, 6),
    ]:
        yield f'ELF-Feld {offset} = {value}', patch(simple, offset, fmt, value), code

    for align in (0, 1, 4096, 8192, 65536):
        yield f'Ausrichtung {align}', image(load(align=align)), 0
    for align in (2, 1024, 4097, 4194304, MAX):
        yield f'Ausrichtung {align}', image(load(align=align)), 6
    yield '2 MiB', image(load(va=0x200000, align=0x200000), entry=0x200000), 0
    yield 'Seitenversatz', image(load(off=32, files=992)), 6
    yield 'Versatz p_align', image(load(va=0x11000, align=8192)), 6
    yield 'Offset zu groß', image(load(off=MAX)), 5
    yield 'Dateigröße zu groß', image(load(files=MAX)), 5
    yield 'Speichergröße zu groß', image(load(mem=MAX)), 5
    yield 'Datei größer als Segment', image(load(mem=1023)), 6
    yield 'Leeres Segment', image(load(files=0, mem=0)), 6
    yield 'Untergrenze', image(load(va=0xf000)), 5
    last = END - 4096
    yield 'Letzte Seite', image(load(va=last, mem=4096), entry=last), 0
    yield 'Obergrenze', image(load(va=END)), 5
    yield 'Ende zu hoch', image(load(va=last, mem=4097), entry=last), 5
    yield 'Exakt 384 MiB', image(load(mem=LIMIT)), 0
    yield 'Über 384 MiB', image(load(mem=LIMIT+1)), 5
    for extra, code in ((0, 0), (1, 5)):
        part = load(va=BASE+1, off=1, files=1023, mem=LIMIT-1+extra)
        yield f'Seitenanfang +{extra}', image(part), code
        bss = load(va=0x20000, flags=6, files=0, mem=LIMIT-4096+extra)
        yield f'Summe mit BSS +{extra}', image(load(), bss), code
    yield 'Gleiche Seite', image(load(), load(va=BASE+1024, off=1024, files=0)), 8
    yield 'Getrennte Seiten', image(load(), load(va=BASE+4096)), 0
    yield 'Reihenfolge', image(load(va=BASE+4096), load()), 8

    yield 'Einsprung vor Text', image(load(va=BASE+4, off=4, files=1020), entry=BASE), 9
    yield 'Unausgerichtet', image(load(), entry=ENTRY-1), 9
    yield 'Unvollständige Instruktion', image(load(files=1023)), 9
    yield 'Einsprung in BSS', image(load(files=0)), 9
    for flags in (4, 6):
        yield f'Einsprung ohne X, Flags {flags}', image(load(flags=flags)), 9
    for flags in (0, 1, 2, 3, 7, 8, 2**32-1):
        yield f'Rechte {flags}', image(load(flags=flags)), 7
    for kind, code in ((2, 4), (3, 4), (0x6474e553, 10), (0x1234, 10)):
        yield f'Segmenttyp {kind:#x}', image(load(), patch(STACK, 0, 'I', kind)), code
    yield 'Stack RW', image(load(), STACK), 0
    yield 'Stack RWX', image(load(), patch(STACK, 4, 'I', 7)), 7
    yield 'Stack doppelt', image(load(), STACK, STACK), 6
    phdr = PH.pack(6, 4, 64, BASE+64, 0, 112, 112, 8)
    yield 'PHDR', image(phdr, load()), 0
    yield 'PHDR Länge', image(patch(phdr, 32, 'Q', 16), load()), 6
    yield 'PHDR Adresse', image(patch(phdr, 16, 'Q', BASE+72), load()), 6
    note = PH.pack(4, 4, 256, BASE+256, 0, 12, 12, 4)
    yield 'NOTE', image(load(), note), 0
    yield 'NOTE ausführbar', image(load(), patch(note, 4, 'I', 5)), 7
    yield 'NOTE Adresse', image(load(), patch(note, 16, 'Q', BASE+260)), 6

    # RX-Text mit Unwind-Header, TLS-Vorlage im ersten RW-Teil und
    # ein erst im Speicher auf eine ganze Seite aufgefüllter RELRO-Bereich.
    start = BASE + 4096 + 512
    rw = load(va=start, off=512, files=512, mem=8192, flags=6)
    tls = PH.pack(7, 4, 512, start, 0, 128, 256, 8)
    eh = PH.pack(0x6474e550, 4, 480, BASE+480, 0, 16, 16, 4)
    relro = PH.pack(0x6474e552, 4, 512, start, 0, 512, 3584, 1)
    yield 'Statisch mit TLS', image(load(), rw, tls, eh, STACK, relro), 0
    for name, ph in [('TLS', tls), ('EH_FRAME', eh), ('RELRO', relro)]:
        yield name + ' doppelt', image(load(), rw, ph, ph), 6
        yield name + ' ausführbar', image(load(), rw, patch(ph, 4, 'I', 5)), 7
        yield name + ' versetzt', image(load(), rw, patch(ph, 16, 'Q', 0x30000)), 6
    yield 'TLS im Text', image(load(), patch(tls, 16, 'Q', BASE+512)), 6
    yield 'TLS-Ausrichtung', image(load(), rw, patch(tls, 48, 'Q', 0)), 6
    yield 'TLS über LOAD', image(load(), rw, patch(tls, 40, 'Q', 8193)), 6
    yield 'TLS zu groß', image(load(), rw, patch(tls, 40, 'Q', (1 << 20)+1)), 5
    writable_eh = PH.pack(0x6474e550, 4, 512, start, 0, 128, 128, 4)
    yield 'EH_FRAME im RW', image(load(), rw, writable_eh), 6
    yield 'EH_FRAME leer', image(load(), rw, patch(eh, 32, 'Q', 0)), 6
    yield 'RELRO über VA', image(load(), rw, patch(relro, 40, 'Q', MAX)), 5
    yield 'RELRO offenes Ende', image(load(), rw, patch(relro, 40, 'Q', 3583)), 6
    partial = PH.pack(0x6474e552, 4, 520, start+8, 0, 504, 3576, 1)
    yield 'RELRO sperrt fremde Daten', image(load(), rw, partial), 6


def verify(check, codex):
    count = 0

    def expect(name, actual, expected):
        nonlocal count
        if actual != expected:
            raise RuntimeError(f'{name} ergab {actual}, erwartet war {expected}')
        count += 1

    # Die Testschicht muss selbst einen um ein Byte zu kurzen Lesebereich erkennen.
    data = image(load())
    expect('Leseprüfung', check(data, len(data), 63), 255)
    expect('Nullzeiger', check(0, 128, 0), 5)
    expect('Adressüberlauf', check(MAX-31, 256, 0), 5)
    expect('Exaktes Dateilimit', check(data, LIMIT, len(data)), 0)
    expect('Dateilimit', check(1, LIMIT+1, 0), 5)
    for name, data, code in cases():
        expect(name, check(data, len(data), len(data)), code)

    # Die LLD-Beispiele benötigen ihre vollständige Abschnittstabelle. Ohne
    # diese Tabelle erreicht der Test zusätzlich die Grenzen der Segmente.
    # Der Puffer beginnt absichtlich ein Byte hinter der Host-Ausrichtung.
    prefixes = 0
    inputs = {n: (ROOT / 'build' / 'linux' / n).read_bytes() for n in ('echo', 'summe')}
    inputs['ohne Abschnittstabelle'] = image(load(), STACK)
    for name, data in inputs.items():
        buf = ctypes.create_string_buffer(b'!' + data)
        start = ctypes.addressof(buf) + 1
        expect(name, check(start, len(data), len(data)), 0)
        for size in range(len(data)):
            code = check(start, size, size)
            if code == 255 or code == 0:
                raise RuntimeError(f'{name}, {size} Bytes, unerwarteter Prüfcode {code}')
            prefixes += 1
    print(f'ELF PASS | {count} cases, {prefixes} bounded prefixes, echo, summe')
    if codex is not None:
        if not codex.is_file() or codex.stat().st_size != 309405088:
            raise RuntimeError('Codex 0.179.0-linux-arm64 als lokale ELF-Datei angeben')
        # Privates Mapping ohne Schreibzugriff auf die Originaldatei.
        with codex.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_COPY) as data:
            if hashlib.sha256(data).hexdigest() != CODEX_SHA256:
                raise RuntimeError('Unerwartete SHA-256-Prüfsumme der Codex-Datei')
            address = ctypes.addressof(ctypes.c_ubyte.from_buffer(data))
            expect('Codex CLI', check(address, len(data), len(data)), 0)
            print(f'CODEX ELF PASS | 0.179.0-linux-arm64, {len(data)} bytes, SHA-256 OK')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--codex', type=Path, help='Lokales Codex-ELF zusätzlich prüfen')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-elf-') as name:
        verify(build(Path(name)), args.codex)
