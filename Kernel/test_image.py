"""Zunder image tests. Host-only fixtures use Python's standard zlib.

Build just the guest Rust decoder with a checked native memory adapter.
Tests run offline with no graphical desktop, user files or network calls.
"""
from pathlib import Path
import os
import struct
import subprocess
import tempfile
import zlib

ROOT = Path(__file__).resolve().parent
HARNESS = r'''
use std::io::{self, Read};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[path = "PATH"]
mod image;
const OUTPUT: usize = 262144;
const SCRATCH: usize = 393216;
static BASE: AtomicU64 = AtomicU64::new(0);
static LIMIT: AtomicU64 = AtomicU64::new(0);
static END: AtomicU64 = AtomicU64::new(0);
fn checked(p: u64, n: u64) {
    let base = BASE.load(Relaxed);
    let within_output = p >= base && p + n <= base + LIMIT.load(Relaxed);
    let within_work = p >= base + OUTPUT as u64 + 64 && p + n <= END.load(Relaxed);
    assert!(within_output || within_work);
}
fn put(p: u64, v: u64) {
    checked(p, 1);
    unsafe {
        *(p as *mut u8) = v as u8;
    }
}
fn byte(p: u64) -> u64 {
    unsafe { *(p as *const u8) as u64 }
}
fn set(p: u64, v: u64) {
    checked(p, 8);
    unsafe {
        *(p as *mut u64) = v;
    }
}
fn get(p: u64) -> u64 {
    checked(p, 8);
    unsafe { *(p as *const u64) }
}
fn div(a: u64, b: u64) -> u64 {
    a / b
}
fn main() {
    let mut input = io::stdin().lock();
    let mut count = 0;
    let mut storage = vec![0u64; (OUTPUT + 64 + SCRATCH) / 8];
    let base = storage.as_mut_ptr() as u64;
    BASE.store(base, Relaxed);
    loop {
        let mut header = [0u8; 8];
        input.read_exact(&mut header).unwrap();
        let op = u32::from_le_bytes(header[..4].try_into().unwrap());
        let compressed = op & (1 << 31) != 0;
        let n = (op & 0x7fff_ffff) as usize;
        if n == 0 {
            break;
        }
        let expected = u32::from_le_bytes(header[4..].try_into().unwrap()) as u64;
        let mut data = vec![0u8; n];
        input.read_exact(&mut data).unwrap();
        let src = data.as_ptr() as u64;
        let work = base + OUTPUT as u64 + 64;
        let actual = if compressed {
            let mut limit = [0u8; 4];
            input.read_exact(&mut limit).unwrap();
            let cap = u32::from_le_bytes(limit) as u64;
            LIMIT.store(cap, Relaxed);
            END.store(work + 4096, Relaxed);
            image::gunzip(src, n as u64, base, cap, work)
        } else {
            LIMIT.store(OUTPUT as u64, Relaxed);
            END.store(work + SCRATCH as u64, Relaxed);
            image::decode(src, n as u64, base, work)
        };
        count += 1;
        assert_eq!(actual, expected, "fixture {count}");
        if expected > 0 {
            let bytes = if compressed {
                expected
            } else {
                4 * (expected >> 16) * (expected & 65535)
            };
            let mut want = vec![0u8; bytes as usize];
            input.read_exact(&mut want).unwrap();
            for i in 0..bytes {
                let actual = byte(base + i);
                let reference = want[i as usize] as u64;
                assert_eq!(actual, reference, "fixture {count} byte {i}");
            }
        }
    }
    println!("ZUNDER IMAGE PASS | {count} decoder fixtures");
}
'''


def chunk(tag, data=b''):
    return (struct.pack('>I', len(data)) + tag + data
            + struct.pack('>I', zlib.crc32(tag + data)))


def png(w, h, kind, pixels, depth=8, extra=b'', interlace=0, stream=None):
    if stream is None:
        stream = zlib.compress(pixels)
    header = struct.pack('>IIBBBBB', w, h, depth, kind, 0, 0, interlace)
    # Split the zlib header, the DEFLATE payload and the checksum.
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header) + extra
            + b''.join(chunk(b'IDAT', s) for s in
                       [stream[:1], stream[1:4], stream[4:-3], stream[-3:]])
            + chunk(b'IEND'))


def fixture(data, w=0, h=0, expected=b''):
    assert len(expected) == w * h * 4
    return struct.pack('<II', len(data), w | h << 16) + data + expected


def filtered(w, h, rgba):
    data = bytearray()
    for y in range(h):
        mode = y % 5
        data.append(mode)
        for i in range(w * 4):
            p = y * w * 4 + i
            a = rgba[p - 4] if i >= 4 else 0
            b = rgba[p - w * 4] if y else 0
            c = rgba[p - w * 4 - 4] if y and i >= 4 else 0
            predictor = min((a, b, c), key=lambda x: abs(a + b - c - x))
            data.append((rgba[p] - (0, a, b, (a + b) // 2, predictor)[mode]) % 256)
    return bytes(data)



def jpeg(width, height, samples, entropy, restart=None):
    """Minimal 8-bit baseline stream with unit quantization and 2-bit codes.

    DC and AC alphabets use 00 for zero and 01 for a 7-bit value.
    """
    def segment(tag, payload):
        return struct.pack('>HH', tag, len(payload) + 2) + payload

    frame = struct.pack('>BHHB', 8, height, width, len(samples))
    frame += b''.join(bytes([i+1, mode, 0]) for i, mode in enumerate(samples))
    scan = bytes([len(samples)]) + b''.join(bytes([i+1, 0]) for i in range(len(samples)))
    prefix = b'\x00\x02' + bytes(14) + b'\x00\x07'
    return (b'\xff\xd8' + segment(0xffdb, b'\0'+bytes([1])*64)
            + segment(0xffc0, frame) + segment(0xffc4, b'\0'+prefix+b'\x10'+prefix)
            + (segment(0xffdd, struct.pack('>H', restart)) if restart else b'')
            + segment(0xffda, scan+b'\x00\x3f\x00') + entropy + b'\xff\xd9')


def entropy(bits):
    bits += '1' * (-len(bits) % 8)
    return int(bits, 2).to_bytes(len(bits)//8, 'big').replace(b'\xff', b'\xff\x00')


def jpeg_checks():
    from math import cos, pi, sqrt
    gray = bytes([128]*3 + [255])
    light = bytes([136]*3 + [255])
    dc = '01100000000'
    ac = '0001100000000'
    zero = '0000'
    yield fixture(jpeg(8, 8, [17], entropy(dc)), 8, 8, light*64)
    row = b''.join(bytes([round(128+16*cos((2*i+1)*pi/16)/sqrt(2))]*3+[255])
                   for i in range(8))
    yield fixture(jpeg(8, 8, [17], entropy(ac)), 8, 8, row*8)
    yield fixture(jpeg(9, 8, [17], entropy(dc+zero)), 9, 8, light*72)
    blocks = entropy(dc) + b'\xff\xd0' + entropy(zero)
    yield fixture(jpeg(9, 8, [17], blocks, 1), 9, 8, (light*8+gray)*8)
    yield fixture(jpeg(9, 8, [17], blocks.replace(b'\xd0', b'\xd3'), 1))
    color = bytes([139, 122, 128, 255])
    for h, v in [(1, 1), (1, 2), (2, 1), (2, 2)]:
        w, height = 8*h-1, 8*v-3
        data = jpeg(w, height, [h*16+v, 17, 17], entropy(zero*(h*v+1)+dc))
        yield fixture(data, w, height, color*w*height)
    valid = jpeg(8, 8, [17], entropy(ac))
    yield fixture(valid.replace(b'\xff\xc0', b'\xff\xc2'))
    yield fixture(valid.replace(b'\xff\xc4', b'\xff\xe0'))
    yield fixture(valid.replace(b'\xff\xdb', b'\xff\xe0'))
    yield fixture(jpeg(8, 8, [17], entropy('1111111111111111')))
    yield fixture(jpeg(1025, 8, [17], entropy(zero)))
    for i in range(1, len(valid)):
        yield fixture(valid[:i])


def gzip_checks():
    import gzip

    def frame(data, expected=b'', limit=262144):
        return struct.pack('<II', len(data) | 1 << 31, len(expected)) + data + struct.pack('<I', limit) + expected

    body = b'<h1>External</h1>' * 7000
    data = gzip.compress(body, mtime=0)
    yield frame(data, body)
    yield frame(gzip.compress(bytes(262144)), bytes(262144))
    yield frame(gzip.compress(bytes(262145)))
    yield frame(data, limit=len(body)-1)
    yield frame(data + data)
    yield frame(data + b'!')
    yield frame(data[:-8] + b'!' + data[-8:])
    # Optional extra area, filename, comment and FHCRC.
    hdr = data[:3] + b'\x1f' + data[4:10] + b'\x05\0AA\x01\0!doc\0note\0'
    info = hdr + struct.pack('<H', zlib.crc32(hdr)&65535) + data[10:]
    yield frame(info, body)
    yield frame(info.replace(b'doc', b'bad'))
    yield frame(info.replace(b'\x05\0AA', b'\xff\xffAA'))
    yield frame(data[:3] + b'\x08' + data[4:10] + b'abcd' + data[-8:])
    for pos, bit in [(0, 1), (2, 1), (3, 128), (-8, 1), (-1, 1), (-4, 1)]:
        invalid = bytearray(data)
        invalid[pos] ^= bit
        yield frame(invalid)
    for n in range(1, len(data), 5):
        yield frame(data[:n])


def gif_checks():
    red, green = b'\xff\0\0\xff', b'\0\xff\0\xff'
    palette = red[:3] + green[:3]

    def gif(w, h, stream, flags=0, control=b'', local=False):
        head = b'GIF89a' + struct.pack('<HHBBB', w, h, 0 if local else 128, 0, 0)
        desc = struct.pack('<BHHHHB', 44, 0, 0, w, h, flags | (128 if local else 0))
        data = b''.join(bytes([1, c]) for c in stream)
        return (head + (b'' if local else palette) + control + desc
                + (palette if local else b'') + b'\x02' + data + b'\0;')

    def bits(seq):
        code = sum(c << (i*3) for i, c in enumerate(seq))
        return code.to_bytes((3*len(seq)+7)//8, 'little')

    pair = bits([4, 0, 1, 5])
    yield fixture(gif(2, 1, pair), 2, 1, red+green)
    yield fixture(gif(2, 1, pair, local=True), 2, 1, red+green)
    yield fixture(gif(2, 1, pair, control=b'!\xf9\x04\x01\0\0\x01\0'), 2, 1, red+bytes(4))
    order = [0, 1, 1, 0, 1, 0, 1, 0, 0]
    interlaced = [0, 8, 4, 2, 6, 1, 3, 5, 7]
    stream = bits([c for i in interlaced for c in (4, order[i])] + [5])
    yield fixture(gif(1, 9, stream, flags=64), 1, 9, b''.join([red, green][c] for c in order))
    # Clear, green, green twice, green three times, end (now four bits).
    stream = (4 + (1<<3) + (6<<6) + (7<<9) + (5<<12)).to_bytes(2, 'little')
    yield fixture(gif(6, 1, stream), 6, 1, green*6)
    yield fixture(gif(5, 1, stream))
    yield fixture(gif(1, 1, bits([4, 3, 5])))
    yield fixture(gif(1, 1, bits([4, 6, 5])))
    yield fixture(gif(1, 1, bits([4, 1, 7, 5])))
    yield fixture(gif(1, 1, bits([4, 1, 5]))[:-1])
    yield fixture(gif(1, 1, bits([4, 1, 5]))+b'x')
    yield fixture(gif(1, 1, bits([4, 1, 5]), control=b'!\xfe\xff'))


def checks():
    yield from gif_checks()
    yield from gzip_checks()
    yield from jpeg_checks()
    w, h = 89, 73
    rgba = bytes((i * 3 + i // 7 + i // 19) % 256 for i in range(w * h * 4))
    scan = filtered(w, h, rgba)
    for level, strategy in [(0, 0), (6, zlib.Z_FIXED), (9, 0)]:
        encoder = zlib.compressobj(level, zlib.DEFLATED, 15, 8, strategy)
        encoded = encoder.compress(scan) + encoder.flush()
        yield fixture(png(w, h, 6, scan, stream=encoded), w, h, rgba)
    passes = bytearray()
    for x0, y0, dx, dy in [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4),
                            (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]:
        for y in range(y0, h, dy):
            passes.append(0)
            for x in range(x0, w, dx):
                offset = 4 * (y*w+x)
                passes.extend(rgba[offset:offset+4])
    yield fixture(png(w, h, 6, passes, interlace=1), w, h, rgba)
    solid = b'\x10\x22\x33\xff'
    yield fixture(png(256, 256, 6, (b'\0' + solid*256)*256), 256, 256, solid*65536)
    yield fixture(png(1, 1, 2, b'\0'+solid[:3]), 1, 1, solid)
    yield fixture(png(2, 1, 0, b'\0\x02', depth=1), 2, 1, b'\0\0\0\xff'*2)
    yield fixture(png(2, 1, 0, b'\0\x02', depth=4), 2, 1, b'\0\0\0\xff"""\xff')
    yield fixture(png(1, 1, 4, b'\0\x90\x80'), 1, 1, b'\x90'*3+b'\x80')
    payload = b'\x10\x08\x20\x10\x30\x38'
    yield fixture(png(1, 1, 2, b'\0'+payload, depth=16, extra=chunk(b'tRNS', payload)),
                  1, 1, b'\x10\x20\x30\0')
    palette = chunk(b'PLTE', b'\xff\0\0\0\xff\0') + chunk(b'tRNS', b'\x77')
    yield fixture(png(2, 1, 3, b'\0\x10', 2, palette), 2, 1, b'\xff\0\0\x77\0\xff\0\xff')
    yield fixture(png(1, 1, 3, b'\0\x03', 8, palette))
    yield fixture(png(1, 1, 3, b'\0\x00'))
    yield fixture(png(1, 1, 0, b'\0\xaa', extra=chunk(b'BADX')))
    yield fixture(png(1, 1, 0, b'\0\xaa', extra=chunk(b'good')), 1, 1, b'\xaa'*3+b'\xff')
    yield fixture(png(1, 1, 0, b'\x05\x00'))
    yield fixture(png(1, 1, 0, b'\0'*3))
    yield fixture(png(257, 256, 0, b'\0'*66048))
    yield fixture(png(1, 1025, 0, b'\0'*2050))
    yield fixture(png(1, 1, 0, b'\0'*262144))
    stream = zlib.compress(scan)
    for cut in (1, 6, 9, len(stream)-5):
        yield fixture(png(w, h, 6, scan, stream=stream[:cut]))
    yield fixture(png(w, h, 6, scan, stream=stream[:-1]+bytes([stream[-1]^1])))
    yield fixture(png(w, h, 6, scan, stream=stream+b'!'))
    valid = png(1, 1, 2, b'\0'+solid[:3])
    yield fixture(valid+b'!')
    yield fixture(valid[:-1]+bytes([valid[-1]^1]))
    for i in range(1, len(valid)):
        yield fixture(valid[:i])
    for height in [-2, 2]:
        bmp = (struct.pack('<2sIII', b'BM', 62, 0, 54) +
               struct.pack('<IiiHHIIIIII', 40, 1, height, 1, 24, 0, 8, 0, 0, 0, 0) +
               b'\x30\x20\x10\0\x60\x50\x40\0')
        pair = [b'\x10\x20\x30\xff', b'\x40\x50\x60\xff']
        yield fixture(bmp, 1, 2, b''.join(pair if height < 0 else pair[::-1]))
        yield fixture(bmp[:-1])


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as name:
        work = Path(name)
        path = ROOT / 'apps/browser/image.rs'
        (work/'test.rs').write_text(HARNESS.replace('PATH', str(path)))
        subprocess.run([os.environ.get('HOST_RUSTC', 'rustc'), '--edition=2021', '-O', '-Dwarnings',
                        'test.rs', '-o', 'check'], cwd=work, check=True)
        subprocess.run([str(work/'check')], input=b''.join(checks())+bytes(8), check=True)
