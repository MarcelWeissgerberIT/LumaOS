//! Reader for JSON responses. Containers keep a generation and offsets
//! within this tab's validated body. Property names are always inert data.
use super::*;

fn whitespace(c: u64) -> bool {
    c == 32 || c == 9 || c == 10 || c == 13
}

struct Reader {
    base: u64,
    p: u64,
    end: u64,
    scratch: u64,
    generation: u64,
}

impl Reader {
    fn peek(&self) -> u64 {
        if self.p < self.end {
            byte(self.p)
        } else {
            0
        }
    }
    fn take(&mut self, c: u64) -> bool {
        if self.peek() != c {
            return false;
        }
        self.p = self.p + 1;
        true
    }
    fn skip(&mut self) {
        while self.p < self.end && whitespace(byte(self.p)) {
            self.p = self.p + 1;
        }
    }
    fn hex(&mut self) -> u64 {
        let mut v = 0u64;
        let mut n = 0u64;
        while n < 4 {
            let c = self.peek();
            if c >= 48 && c <= 57 {
                v = v * 16 + c - 48;
            } else if (c | 32) >= 97 && (c | 32) <= 102 {
                v = v * 16 + (c | 32) - 87;
            } else {
                return 65536;
            }
            n = n + 1;
            self.p = self.p + 1;
        }
        v
    }
    fn quoted(&mut self) -> u64 {
        if !self.take(34) {
            return REJECTED;
        }
        let mut n = 0u64;
        while self.p < self.end {
            let mut c = byte(self.p);
            self.p = self.p + 1;
            if c == 34 {
                return text(self.scratch, n);
            }
            if c < 32 {
                return REJECTED;
            }
            if c == 92 {
                c = self.peek();
                if c == 0 {
                    return REJECTED;
                }
                self.p = self.p + 1;
                c = match c {
                    34 | 47 | 92 => c,
                    110 => 10,
                    114 => 13,
                    116 => 9,
                    117 => {
                        let top = self.hex();
                        if top > 65535 || (top >= 0xdc00 && top <= 0xdfff) {
                            return REJECTED;
                        }
                        if top >= 0xd800 && top <= 0xdbff {
                            if !self.take(92) || !self.take(117) {
                                return REJECTED;
                            }
                            let bottom = self.hex();
                            if bottom < 0xdc00 || bottom > 0xdfff {
                                return REJECTED;
                            }
                            65536 + (top - 0xd800) * 1024 + (bottom - 0xdc00)
                        } else {
                            top
                        }
                    }
                    _ => return REJECTED,
                };
            } else if c >= 128 {
                let ch = utf8::decode(self.p - 1, self.end + 1 - self.p);
                if ch.len == 1 {
                    return REJECTED;
                }
                c = ch.code;
                self.p = self.p - 1 + ch.len;
            }
            let width = encoded_size(c);
            if n + width > LIMIT || c == 127 || (c < 32 && !whitespace(c)) {
                return REJECTED;
            }
            encode(self.scratch + n, c);
            n = n + width;
        }
        REJECTED
    }
    fn scalar(&mut self, name: u64, n: u64, v: u64) -> u64 {
        if self.p + n > self.end || !same(self.p, n, name, n) {
            return REJECTED;
        }
        self.p = self.p + n;
        v
    }
    fn read(&mut self, depth: u64) -> u64 {
        if depth > 12 {
            return REJECTED;
        }
        self.skip();
        let start = self.p;
        let c = self.peek();
        if c == 34 {
            return self.quoted();
        }
        if c == 123 || c == 91 {
            self.p = self.p + 1;
            self.skip();
            let close = if c == 123 { 125u64 } else { 93u64 };
            if !self.take(close) {
                loop {
                    if c == 123 {
                        if self.quoted() == REJECTED {
                            return REJECTED;
                        }
                        self.skip();
                        if !self.take(58) {
                            return REJECTED;
                        }
                    }
                    if self.read(depth + 1) == REJECTED {
                        return REJECTED;
                    }
                    self.skip();
                    if self.take(close) {
                        break;
                    }
                    if !self.take(44) {
                        return REJECTED;
                    }
                    self.skip();
                }
            }
            return JSON
                | (self.generation << 32)
                | ((self.p - self.base) << 16)
                | (start - self.base);
        }
        if c == 116 {
            return self.scalar(ptr!(b"true"), 4, TRUE);
        }
        if c == 102 {
            return self.scalar(ptr!(b"false"), 5, FALSE);
        }
        if c == 110 {
            return self.scalar(ptr!(b"null"), 4, NULL);
        }
        let negative = self.take(45);
        if self.take(48) {
            return ZERO;
        }
        let mut n = 0u64;
        while self.peek() >= 48 && self.peek() <= 57 {
            n = n * 10 + self.peek() - 48;
            if n > ZERO {
                return REJECTED;
            }
            self.p = self.p + 1;
        }
        if n == 0 {
            return REJECTED;
        }
        if negative {
            ZERO - n
        } else {
            ZERO + n
        }
    }

    // Only called on a container validated by read(). Still bound each scan
    // to the recorded end, including when a duplicate key wins.
    fn get(&mut self, key: u64) -> u64 {
        let object = self.take(123);
        if !object && !self.take(91) {
            return REJECTED;
        }
        self.skip();
        let mut pos = 0u64;
        let mut count = 0u64;
        while self.p + 1 < self.end {
            let matched = if object {
                let k = self.quoted();
                if k == REJECTED {
                    return REJECTED;
                }
                self.skip();
                if !self.take(58) {
                    return REJECTED;
                }
                key >= STR && same(k & MASK, size(k), key & MASK, size(key))
            } else {
                key == ZERO + count
            };
            if matched {
                pos = self.p;
            }
            if self.read(1) == REJECTED {
                return REJECTED;
            }
            count = count + 1;
            self.skip();
            if !self.take(44) {
                break;
            }
            self.skip();
        }
        if !object && key >= STR && same(key & MASK, size(key), ptr!(b"length"), 6) {
            return ZERO + count;
        }
        if pos == 0 {
            return UNDEFINED;
        }
        self.p = pos;
        self.read(1)
    }
}

impl Engine {
    fn reader(&self, from: u64, to: u64) -> Reader {
        let base = self.fetch + fetch::BODY;
        Reader {
            base,
            p: base + from,
            end: base + to,
            scratch: self.fetch + fetch::SCRATCH,
            generation: get(self.fetch + fetch::GENERATION),
        }
    }
    fn own(&mut self, value: u64) -> u64 {
        if value < STR {
            return value;
        }
        self.plain(value & MASK, size(value))
    }
    pub(super) fn json(&mut self) -> u64 {
        let n = get(self.fetch + fetch::SIZE);
        if !self.tick(n) {
            return REJECTED;
        }
        let mut reader = self.reader(0, n);
        let value = reader.read(0);
        reader.skip();
        if value == REJECTED || reader.p != reader.end {
            return REJECTED;
        }
        self.own(value)
    }
    pub(super) fn field(&mut self, v: u64, key: u64) -> u64 {
        let from = v & 65535;
        let to = (v >> 16) & 65535;
        if v < JSON
            || v >= RESPONSE
            || ((v - JSON) >> 32) != get(self.fetch + fetch::GENERATION)
            || from >= to
            || to > get(self.fetch + fetch::SIZE)
            || !self.tick(2 * (to - from))
        {
            return self.fail(ERROR);
        }
        let mut reader = self.reader(from, to);
        let value = reader.get(key);
        if value == REJECTED {
            return self.fail(ERROR);
        }
        self.own(value)
    }
}
