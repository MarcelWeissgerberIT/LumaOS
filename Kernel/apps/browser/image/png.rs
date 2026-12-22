//! PNG scanlines and Adam7 passes. Decode only the default image, even
//! when animation metadata is present. Every chunk's CRC is checked.
use super::{be16, be32, byte, crc32, crc_table, deflate, put, rgba, valid_size};

const RAW_LIMIT: u64 = 360 * 1024;
const IHDR: u64 = 0x49484452;
const IDAT: u64 = 0x49444154;
const IEND: u64 = 0x49454e44;
const PLTE: u64 = 0x504c5445;
const TRNS: u64 = 0x74524e53;

struct Header {
    w: u64,
    h: u64,
    depth: u64,
    kind: u64,
    bits: u64,
    step: u64,
    first_pass: u64,
    palette: u64,
    colors: u64,
    alpha: u64,
    alpha_len: u64,
}

fn diff(a: u64, b: u64) -> u64 {
    if a > b {
        a - b
    } else {
        b - a
    }
}
fn paeth(left: u64, up: u64, corner: u64) -> u64 {
    let a = diff(up, corner);
    let b = diff(left, corner);
    let c = diff(left + up, corner * 2);
    if a <= b && a <= c {
        left
    } else if b <= c {
        up
    } else {
        corner
    }
}

fn unfilter(row: u64, n: u64, step: u64, previous: u64) -> bool {
    let filter = byte(row - 1);
    if filter > 4 {
        return false;
    }
    if filter == 0 {
        return true;
    }
    let mut i = 0u64;
    while i < n {
        let left = if i >= step { byte(row + i - step) } else { 0 };
        let up = if previous != 0 { byte(previous + i) } else { 0 };
        let predict = if filter == 1 {
            left
        } else if filter == 2 {
            up
        } else if filter == 3 {
            (left + up) >> 1
        } else {
            let corner = if i >= step && previous != 0 {
                byte(previous + i - step)
            } else {
                0
            };
            paeth(left, up, corner)
        };
        put(row + i, (byte(row + i) + predict) & 255);
        i = i + 1;
    }
    true
}

impl Header {
    fn valid(&mut self, src: u64) -> bool {
        if !valid_size(self.w, self.h) || be16(src + 10) != 0 || byte(src + 12) > 1 {
            return false;
        }
        self.first_pass = if byte(src + 12) == 0 { 7 } else { 0 };
        let channels = match self.kind {
            0 => 1u64,
            2 => 3,
            3 => 1,
            4 => 2,
            6 => 4,
            _ => return false,
        };
        let d = self.depth;
        if !(d == 8
            || (d == 16 && self.kind != 3)
            || ((d == 1 || d == 2 || d == 4) && (self.kind == 0 || self.kind == 3)))
        {
            return false;
        }
        self.bits = channels * d;
        self.step = (self.bits + 7) >> 3;
        true
    }

    fn pixel(&self, row: u64, x: u64, d: u64) -> bool {
        let p = row + x * self.step;
        if self.kind == 0 || self.kind == 3 {
            let depth = self.depth;
            let sample = if depth == 16 {
                be16(p)
            } else {
                let bit = x * depth;
                (byte(row + (bit >> 3)) >> (8 - depth - (bit & 7))) & ((1u64 << depth) - 1)
            };
            if self.kind == 3 {
                if sample >= self.colors {
                    return false;
                }
                let color = self.palette + sample * 3;
                let opacity = if sample < self.alpha_len {
                    byte(self.alpha + sample)
                } else {
                    255
                };
                rgba(d, byte(color), byte(color + 1), byte(color + 2), opacity);
            } else {
                let gray = match depth {
                    1 => sample * 255,
                    2 => sample * 85,
                    4 => sample * 17,
                    8 => sample,
                    _ => sample >> 8,
                };
                let opacity = if self.alpha_len != 0 && sample == be16(self.alpha) {
                    0
                } else {
                    255
                };
                rgba(d, gray, gray, gray, opacity);
            }
        } else {
            // Use the high byte of each 16-bit sample for display. tRNS
            // comparisons must use both bytes before the conversion.
            let step = self.depth >> 3;
            let r = byte(p);
            if self.kind == 4 {
                rgba(d, r, r, r, byte(p + step));
            } else {
                let g = byte(p + step);
                let b = byte(p + step * 2);
                let a = if self.kind == 6 {
                    byte(p + step * 3)
                } else if self.alpha_len == 0 {
                    255
                } else {
                    let clear = if step == 1 {
                        r == be16(self.alpha)
                            && g == be16(self.alpha + 2)
                            && b == be16(self.alpha + 4)
                    } else {
                        be32(p) == be32(self.alpha) && be16(p + 4) == be16(self.alpha + 4)
                    };
                    if clear {
                        0
                    } else {
                        255
                    }
                };
                rgba(d, r, g, b, a);
            }
        }
        true
    }

    // One traversal computes the exact inflate bound. The second undoes
    // filtering in-place and scatters pixels into the same final raster.
    fn passes(&self, raw: u64, dst: u64, draw: bool) -> u64 {
        // Four bytes per pass: start x,y and log2 of the two increments.
        let table=b"\x00\x00\x03\x03\x04\x00\x03\x03\x00\x04\x02\x03\x02\x00\x02\x02\x00\x02\x01\x02\x01\x00\x01\x01\x00\x01\x00\x01\x00\x00\x00\x00" as *const _ as u64;
        let mut pass = self.first_pass;
        let mut at = raw;
        while pass < if self.first_pass == 7 { 8 } else { 7 } {
            let spec = table + pass * 4;
            let x0 = byte(spec);
            let mut y = byte(spec + 1);
            let shift = byte(spec + 2);
            let dx = 1u64 << shift;
            let dy = 1u64 << byte(spec + 3);
            pass = pass + 1;
            if x0 >= self.w || y >= self.h {
                continue;
            }
            let width = (self.w - x0 + dx - 1) >> shift;
            let row_bytes = (width * self.bits + 7) >> 3;
            let mut previous = 0u64;
            while y < self.h {
                let row = at + 1;
                at = row + row_bytes;
                if at > raw + RAW_LIMIT {
                    return 0;
                }
                if draw {
                    if !unfilter(row, row_bytes, self.step, previous) {
                        return 0;
                    }
                    let mut i = 0u64;
                    while i < width {
                        if !self.pixel(row, i, dst + 4 * (y * self.w + x0 + dx * i)) {
                            return 0;
                        }
                        i = i + 1;
                    }
                }
                previous = row;
                y = y + dy;
            }
        }
        at - raw
    }
}

pub(super) fn decode(src: u64, n: u64, dst: u64, work: u64) -> u64 {
    if n < 33 {
        return 0;
    }
    let mut h = Header {
        w: be32(src + 16),
        h: be32(src + 20),
        depth: byte(src + 24),
        kind: byte(src + 25),
        bits: 0,
        step: 0,
        first_pass: 0,
        palette: 0,
        colors: 0,
        alpha: 0,
        alpha_len: 0,
    };
    let table = work + RAW_LIMIT;
    crc_table(table);
    let mut at = src + 8;
    let end = src + n;
    let mut compressed = 0u64;
    let mut started = false;
    let mut closed = false;
    let mut chunks = 0u64;
    while end - at >= 12 {
        let len = be32(at);
        let tag = be32(at + 4);
        let p = at + 8;
        chunks = chunks + 1;
        if chunks > 2048 || len > end - p - 4 || crc32(table, at + 4, p + len) != be32(p + len) {
            return 0;
        }
        at = p + len + 4;
        if chunks == 1 {
            if tag != IHDR || len != 13 || !h.valid(p) {
                return 0;
            }
            continue;
        }
        if tag == IDAT {
            if closed || (h.kind == 3 && h.colors == 0) {
                return 0;
            }
            started = true;
            // Each byte is in a separate, non-overlapping input chunk.
            // Their total cannot exceed n (the size of the destination).
            let mut i = 0u64;
            while i < len {
                put(dst + compressed, byte(p + i));
                compressed = compressed + 1;
                i = i + 1;
            }
            continue;
        }
        if started {
            closed = true;
        }
        if tag == PLTE {
            if started
                || h.colors != 0
                || h.alpha_len != 0
                || h.kind == 0
                || h.kind == 4
                || len == 0
                || len > 768
            {
                return 0;
            }
            h.colors = super::div(len, 3);
            if h.colors * 3 != len || (h.kind == 3 && h.colors > 1u64 << h.depth) {
                return 0;
            }
            h.palette = p;
        } else if tag == TRNS {
            if started
                || h.alpha_len != 0
                || len == 0
                || !((h.kind == 0 && len == 2)
                    || (h.kind == 2 && len == 6)
                    || (h.kind == 3 && len <= h.colors))
            {
                return 0;
            }
            h.alpha = p;
            h.alpha_len = len;
        } else if tag == IEND {
            if at != end || !started || len != 0 {
                return 0;
            }
            let size = h.passes(work, dst, false);
            if size == 0
                || !deflate::unpack(dst, compressed, work, size, table)
                || h.passes(work, dst, true) != size
            {
                return 0;
            }
            return h.w | (h.h << 16);
        } else if tag & 0x20000000 == 0 {
            return 0;
        }
    }
    0
}
