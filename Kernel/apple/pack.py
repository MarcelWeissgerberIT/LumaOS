"""Erzeuge ein eigenständiges, statisches Mach-O aus drei ARM64-ELF-Segmenten."""
from pathlib import Path
import struct
import sys

PAGE = 16384
VIRTUAL = 0xfffffe0007004000


def require(ok, message):
    if not ok:
        raise ValueError(message)


def pack(src, out):
    blob = Path(src).read_bytes()
    require(blob[:7] == b'\x7fELF\x02\x01\x01', 'ELF64 erwartet')
    kind, cpu, ver, entry, ph, sh = struct.unpack_from('<HHIQQQ', blob, 16)
    phsize, count, shsize, sections = struct.unpack_from('<4H', blob, 54)
    require((kind, cpu, ver, phsize, count, shsize) == (2, 183, 1, 56, 3, 64),
            'ARM64 mit genau drei LOAD-Segmenten erwartet')
    # Nur PC-relative Verweise und die untersten 12 Bits einer
    # seitenrelativen Adresse sind bei einem 16-KiB-Slide invariant.
    valid = {260, 261, 262, 273, 274, 275, 276, 277, 278, 279, 280, 282, 283, 284, 285, 286, 299}
    relocations = 0
    for i in range(sections):
        at = sh + i * shsize
        section = struct.unpack_from('<I', blob, at+4)[0]
        if section == 4:
            start, size = struct.unpack_from('<QQ', blob, at+24)
            for offset in range(start, start+size, 24):
                code = struct.unpack_from('<I', blob, offset+8)[0]
                require(code in valid, f'Nicht verschiebbarer Verweistyp {code}')
                relocations += 1
        require(section not in (6, 9, 11), 'Dynamische Sektion')
    require(relocations > 0, 'Relokationsprotokoll fehlt')
    image = bytearray(PAGE)
    segments = [(b'_HDR', 0, PAGE, 1)]
    for i, (name, flags, access) in enumerate(((b'TEXT', 5, 5), (b'RODA', 4, 1), (b'DATA', 6, 3))):
        typ, perms, offset, va, pa, size, total, align = struct.unpack_from('<II6Q', blob, ph+i*phsize)
        require(typ == 1 and perms == flags and align == PAGE and va == pa == len(image)
                and total >= size and total > 0 and not total % PAGE and offset+size <= len(blob),
                f'Fehlerhaftes Segment {name!r}')
        image.extend(blob[offset:offset+size])
        image.extend(bytes(total-size))
        segments.append((name, va, total, access))
    require(entry == PAGE + 64, 'Unerwarteter Startvektor')
    thread = struct.pack('<4I32QQII', 5, 288, 6, 68, *([0]*32), VIRTUAL+entry, 0, 0)
    commands = bytearray(thread)
    for name, pos, size, rights in segments:
        commands.extend(struct.pack('<II16s4Q4I', 0x19, 72, name, VIRTUAL+pos,
                                    size, pos, size, rights, rights, 0, 0))
    header = struct.pack('<8I', 0xfeedfacf, 0x0100000c, 2, 12, 5, len(commands), 4, 0)
    image[:len(header)+len(commands)] = header + commands
    Path(out).write_bytes(image)
    print(f'MACHO PASS | ARM64 | {len(image)} bytes | offset={entry:#x} | '
          f'R/RX/R/RW | {relocations} slide-safe references')


def embed(path, output):
    # Detect accidental damage before running init. Authentication of the
    # whole image is a separate responsibility of the platform boot chain.
    import binascii
    data = Path(path).read_bytes()
    require(0 < len(data) <= PAGE and len(data) % 4 == 0, 'invalid init length')
    Path(output).write_text(
        f'pub const SIZE: u64 = {len(data)};\n'
        f'pub const CRC: u64 = {binascii.crc32(data)};\n'
        f'pub const INIT: &[u8; {len(data)}] = include_bytes!("init.bin");\n')


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--embed':
        embed(sys.argv[2], sys.argv[3])
    else:
        pack(sys.argv[1], sys.argv[2])
