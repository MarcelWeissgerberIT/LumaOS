//! Begrenzter Wertespeicher. Zeichenketten zeigen ausschließlich auf
//! interpretereigene, unveränderliche Kopien.
use super::*;

pub(super) fn truth(v: u64) -> bool {
    if v >= STR {
        size(v) > 0
    } else {
        v != FALSE && v != ZERO
    }
}
fn boolean(b: bool) -> u64 {
    if b {
        TRUE
    } else {
        FALSE
    }
}
fn abs(n: u64) -> u64 {
    if n >= ZERO {
        n - ZERO
    } else {
        ZERO - n
    }
}
fn signed(v: u64, negative: bool) -> u64 {
    if negative {
        ZERO - v
    } else {
        ZERO + v
    }
}
impl Engine {
    fn alloc(&mut self, n: u64) -> u64 {
        if self.err != 0 {
            return 0;
        }
        if n > LIMIT || self.mem + n > PACK - TMP {
            self.fail(SPACE);
            return 0;
        }
        let at = self.d + TMP + self.mem;
        self.mem = self.mem + n;
        at
    }
    pub(super) fn literal(&mut self, mut p: u64, end: u64, dom: bool) -> u64 {
        let start = p;
        if !self.tick(end - p) {
            return ZERO;
        }
        let buf = self.alloc(end - p);
        if buf == 0 {
            return ZERO;
        }
        let mut n = 0u64;
        while p < end {
            let mut c = byte(p);
            if dom && c == 38 {
                let entity = entity(p, end);
                if entity != 0 {
                    c = entity & 255;
                    p = p + (entity >> 8);
                }
            } else if !dom && c == 92 {
                p = p + 1;
                if p >= end {
                    return self.fail(ERROR);
                }
                c = match byte(p) {
                    110 => 10u64,
                    114 => 13,
                    116 => 9,
                    34 | 39 | 47 | 92 => byte(p),
                    _ => return self.fail(ERROR),
                };
            }
            if c >= 127 || (c < 32 && c != 9 && c != 10 && c != 13) {
                return self.fail(ERROR);
            }
            put(buf + n, c);
            p = p + 1;
            n = n + 1;
        }
        self.mem = self.mem - (end - start - n);
        text(buf, n)
    }
    pub(super) fn string(&mut self, v: u64) -> u64 {
        if v >= STR {
            return v;
        }
        if v == TRUE {
            return text(ptr!(b"true"), 4);
        }
        if v == FALSE {
            return text(ptr!(b"false"), 5);
        }
        if v > 2 * ZERO {
            return self.fail(ERROR);
        }
        let buf = self.alloc(12);
        if buf == 0 {
            return ZERO;
        }
        let mut i = 12u64;
        let mut n = abs(v);
        loop {
            let q = div(n, 10);
            i = i - 1;
            put(buf + i, 48 + n - 10 * q);
            n = q;
            if n == 0 {
                break;
            }
        }
        if v < ZERO {
            i = i - 1;
            put(buf + i, 45);
        }
        text(buf + i, 12 - i)
    }
    pub(super) fn calc(&mut self, a: u64, op: u64, b: u64) -> u64 {
        if self.err != 0 {
            return ZERO;
        }
        if op == 43 && (a >= STR || b >= STR) {
            let left = self.string(a);
            let right = self.string(b);
            let n = size(left) + size(right);
            let buf = self.alloc(n);
            if buf == 0 {
                return ZERO;
            }
            copy(buf, left & MASK, size(left));
            copy(buf + size(left), right & MASK, size(right));
            return text(buf, n);
        }
        if op == EQ || op == NE || op == STRICT_EQ || op == STRICT_NE {
            if (op == EQ || op == NE) && kind(a) != kind(b) {
                return self.fail(ERROR);
            }
            let equal = if a >= STR && b >= STR {
                same(a & MASK, size(a), b & MASK, size(b))
            } else {
                a == b
            };
            return boolean(if op == EQ || op == STRICT_EQ {
                equal
            } else {
                !equal
            });
        }
        if op == AND {
            return if truth(a) { b } else { a };
        }
        if op == OR {
            return if truth(a) { a } else { b };
        }
        if a > 2 * ZERO || b > 2 * ZERO {
            return self.fail(ERROR);
        }
        let v = match op {
            43 => a + b - ZERO,
            45 => a + ZERO - b,
            42 => signed(
                abs(a) * abs(b),
                (a < ZERO && b >= ZERO) || (a >= ZERO && b < ZERO),
            ),
            47 | 37 => {
                if b == ZERO {
                    return self.fail(ERROR);
                }
                let q = div(abs(a), abs(b));
                let r = abs(a) - q * abs(b);
                if op == 37 {
                    signed(r, a < ZERO)
                } else if r != 0 {
                    return self.fail(ERROR);
                } else {
                    signed(q, (a < ZERO && b >= ZERO) || (a >= ZERO && b < ZERO))
                }
            }
            60 => return boolean(a < b),
            62 => return boolean(a > b),
            LE => return boolean(a <= b),
            GE => return boolean(a >= b),
            _ => return self.fail(ERROR),
        };
        if v > 2 * ZERO {
            return self.fail(SPACE);
        }
        v
    }
    pub(super) fn find(&mut self, p: u64, n: u64) -> u64 {
        let mut i = get(self.d + VARS);
        while i > 0 {
            i = i - 1;
            let at = self.d + VAR + i * 32;
            if same(p, n, get(at), get(at + 8)) {
                return at;
            }
        }
        0
    }
    pub(super) fn declare(&mut self, p: u64, n: u64, v: u64, constant: bool) {
        let i = get(self.d + VARS);
        if i >= 24 {
            self.fail(SPACE);
            return;
        }
        if self.find(p, n) != 0 {
            self.fail(ERROR);
            return;
        }
        let at = self.d + VAR + i * 32;
        set(at, p);
        set(at + 8, n);
        set(at + 16, v);
        set(at + 24, if constant { 1 } else { 0 });
        set(self.d + VARS, i + 1);
    }
    pub(super) fn lookup(&mut self, v: u64) -> u64 {
        if v < STR {
            return self.fail(ERROR);
        }
        let mut i = 0u64;
        while i < get(self.d + NODES) {
            let id = get(self.d + DOM + i * 64);
            if same(v & MASK, size(v), self.d + BODY + (id & 65535), id >> 16) {
                return NODE + i;
            }
            i = i + 1;
        }
        self.fail(ERROR)
    }
    pub(super) fn node(&mut self, v: u64) -> u64 {
        if v < NODE || v - NODE >= get(self.d + NODES) {
            self.fail(ERROR);
            return 0;
        }
        self.d + DOM + (v - NODE) * 64
    }
    pub(super) fn content(&mut self, node: u64) -> u64 {
        if node == 0 {
            return self.fail(ERROR);
        }
        if get(node + 24) == UNSET {
            return self.literal(get(node + 8), get(node + 16), true);
        }
        get(node + 24)
    }
}
fn kind(v: u64) -> u64 {
    if v >= STR {
        4
    } else if v >= NODE {
        3
    } else if v >= FALSE {
        2
    } else {
        1
    }
}
