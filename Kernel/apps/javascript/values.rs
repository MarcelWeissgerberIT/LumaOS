//! Bounded value store. Strings refer only to immutable copies
//! owned by the interpreter.
use super::*;

pub(super) fn truth(v: u64) -> bool {
    if v >= STR {
        size(v) > 0
    } else {
        v != FALSE && v != ZERO && v != NULL && v != UNDEFINED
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
fn bound(index: u64, length: u64) -> u64 {
    if index < ZERO {
        if ZERO - index > length {
            0
        } else {
            length - (ZERO - index)
        }
    } else if index > ZERO + length {
        length
    } else {
        index - ZERO
    }
}
impl Engine {
    pub(super) fn alloc(&mut self, n: u64) -> u64 {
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
    // Transport text is neither HTML nor a JS source literal. Preserve bytes
    // such as ampersands and backslashes exactly after UTF-8 validation.
    pub(super) fn plain(&mut self, p: u64, n: u64) -> u64 {
        if n > LIMIT || !self.tick(n) {
            return REJECTED;
        }
        let mut i = 0u64;
        while i < n {
            let c = byte(p + i);
            if c == 127 || (c < 32 && c != 9 && c != 10 && c != 13) {
                return REJECTED;
            }
            let ch = utf8::decode(p + i, n - i);
            if ch.len == 1 && c >= 128 {
                return REJECTED;
            }
            i = i + ch.len;
        }
        let out = self.alloc(n);
        if out == 0 {
            return REJECTED;
        }
        copy(out, p, n);
        text(out, n)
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
                    34 | 36 | 39 | 47 | 92 | 96 => byte(p),
                    _ => return self.fail(ERROR),
                };
            }
            if c >= 128 {
                let scalar = utf8::decode(p, end - p);
                if scalar.len == 1 {
                    return self.fail(ERROR);
                }
                copy(buf + n, p, scalar.len);
                n = n + scalar.len;
                p = p + scalar.len;
                continue;
            }
            if c == 127 || (c < 32 && c != 9 && c != 10 && c != 13) {
                return self.fail(ERROR);
            }
            put(buf + n, c);
            p = p + 1;
            n = n + 1;
        }
        self.mem = self.mem - (end - start - n);
        text(buf, n)
    }
    // JavaScript measures string length in UTF-16 code units even though
    // both the source and our string storage are UTF-8.
    pub(super) fn units(&mut self, v: u64) -> u64 {
        if v < STR {
            return self.fail(ERROR);
        }
        if !self.tick(size(v)) {
            return ZERO;
        }
        let mut i = 0u64;
        let mut n = 0u64;
        while i < size(v) {
            let ch = utf8::decode((v & MASK) + i, size(v) - i);
            n = n + if ch.code > 65535 { 2 } else { 1 };
            i = i + ch.len;
        }
        ZERO + n
    }
    // The guest has no Unicode case tables. Reject unsupported conversions
    // instead of producing partially converted strings.
    pub(super) fn change_case(&mut self, v: u64, upper: bool) -> u64 {
        if v < STR || !self.tick(size(v)) {
            return self.fail(ERROR);
        }
        let out = self.alloc(size(v));
        if out == 0 {
            return ZERO;
        }
        let mut i = 0u64;
        while i < size(v) {
            let c = byte((v & MASK) + i);
            if c > 127 {
                return self.fail(ERROR);
            }
            let mapped = if upper && c >= 97 && c <= 122 {
                c - 32
            } else if !upper && c >= 65 && c <= 90 {
                c + 32
            } else {
                c
            };
            put(out + i, mapped);
            i = i + 1;
        }
        text(out, size(v))
    }
    pub(super) fn trim(&mut self, v: u64) -> u64 {
        if v < STR || !self.tick(size(v)) {
            return self.fail(ERROR);
        }
        let mut first = v & MASK;
        let mut last = first + size(v);
        while first < last && space(byte(first)) {
            first = first + 1;
        }
        while last > first && space(byte(last - 1)) {
            last = last - 1;
        }
        text(first, last - first)
    }
    // Locate complete UTF-8 strings. Callers convert to UTF-16 indices only
    // when an offset becomes visible to a script.
    fn locate(&mut self, v: u64, needle: u64, mut i: u64, prefix: bool) -> u64 {
        while i + size(needle) <= size(v) {
            if !self.tick(1 + size(needle)) {
                break;
            }
            if same((v & MASK) + i, size(needle), needle & MASK, size(needle)) {
                return i;
            }
            if prefix {
                break;
            }
            i = i + 1;
        }
        UNSET
    }
    pub(super) fn matches(&mut self, v: u64, needle: u64, prefix: bool, suffix: bool) -> u64 {
        if v < STR || needle < STR {
            return self.fail(ERROR);
        }
        if size(needle) > size(v) {
            return FALSE;
        }
        let start = if suffix { size(v) - size(needle) } else { 0 };
        boolean(self.locate(v, needle, start, prefix) != UNSET)
    }
    pub(super) fn index_of(&mut self, v: u64, needle: u64) -> u64 {
        if needle < STR {
            return self.fail(ERROR);
        }
        let pos = self.locate(v, needle, 0, false);
        if pos == UNSET {
            ZERO - 1
        } else {
            self.units(text(v & MASK, pos))
        }
    }
    pub(super) fn slice(&mut self, v: u64, start: u64, end: u64, at: bool) -> u64 {
        let start = if start == UNDEFINED && !at {
            ZERO
        } else {
            start
        };
        if start > 2 * ZERO || (end != UNDEFINED && end > 2 * ZERO) {
            return self.fail(ERROR);
        }
        let len = if v >= STR {
            self.units(v) - ZERO
        } else if self.array_value(v) {
            self.field(v, text(ptr!(b"length"), 6)) - ZERO
        } else {
            return self.fail(ERROR);
        };
        if self.err != 0 {
            return ZERO;
        }
        let from = bound(start, len);
        let to = if at {
            if from == len || start + len < ZERO {
                return UNDEFINED;
            }
            from + 1
        } else if end == UNDEFINED {
            len
        } else {
            bound(end, len)
        };
        if v < STR {
            return self.array_slice(v, from, to);
        }
        let p = v & MASK;
        if from >= to {
            return text(p, 0);
        }
        // A lone surrogate cannot be represented in the UTF-8 value store.
        let mut i = 0u64;
        let mut units = 0u64;
        let mut first = 0u64;
        while units < to && i < size(v) {
            if units == from {
                first = i;
            }
            let ch = utf8::decode(p + i, size(v) - i);
            if ch.code > 65535 {
                if units + 1 == from || units + 1 == to {
                    return self.fail(ERROR);
                }
                units = units + 1;
            }
            units = units + 1;
            i = i + ch.len;
        }
        text(p + first, i - first)
    }
    pub(super) fn split(&mut self, v: u64, sep: u64, limit: u64) -> u64 {
        if v < STR
            || (sep != UNDEFINED && sep < STR)
            || (limit != UNDEFINED && (limit < ZERO || limit > 2 * ZERO))
        {
            return self.fail(ERROR);
        }
        let first = self.pairs;
        let mut start = 0u64;
        while self.err == 0 && (limit == UNDEFINED || ZERO + self.pairs - first < limit) {
            if sep == UNDEFINED {
                self.push_pair(UNDEFINED, v);
                break;
            }
            let p = (v & MASK) + start;
            if size(sep) == 0 {
                if start == size(v) || !self.tick(1) {
                    break;
                }
                let ch = utf8::decode(p, size(v) - start);
                if ch.code > 65535 {
                    self.fail(ERROR);
                    break;
                }
                self.push_pair(UNDEFINED, text(p, ch.len));
                start = start + ch.len;
            } else {
                let pos = self.locate(v, sep, start, false);
                if pos == UNSET {
                    self.push_pair(UNDEFINED, text(p, size(v) - start));
                    break;
                }
                self.push_pair(UNDEFINED, text(p, pos - start));
                start = pos + size(sep);
            }
        }
        self.finish_list(first)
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
        if v == NULL {
            return text(ptr!(b"null"), 4);
        }
        if v == UNDEFINED {
            return text(ptr!(b"undefined"), 9);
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
            // Only a synchronous inline array callback inherits the lexical
            // scope of its enclosing frame. Named calls start a fresh scope.
            if self.level != 0 && i == self.scope {
                i = self.globals;
                if i == 0 {
                    break;
                }
            }
            i = i - 1;
            let at = self.d + VAR + i * 32;
            let name = self.restore(get(at));
            let bytes = get(at + 8);
            if bytes > 64 || !self.valid_span(name, name + bytes) {
                self.fail(ERROR);
                return 0;
            }
            if same(p, n, name, bytes) {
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
        let previous = self.find(p, n);
        if previous != 0 && previous >= self.d + VAR + self.floor * 32 {
            self.fail(ERROR);
            return;
        }
        let at = self.d + VAR + i * 32;
        set(at, self.keep(p));
        set(at + 8, n);
        set(at + 16, v);
        set(at + 24, if constant { 1 } else { 0 });
        set(self.d + VARS, i + 1);
    }
    // Deliberately support only a simple #identifier. Complex selectors
    // cannot select controls, the address field or browser chrome.
    pub(super) fn select_id(&mut self, v: u64) -> u64 {
        let p = v & MASK;
        if v < STR || size(v) < 2 || byte(p) != 35 {
            return self.fail(ERROR);
        }
        let mut i = 1u64;
        while i < size(v) {
            let c = byte(p + i);
            if !(c == 95
                || c == 45
                || (c >= 65 && c <= 90)
                || (c >= 97 && c <= 122)
                || (i > 1 && c >= 48 && c <= 57))
            {
                return self.fail(ERROR);
            }
            i = i + 1;
        }
        self.lookup(text(p + 1, size(v) - 1))
    }
    pub(super) fn lookup(&mut self, v: u64) -> u64 {
        if v < STR {
            return self.fail(ERROR);
        }
        let mut i = 0u64;
        while i < get(self.d + NODES) {
            let id = get(self.d + DOM + i * 64);
            if same(v & MASK, size(v), self.d + BODY + (id & 0xfffff), id >> 20) {
                return NODE + i;
            }
            i = i + 1;
        }
        NULL
    }
    pub(super) fn property_id(&mut self, v: u64) -> u64 {
        let node = self.node(v);
        if node == 0 {
            return ZERO;
        }
        let id = get(node);
        let start = self.d + BODY + (id & 0xfffff);
        self.literal(start, start + (id >> 20), true)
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
    } else if v >= FUNC {
        5
    } else if v >= EVENT {
        6
    } else if v >= JSON {
        7
    } else if v >= NULL {
        v
    } else if v >= FALSE {
        2
    } else {
        1
    }
}
