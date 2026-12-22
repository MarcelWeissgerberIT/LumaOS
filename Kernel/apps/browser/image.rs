//! Zunder image decoding stays in the unprivileged browser. All offsets are
//! relative to three distinct, preallocated ranges owned by that process.
//! The caller presents pixels only after a successful decode.
use super::{byte, div, get, put, set};
#[path = "image/deflate.rs"]
mod deflate;
#[path = "image/gif.rs"]
mod gif;
#[path = "image/jpeg.rs"]
mod jpeg;
#[path = "image/png.rs"]
mod png;

fn be16(p: u64) -> u64 {
    (byte(p) << 8) | byte(p + 1)
}
fn be32(p: u64) -> u64 {
    (be16(p) << 16) | be16(p + 2)
}
fn le16(p: u64) -> u64 {
    byte(p) | (byte(p + 1) << 8)
}
fn le32(p: u64) -> u64 {
    le16(p) | (le16(p + 2) << 16)
}

fn xor(a: u64, b: u64) -> u64 {
    (a | b) - (a & b)
}
fn crc_table(table: u64) {
    let mut i = 0u64;
    while i < 256 {
        let mut value = i;
        let mut j = 0u64;
        while j < 8 {
            value = xor(value >> 1, (value & 1) * 0xedb88320);
            j = j + 1;
        }
        set(table + i * 8, value);
        i = i + 1;
    }
}
fn crc32(table: u64, mut p: u64, end: u64) -> u64 {
    let mut crc = 0xffffffffu64;
    while p < end {
        let idx = xor(crc & 255, byte(p));
        crc = xor(crc >> 8, get(table + idx * 8));
        p = p + 1;
    }
    0xffffffff - crc
}

fn valid_size(w: u64, h: u64) -> bool {
    w > 0 && w <= 1024 && h > 0 && h <= 1024 && w * h <= 65536
}

fn rgba(p: u64, r: u64, g: u64, b: u64, a: u64) {
    put(p, r);
    put(p + 1, g);
    put(p + 2, b);
    put(p + 3, a);
}

// Windows BITMAPINFOHEADER, BI_RGB. Rows may run up or down. The high
// byte in an uncompressed 32-bit Windows bitmap is reserved, not alpha.
fn bmp(src: u64, n: u64, dst: u64) -> u64 {
    if n < 54
        || le32(src + 2) != n
        || le32(src + 14) != 40
        || le16(src + 26) != 1
        || le32(src + 30) != 0
    {
        return 0;
    }
    let off = le32(src + 10);
    let w = le32(src + 18);
    let signed = le32(src + 22);
    let top = signed >= 0x80000000;
    let h = if top { 0x100000000 - signed } else { signed };
    let depth = le16(src + 28);
    if !valid_size(w, h) || (depth != 24 && depth != 32) || off < 54 {
        return 0;
    }
    let stride = depth >> 3;
    let row = ((w * stride + 3) >> 2) << 2;
    if off + row * h > n {
        return 0;
    }
    let mut y = 0u64;
    let mut d = dst;
    while y < h {
        let mut p = src + off + row * if top { y } else { h - y - 1 };
        let end = p + w * stride;
        while p < end {
            rgba(d, byte(p + 2), byte(p + 1), byte(p), 255);
            d = d + 4;
            p = p + stride;
        }
        y = y + 1;
    }
    w | (h << 16)
}

// dst: 256 KiB (including temporary compressed IDAT data), work: 384 KiB.
// A zero return leaves the destination unsuitable for display.
pub(super) fn decode(src: u64, n: u64, dst: u64, work: u64) -> u64 {
    if n < 8 || n > 262144 {
        return 0;
    }
    if be32(src) == 0x89504e47 && be32(src + 4) == 0x0d0a1a0a {
        png::decode(src, n, dst, work)
    } else if be32(src) == 0x47494638 {
        gif::decode(src, n, dst, work)
    } else if be16(src) == 0xffd8 {
        jpeg::decode(src, n, dst, work)
    } else if be16(src) == 0x424d {
        bmp(src, n, dst)
    } else {
        0
    }
}

// RFC 1952, one HTTP gzip member. Check the declared size before any
// decompression and require the exact byte count and CRC afterwards.
// src, dst and the aligned 4 KiB scratch page must be disjoint.
pub(super) fn gunzip(src: u64, n: u64, dst: u64, cap: u64, work: u64) -> u64 {
    if n < 20 || n > 262144 || be16(src) != 0x1f8b || byte(src + 2) != 8 {
        return 0;
    }
    let flags = byte(src + 3);
    let end = src + n - 8;
    let size = le32(end + 4);
    if flags & 0xe0 != 0 || size == 0 || size > cap || size > 1048576 {
        return 0;
    }
    let mut p = src + 10;
    if flags & 4 != 0 {
        if end - p < 2 {
            return 0;
        }
        let extra = le16(p);
        if extra > end - p - 2 {
            return 0;
        }
        p = p + 2 + extra;
    }
    let mut mask = 8u64;
    while mask <= 16 {
        if flags & mask != 0 {
            while p < end && byte(p) != 0 {
                p = p + 1;
            }
            if p == end {
                return 0;
            }
            p = p + 1;
        }
        mask = mask << 1;
    }
    if flags & 2 != 0 {
        crc_table(work);
        if end - p < 2 || le16(p) != crc32(work, src, p) & 65535 {
            return 0;
        }
        p = p + 2;
    }
    if p >= end || !deflate::raw(p, end, dst, size, 32768, work) {
        return 0;
    }
    crc_table(work);
    if crc32(work, dst, dst + size) != le32(end) {
        return 0;
    }
    size
}
