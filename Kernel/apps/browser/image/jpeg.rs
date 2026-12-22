//! Baseline sequential JPEG (ITU-T T.81, Annex F). One interleaved,
//! Huffman-coded scan. Only one MCU is resident at a time. Color
//! conversion uses nearest-neighbor chroma reconstruction and integer IDCT.
use super::{be16, byte, get, put, rgba, set, valid_size};

// Workspace relative offsets. Up to four quantization tables and eight
// canonical Huffman alphabets. The scratch area ends before 12 KiB.
const HUFF: u64 = 512;
const COMP: u64 = 4608;
const MATRIX: u64 = 5120;
const BLOCK: u64 = 5632;
const TEMP: u64 = 6144;
const PIXELS: u64 = 6656;
const DC_ZERO: u64 = 2048;
const COEFF_ZERO: u64 = 1u64 << 20;
const ROW_ZERO: u64 = 1u64 << 26;

struct Frame {
    work: u64,
    w: u64,
    h: u64,
    n: u64,
    sx: u64,
    sy: u64,
    quant: u64,
    trees: u64,
    interval: u64,
    rgb: bool,
}
impl Frame {
    fn component(&self, i: u64) -> u64 {
        self.work + COMP + 64 * i
    }
    fn header(&mut self, p: u64, n: u64) -> bool {
        if self.n != 0 || n < 6 || byte(p) != 8 {
            return false;
        }
        self.h = be16(p + 1);
        self.w = be16(p + 3);
        self.n = byte(p + 5);
        if !valid_size(self.w, self.h) || (self.n != 1 && self.n != 3) || n != 6 + self.n * 3 {
            return false;
        }
        self.sx = byte(p + 7) >> 4;
        self.sy = byte(p + 7) & 15;
        if self.sx == 0 || self.sx > 2 || self.sy == 0 || self.sy > 2 {
            return false;
        }
        let mut i = 0u64;
        while i < self.n {
            let from = p + 6 + i * 3;
            let to = self.component(i);
            let id = byte(from);
            let table = byte(from + 2);
            if table > 3 || ((i > 0 || self.n == 1) && byte(from + 1) != 17) {
                return false;
            }
            let mut j = 0u64;
            while j < i {
                if get(self.component(j)) == id {
                    return false;
                }
                j = j + 1;
            }
            set(to, id);
            set(to + 8, table);
            set(to + 32, DC_ZERO);
            i = i + 1;
        }
        if self.n == 3 && byte(p + 6) == 82 && byte(p + 9) == 71 && byte(p + 12) == 66 {
            self.rgb = true;
        }
        true
    }

    fn quantization(&mut self, mut p: u64, end: u64) -> bool {
        if p == end {
            return false;
        }
        while p < end {
            let table = byte(p);
            if table > 3 || end - p < 65 {
                return false;
            }
            self.quant = self.quant | (1u64 << table);
            let mut i = 0u64;
            while i < 64 {
                let v = byte(p + 1 + i);
                if v == 0 {
                    return false;
                }
                put(self.work + 64 * table + i, v);
                i = i + 1;
            }
            p = p + 65;
        }
        true
    }

    fn huffman(&mut self, mut p: u64, end: u64) -> bool {
        if p == end {
            return false;
        }
        while p < end {
            let head = byte(p);
            if head & 0xec != 0 || end - p < 17 {
                return false;
            }
            let index = (head >> 4) * 4 + (head & 3);
            let tree = self.work + HUFF + index * 512;
            let mut space = 1u64;
            let mut total = 0u64;
            let mut j = 0u64;
            while j < 16 {
                let count = byte(p + 1 + j);
                // The all-ones prefix is reserved for byte alignment.
                if count >= space * 2 {
                    return false;
                }
                space = space * 2 - count;
                total = total + count;
                put(tree + j, count);
                j = j + 1;
            }
            p = p + 17;
            if total == 0 || total > 256 || total > end - p {
                return false;
            }
            j = 0;
            while j < total {
                let sym = byte(p + j);
                if (index < 4 && sym > 11) || (index >= 4 && sym & 15 > 10) {
                    return false;
                }
                put(tree + 16 + j, sym);
                j = j + 1;
            }
            p = p + total;
            self.trees = self.trees | (1u64 << index);
        }
        true
    }

    fn scan_header(&self, p: u64, n: u64) -> bool {
        if self.n == 0
            || n != 4 + 2 * self.n
            || byte(p) != self.n
            || be16(p + n - 3) != 63
            || byte(p + n - 1) != 0
        {
            return false;
        }
        let mut i = 0u64;
        while i < self.n {
            let comp = self.component(i);
            let q = get(comp + 8);
            let id = byte(p + 1 + i * 2);
            let dc = byte(p + 2 + i * 2) >> 4;
            let ac = byte(p + 2 + i * 2) & 15;
            if id != get(comp)
                || self.quant & (1u64 << q) == 0
                || ac > 3
                || dc > 3
                || self.trees & (1u64 << dc) == 0
                || self.trees & (16u64 << ac) == 0
            {
                return false;
            }
            set(comp + 16, self.work + HUFF + dc * 512);
            set(comp + 24, self.work + HUFF + (ac + 4) * 512);
            i = i + 1;
        }
        true
    }

    fn write_mcu(&self, dst: u64, x: u64, y: u64) {
        let planes = self.work + PIXELS;
        let mut j = 0u64;
        while j < self.sy * 8 && y + j < self.h {
            let mut i = 0u64;
            while i < self.sx * 8 && x + i < self.w {
                let d = dst + 4 * ((y + j) * self.w + x + i);
                let a = byte(planes + j * 16 + i);
                if self.n == 1 {
                    rgba(d, a, a, a, 255);
                } else {
                    let p = planes + (j >> (self.sy - 1)) * 16 + (i >> (self.sx - 1));
                    let b = byte(p + 256);
                    let c = byte(p + 512);
                    if self.rgb {
                        rgba(d, a, b, c, 255);
                    } else {
                        let space = 1u64 << 26;
                        let base = space + (a << 16) + 32768;
                        let r = base + c * 91881 - 128 * 91881;
                        let g = base + 128 * (22554 + 46802) - b * 22554 - c * 46802;
                        let blue = base + b * 116130 - 128 * 116130;
                        rgba(
                            d,
                            clip(r >> 16, 1024),
                            clip(g >> 16, 1024),
                            clip(blue >> 16, 1024),
                            255,
                        );
                    }
                }
                i = i + 1;
            }
            j = j + 1;
        }
    }

    fn scan(&self, p: u64, end: u64, dst: u64) -> bool {
        let mut bits = Stream {
            p,
            end,
            n: 0,
            current: 0,
            ok: true,
        };
        basis(self.work + MATRIX);
        let mut count = 0u64;
        let mut restart = 0u64;
        let mut y = 0u64;
        while y < self.h {
            let mut x = 0u64;
            while x < self.w {
                let reset = self.interval != 0 && count == self.interval;
                if reset {
                    if !bits.marker(208 + restart) {
                        return false;
                    }
                    count = 0;
                    restart = (restart + 1) & 7;
                }
                let mut i = 0u64;
                while i < self.n {
                    let comp = self.component(i);
                    if reset {
                        set(comp + 32, DC_ZERO);
                    }
                    let mut row = 0u64;
                    while row < if i == 0 { self.sy } else { 1 } {
                        let mut col = 0u64;
                        while col < if i == 0 { self.sx } else { 1 } {
                            let out = self.work + PIXELS + i * 256 + row * 128 + col * 8;
                            if !bits.block(self.work, comp, out) {
                                return false;
                            }
                            col = col + 1;
                        }
                        row = row + 1;
                    }
                    i = i + 1;
                }
                self.write_mcu(dst, x, y);
                count = count + 1;
                x = x + self.sx * 8;
            }
            y = y + self.sy * 8;
        }
        bits.marker(217) && bits.p == end
    }
}

struct Stream {
    p: u64,
    end: u64,
    n: u64,
    current: u64,
    ok: bool,
}
impl Stream {
    fn bit(&mut self) -> u64 {
        if self.n == 0 {
            if self.p >= self.end {
                self.ok = false;
                return 0;
            }
            self.current = byte(self.p);
            self.p = self.p + 1;
            if self.current == 255 {
                if self.p == self.end || byte(self.p) != 0 {
                    self.ok = false;
                    return 0;
                }
                self.p = self.p + 1;
            }
            self.n = 8;
        }
        self.n = self.n - 1;
        (self.current >> self.n) & 1
    }
    fn marker(&mut self, m: u64) -> bool {
        let mask = (1u64 << self.n) - 1;
        if !self.ok || self.current & mask != mask || self.p >= self.end || byte(self.p) != 255 {
            return false;
        }
        self.n = 0;
        while self.p < self.end && byte(self.p) == 255 {
            self.p = self.p + 1;
        }
        if self.p == self.end || byte(self.p) != m {
            return false;
        }
        self.p = self.p + 1;
        true
    }
    fn symbol(&mut self, tree: u64) -> u64 {
        let mut first = 0u64;
        let mut code = 0u64;
        let mut index = 0u64;
        let mut len = 0u64;
        while len < 16 {
            code = code * 2 + self.bit();
            if !self.ok {
                return 256;
            }
            let end = first + byte(tree + len);
            if code < end {
                return byte(tree + 16 + index + code - first);
            }
            index = index + end - first;
            first = end * 2;
            len = len + 1;
        }
        256
    }
    // JPEG's additional bits encode a signed value. The rest of the
    // transform uses offsets to stay in the guest's u64 arithmetic.
    fn delta(&mut self, n: u64) -> u64 {
        if n == 0 {
            return DC_ZERO;
        }
        let mut v = 0u64;
        let mut i = 0u64;
        while i < n {
            v = v * 2 + self.bit();
            i = i + 1;
        }
        if v < (1u64 << (n - 1)) {
            DC_ZERO + v + 1 - (1u64 << n)
        } else {
            DC_ZERO + v
        }
    }
    fn block(&mut self, work: u64, comp: u64, out: u64) -> bool {
        let q = work + 64 * get(comp + 8);
        let coeff = work + BLOCK;
        let size = self.symbol(get(comp + 16));
        if size > 11 {
            return false;
        }
        let dc = get(comp + 32) + self.delta(size);
        if !self.ok || dc < DC_ZERO || dc >= 3 * DC_ZERO {
            return false;
        }
        let value = dc - DC_ZERO;
        set(comp + 32, value);
        set(coeff, COEFF_ZERO + value * byte(q) - DC_ZERO * byte(q));
        let mut k = 1u64;
        while k < 64 {
            set(coeff + 8 * k, COEFF_ZERO);
            k = k + 1;
        }
        let order=b"\x00\x01\x08\x10\x09\x02\x03\x0a\x11\x18\x20\x19\x12\x0b\x04\x05\x0c\x13\x1a\x21\x28\x30\x29\x22\x1b\x14\x0d\x06\x07\x0e\x15\x1c\x23\x2a\x31\x38\x39\x32\x2b\x24\x1d\x16\x0f\x17\x1e\x25\x2c\x33\x3a\x3b\x34\x2d\x26\x1f\x27\x2e\x35\x3c\x3d\x36\x2f\x37\x3e\x3f" as *const _ as u64;
        let mut varied = false;
        k = 1;
        while k < 64 {
            let sym = self.symbol(get(comp + 24));
            if sym == 0 {
                break;
            }
            if sym == 240 {
                k = k + 16;
                if k > 64 {
                    return false;
                }
                continue;
            }
            let size = sym & 15;
            k = k + (sym >> 4);
            if sym >= 256 || k >= 64 || size == 0 || size > 10 {
                return false;
            }
            let v = self.delta(size);
            if !self.ok {
                return false;
            }
            let scale = byte(q + k);
            set(
                coeff + byte(order + k) * 8,
                COEFF_ZERO + v * scale - DC_ZERO * scale,
            );
            varied = true;
            k = k + 1;
        }
        if varied {
            idct(work, out);
        } else {
            let c = clip((get(coeff) + 4) >> 3, (COEFF_ZERO >> 3) - 128);
            let mut row = 0u64;
            while row < 8 {
                set(out + row * 16, c * 0x0101010101010101);
                row = row + 1;
            }
        }
        true
    }
}

fn clip(v: u64, zero: u64) -> u64 {
    if v < zero {
        0
    } else if v > zero + 255 {
        255
    } else {
        v - zero
    }
}

// Quantize the cosine basis at 14 fractional bits. Each entry is
// biased by 16384, and the zero-frequency weight is 1/sqrt(2).
fn basis(matrix: u64) {
    let mut x = 0u64;
    while x < 8 {
        let mut k = 0u64;
        while k < 8 {
            let phase = ((2 * x + 1) * k) & 31;
            let p = if phase > 16 { 32 - phase } else { phase };
            let index = if k == 0 {
                4
            } else if p > 8 {
                16 - p
            } else {
                p
            };
            let mag = match index {
                0 => 16384u64,
                1 => 16069,
                2 => 15137,
                3 => 13623,
                4 => 11585,
                5 => 9102,
                6 => 6270,
                7 => 3196,
                _ => 0,
            };
            set(
                matrix + x * 64 + k * 8,
                if p > 8 { 16384 - mag } else { 16384 + mag },
            );
            k = k + 1;
        }
        x = x + 1;
    }
}

const ACC_ZERO: u64 = 1u64 << 50;
fn transform(src: u64, basis: u64, zero: u64) -> u64 {
    let mut sum = ACC_ZERO;
    let mut i = 0u64;
    while i < 64 {
        let v = get(src + i);
        let weight = get(basis + i);
        sum = sum + weight * v + zero * 16384 - weight * zero - v * 16384;
        i = i + 8;
    }
    sum
}

fn idct(work: u64, out: u64) {
    let mut j = 0u64;
    while j < 8 {
        let mut i = 0u64;
        while i < 8 {
            let sum = transform(work + BLOCK + 64 * j, work + MATRIX + 64 * i, COEFF_ZERO);
            set(
                work + TEMP + 64 * i + 8 * j,
                ((sum + 1024) >> 11) + ROW_ZERO - (ACC_ZERO >> 11),
            );
            i = i + 1;
        }
        j = j + 1;
    }
    // One factor of 1/4 and two factors of 2^-14. The first pass
    // already shifted by 11, leaving 19 bits including normalization.
    j = 0;
    while j < 8 {
        let mut i = 0u64;
        while i < 8 {
            let sum = transform(work + TEMP + 64 * i, work + MATRIX + 64 * j, ROW_ZERO);
            let v = clip((sum + (1 << 18)) >> 19, (ACC_ZERO >> 19) - 128);
            put(out + j * 16 + i, v);
            i = i + 1;
        }
        j = j + 1;
    }
}

pub(super) fn decode(src: u64, n: u64, dst: u64, work: u64) -> u64 {
    let mut frame = Frame {
        work,
        w: 0,
        h: 0,
        n: 0,
        sx: 0,
        sy: 0,
        quant: 0,
        trees: 0,
        interval: 0,
        rgb: false,
    };
    let mut p = src + 2;
    let end = src + n;
    let mut segments = 0u64;
    while p < end {
        segments = segments + 1;
        if segments > 512 || byte(p) != 255 {
            return 0;
        }
        while p < end && byte(p) == 255 {
            p = p + 1;
        }
        if end - p < 3 {
            return 0;
        }
        let tag = byte(p);
        let len = be16(p + 1);
        p = p + 3;
        if len < 2 || len - 2 > end - p {
            return 0;
        }
        let stop = p + len - 2;
        let ok = if tag == 192 {
            frame.header(p, len - 2)
        } else if tag == 219 {
            frame.quantization(p, stop)
        } else if tag == 196 {
            frame.huffman(p, stop)
        } else if tag == 221 && len == 4 {
            frame.interval = be16(p);
            true
        } else if tag == 218 {
            if frame.scan_header(p, len - 2) && frame.scan(stop, end, dst) {
                return frame.w | (frame.h << 16);
            }
            return 0;
        } else if (tag >= 224 && tag <= 239) || tag == 254 {
            if tag == 238
                && len >= 14
                && be16(p) == 0x4164
                && be16(p + 2) == 0x6f62
                && byte(p + 4) == 101
            {
                if byte(p + 11) > 1 {
                    return 0;
                }
                frame.rgb = byte(p + 11) == 0;
            }
            true
        } else {
            false
        };
        if !ok {
            return 0;
        }
        p = stop;
    }
    0
}
