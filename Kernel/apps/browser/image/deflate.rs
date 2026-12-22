//! RFC 1950 and RFC 1951. The caller supplies the exact decoded size.
//! No dictionary, output growth or lookups preceding the decoded prefix.
use super::{byte, div, get, put, set};

struct Bits {
    p: u64,
    end: u64,
    bits: u64,
    available: u64,
    ok: bool,
}

impl Bits {
    fn take(&mut self, n: u64) -> u64 {
        while self.available < n {
            if self.p >= self.end {
                self.ok = false;
                return 0;
            }
            self.bits = self.bits | (byte(self.p) << self.available);
            self.available = self.available + 8;
            self.p = self.p + 1;
        }
        let val = self.bits & ((1u64 << n) - 1);
        self.bits = self.bits >> n;
        self.available = self.available - n;
        val
    }

    fn align(&mut self) {
        self.bits = 0;
        self.available = 0;
    }

    // Canonical codes in increasing order. Return a sentinel for invalid
    // prefixes, missing distance codes and truncated symbols.
    fn symbol(&mut self, tree: u64) -> u64 {
        let mut start = 0u64;
        let mut idx = 0u64;
        let mut code = 0u64;
        let mut len = 1u64;
        while len <= 15 {
            code = (code << 1) | self.take(1);
            let stop = start + get(tree + len * 8);
            if code < stop {
                if !self.ok {
                    return 65536;
                }
                return get(tree + 256 + (idx + code - start) * 8);
            }
            idx = idx + stop - start;
            start = stop << 1;
            len = len + 1;
        }
        65536
    }

    // Maximum 286 literal/length and 32 distance lengths, represented
    // jointly so a repeat can straddle the two alphabets.
    fn dynamic(&mut self, lengths: u64, lit: u64, dist: u64) -> bool {
        let nl = 257 + self.take(5);
        let nd = 1 + self.take(5);
        let nc = 4 + self.take(4);
        if !self.ok || nl > 286 {
            return false;
        }
        let order = b"\x10\x11\x12\x00\x08\x07\x09\x06\x0a\x05\x0b\x04\x0c\x03\x0d\x02\x0e\x01\x0f"
            as *const _ as u64;
        let mut i = 0u64;
        while i < 19 {
            put(
                lengths + byte(order + i),
                if i < nc { self.take(3) } else { 0 },
            );
            i = i + 1;
        }
        if !self.ok || !build(lit, lengths, 19, false) {
            return false;
        }
        i = 0;
        while i < nl + nd {
            let code = self.symbol(lit);
            let mut value = 0u64;
            let count = if code < 16 {
                value = code;
                1u64
            } else if code == 16 && i > 0 {
                value = byte(lengths + i - 1);
                3 + self.take(2)
            } else if code == 17 {
                3 + self.take(3)
            } else if code == 18 {
                11 + self.take(7)
            } else {
                return false;
            };
            if !self.ok || i + count > nl + nd {
                return false;
            }
            let end = i + count;
            while i < end {
                put(lengths + i, value);
                i = i + 1;
            }
        }
        byte(lengths + 256) != 0
            && build(lit, lengths, nl, true)
            && build(dist, lengths + nl, nd, true)
    }

    fn inflate(&mut self, dst: u64, len: u64, window: u64, work: u64) -> bool {
        let end = dst + len;
        let mut out = dst;
        let lit = work + 512;
        let dist = work + 3072;
        let mut blocks = 0u64;
        loop {
            let last = self.take(1);
            let kind = self.take(2);
            blocks = blocks + 1;
            if !self.ok || blocks > 1024 || kind == 3 {
                return false;
            }
            if kind == 0 {
                self.align();
                let n = self.take(16);
                let check = self.take(16);
                if !self.ok || n + check != 65535 || n > end - out || n > self.end - self.p {
                    return false;
                }
                let until = out + n;
                while out < until {
                    put(out, byte(self.p));
                    out = out + 1;
                    self.p = self.p + 1;
                }
            } else {
                if kind == 1 {
                    fixed(work, lit, dist);
                } else if !self.dynamic(work, lit, dist) {
                    return false;
                }
                loop {
                    let sym = self.symbol(lit);
                    if sym == 256 {
                        break;
                    }
                    if sym < 256 {
                        if out == end {
                            return false;
                        }
                        put(out, sym);
                        out = out + 1;
                    } else if sym <= 285 {
                        let amount = if sym == 285 {
                            258u64
                        } else if sym < 265 {
                            sym - 254
                        } else {
                            let x = ((sym - 257) >> 2) - 1;
                            3 + ((4 + ((sym - 257) & 3)) << x) + self.take(x)
                        };
                        let d = self.symbol(dist);
                        if d > 29 {
                            return false;
                        }
                        let back = if d < 4 {
                            d + 1
                        } else {
                            let x = (d >> 1) - 1;
                            1 + ((2 + (d & 1)) << x) + self.take(x)
                        };
                        if !self.ok || back > window || back > out - dst || amount > end - out {
                            return false;
                        }
                        let until = out + amount;
                        while out < until {
                            put(out, byte(out - back));
                            out = out + 1;
                        }
                    } else {
                        return false;
                    }
                }
            }
            if last != 0 {
                return self.ok && self.p == self.end && out == end;
            }
        }
    }
}

// 16 counts, 16 offsets and up to 288 values indexed by canonical code.
// The single-symbol exception applies only to the data alphabets. A
// missing distance alphabet is legal as long as all output is literal.
fn build(tree: u64, lengths: u64, n: u64, data: bool) -> bool {
    let mut i = 0u64;
    while i < 16 {
        set(tree + i * 8, 0);
        i = i + 1;
    }
    i = 0;
    while i < n {
        let p = tree + 8 * byte(lengths + i);
        set(p, get(p) + 1);
        i = i + 1;
    }
    let mut remain = 1u64;
    let mut offset = 0u64;
    i = 1;
    while i < 16 {
        let count = get(tree + i * 8);
        if count > remain * 2 {
            return false;
        }
        remain = remain * 2 - count;
        set(tree + 128 + i * 8, offset);
        offset = offset + count;
        i = i + 1;
    }
    if remain != 0 && !(data && (offset == 0 || (offset == 1 && get(tree + 8) == 1))) {
        return false;
    }
    i = 0;
    while i < n {
        let len = byte(lengths + i);
        if len != 0 {
            let p = tree + 128 + len * 8;
            let pos = get(p);
            set(tree + 256 + pos * 8, i);
            set(p, pos + 1);
        }
        i = i + 1;
    }
    true
}
fn fixed(lengths: u64, lit: u64, dist: u64) {
    let mut i = 0u64;
    while i < 320 {
        put(
            lengths + i,
            if i < 144 {
                8
            } else if i < 256 {
                9
            } else if i < 280 {
                7
            } else if i < 288 {
                8
            } else {
                5
            },
        );
        i = i + 1;
    }
    build(lit, lengths, 288, true);
    build(dist, lengths + 288, 32, true);
}

pub(super) fn unpack(src: u64, n: u64, dst: u64, size: u64, work: u64) -> bool {
    if n < 6 {
        return false;
    }
    let cmf = byte(src);
    let flag = byte(src + 1);
    let head = (cmf << 8) | flag;
    if cmf & 15 != 8 || cmf > 120 || flag & 32 != 0 || div(head, 31) * 31 != head {
        return false;
    }
    if !raw(src + 2, src + n - 4, dst, size, 256 << (cmf >> 4), work) {
        return false;
    }
    let mut a = 1u64;
    let mut b = 0u64;
    let mut p = dst;
    while p < dst + size {
        a = a + byte(p);
        if a >= 65521 {
            a = a - 65521;
        }
        b = b + a;
        if b >= 65521 {
            b = b - 65521;
        }
        p = p + 1;
    }
    ((b << 16) | a) == super::be32(src + n - 4)
}

pub(super) fn raw(start: u64, end: u64, dst: u64, size: u64, window: u64, work: u64) -> bool {
    let mut bits = Bits {
        p: start,
        end,
        bits: 0,
        available: 0,
        ok: true,
    };
    bits.inflate(dst, size, window, work)
}
