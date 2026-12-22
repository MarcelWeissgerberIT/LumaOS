//! Read-only JSON values. Generation zero points at immutable local values.
//! Other generations refer to the current validated Fetch response.
use super::*;
#[path = "collections.rs"]
mod collections;
#[path = "credentials.rs"]
mod credentials;
#[path = "serialize.rs"]
mod serialize;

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
    fn reader(&self, from: u64, to: u64, generation: u64) -> Reader {
        let base = if generation == 0 {
            self.values
        } else {
            self.fetch + fetch::BODY
        };
        Reader {
            base,
            p: base + from,
            end: base + to,
            scratch: self.fetch + fetch::SCRATCH,
            generation,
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
        let mut reader = self.reader(0, n, get(self.fetch + fetch::GENERATION));
        let value = reader.read(0);
        reader.skip();
        if value == REJECTED || reader.p != reader.end {
            return REJECTED;
        }
        self.own(value)
    }
    fn valid(&mut self, v: u64) -> bool {
        if v < JSON || v >= RESPONSE {
            return false;
        }
        let from = v & 65535;
        let to = (v >> 16) & 65535;
        let generation = (v - JSON) >> 32;
        let limit = if generation == 0 {
            if from < 8 {
                return false;
            }
            get(self.values)
        } else {
            if generation != get(self.fetch + fetch::GENERATION) {
                return false;
            }
            get(self.fetch + fetch::SIZE)
        };
        from < to && to <= limit && limit <= 4096 && self.tick(2 * (to - from))
    }
    fn container(&self, v: u64) -> Reader {
        self.reader(v & 65535, (v >> 16) & 65535, (v - JSON) >> 32)
    }
    pub(super) fn array_value(&mut self, v: u64) -> bool {
        self.valid(v) && self.container(v).peek() == 91
    }
    // for...of holds the original immutable sequence and one cursor across
    // iterations. Never retain UTF-8 bytes from the shared decoder scratch.
    pub(super) fn next_item(&mut self, v: u64, cursor: &mut u64) -> u64 {
        if !self.tick(2) {
            return UNSET;
        }
        if v >= STR {
            if *cursor >= size(v) {
                return UNSET;
            }
            let p = (v & MASK) + *cursor;
            let ch = utf8::decode(p, size(v) - *cursor);
            *cursor = *cursor + ch.len;
            return text(p, ch.len);
        }
        if node_list(v) {
            while *cursor < get(self.d + NODES) {
                let i = *cursor;
                *cursor = i + 1;
                if v & (1u64 << i) != 0 {
                    return NODE + i;
                }
            }
            return UNSET;
        }
        if *cursor == 0 && !self.array_value(v) {
            return self.fail(ERROR);
        }
        let mut r = self.container(v);
        let start = r.p;
        if *cursor == 0 {
            r.take(91);
        } else {
            r.p = start + *cursor;
        }
        r.skip();
        if r.p + 1 >= r.end {
            return UNSET;
        }
        let value = self.own(r.read(1));
        if value == REJECTED {
            return self.fail(ERROR);
        }
        r.skip();
        r.take(44);
        *cursor = r.p - start;
        value
    }
    // The parser validated the array span. Keep one cursor across calls,
    // copying strings before any nested expression reuses JSON scratch.
    // map/filter share the literal stack with enclosing and nested arrays.
    pub(super) fn array_apply(&mut self, v: u64, method: u64, f: u64, mut total: u64) -> u64 {
        let mut r = self.container(v);
        r.take(91);
        r.skip();
        let first = self.pairs;
        let mut index = ZERO;
        while r.p + 1 < r.end {
            let item = self.own(r.read(1));
            if item == REJECTED {
                return self.fail(ERROR);
            }
            let value = if method != REDUCE {
                self.invoke(f, item, index)
            } else if total == UNSET {
                item
            } else {
                self.invoke(f, total, item)
            };
            if self.err != 0 || (value >= PROMISED && value < EVENT) {
                return self.fail(ERROR);
            }
            let yes = values::truth(value);
            if method == REDUCE {
                total = value;
            } else if method == MAP || method == FLAT_MAP {
                if value == UNDEFINED {
                    return self.fail(ERROR);
                }
                if method == FLAT_MAP && self.array_value(value) {
                    self.spread(value, false);
                } else {
                    self.push_pair(UNDEFINED, value);
                }
            } else if method == FILTER && yes {
                self.push_pair(UNDEFINED, item);
            } else if method == FIND && yes {
                return item;
            } else if method == FIND_INDEX && yes {
                return index;
            } else if method == SOME && yes {
                return TRUE;
            } else if method == EVERY && !yes {
                return FALSE;
            }
            if self.err != 0 {
                return ZERO;
            }
            index = index + 1;
            r.skip();
            if !r.take(44) {
                break;
            }
            r.skip();
        }
        match method {
            MAP | FILTER | FLAT_MAP => self.aggregate(first, false),
            FOR_EACH => UNDEFINED,
            REDUCE if total == UNSET => self.fail(ERROR),
            REDUCE => total,
            FIND => UNDEFINED,
            FIND_INDEX => ZERO - 1,
            SOME => FALSE,
            _ => TRUE,
        }
    }

    // Primitive values only. Copy the decoded bytes immediately so even
    // long arrays need one bounded result buffer and one conversion slot.
    pub(super) fn array_join(&mut self, v: u64, sep: u64) -> u64 {
        let separator = if sep == UNDEFINED {
            text(ptr!(b","), 1)
        } else {
            self.string(sep)
        };
        let used = self.mem;
        let p = self.alloc(LIMIT);
        if p == 0 {
            return ZERO;
        }
        let mut r = self.container(v);
        r.take(91);
        r.skip();
        let mut n = 0u64;
        while r.p + 1 < r.end {
            let item = r.read(1);
            if item != NULL {
                let s = self.string(item);
                if self.err != 0 || n + size(s) > LIMIT {
                    return self.fail(SPACE);
                }
                copy(p + n, s & MASK, size(s));
                n = n + size(s);
                self.mem = used + LIMIT;
            }
            r.skip();
            if !r.take(44) {
                break;
            }
            if n + size(separator) > LIMIT {
                return self.fail(SPACE);
            }
            copy(p + n, separator & MASK, size(separator));
            n = n + size(separator);
            r.skip();
        }
        if !self.tick(n) {
            return ZERO;
        }
        self.mem = used + n;
        text(p, n)
    }
    // Scan once. A string element is compared before the next value
    // reuses the decoder scratch area, without retaining its bytes.
    pub(super) fn array_index(&mut self, v: u64, needle: u64) -> u64 {
        let mut r = self.container(v);
        if !r.take(91) {
            return self.fail(ERROR);
        }
        let mut index = ZERO;
        r.skip();
        while r.p + 1 < r.end {
            let item = r.read(1);
            if item == REJECTED {
                return self.fail(ERROR);
            }
            if self.calc(item, STRICT_EQ, needle) == TRUE {
                return index;
            }
            index = index + 1;
            r.skip();
            if !r.take(44) {
                break;
            }
            r.skip();
        }
        ZERO - 1
    }
    pub(super) fn finish_list(&mut self, first: u64) -> u64 {
        let value = if self.err == 0 {
            self.aggregate(first, false)
        } else {
            ZERO
        };
        self.pairs = first;
        value
    }
    // Decode only the requested entries into the bounded result stack.
    pub(super) fn array_slice(&mut self, v: u64, from: u64, to: u64) -> u64 {
        let mut r = self.container(v);
        r.take(91);
        r.skip();
        let first = self.pairs;
        let mut index = 0u64;
        while index < to && r.p + 1 < r.end && self.err == 0 {
            let item = r.read(1);
            if item == REJECTED {
                self.fail(ERROR);
                break;
            }
            if index >= from {
                let value = self.own(item);
                self.push_pair(UNDEFINED, value);
            }
            index = index + 1;
            r.skip();
            if !r.take(44) {
                break;
            }
            r.skip();
        }
        self.finish_list(first)
    }
    pub(super) fn field(&mut self, v: u64, key: u64) -> u64 {
        // Brackets accept canonical decimal index strings too. Unlike at(),
        // a negative property key never counts from the end of a sequence.
        let index = if key >= STR {
            ZERO + collections::index(key)
        } else {
            key
        };
        if node_list(v) {
            let length = key >= STR && same(key & MASK, size(key), ptr!(b"length"), 6);
            return self.list_entry(v, if length { UNSET } else { index }, UNDEFINED);
        }
        if v >= STR {
            if key >= STR && same(key & MASK, size(key), ptr!(b"length"), 6) {
                return self.units(v);
            }
            if index < ZERO || index >= ZERO + size(v) {
                return UNDEFINED;
            }
            return self.slice(v, index, UNDEFINED, true);
        }
        if !self.valid(v) {
            return self.fail(ERROR);
        }
        let mut reader = self.container(v);
        let key = if reader.peek() == 123 {
            self.string(key)
        } else if index <= 2 * ZERO {
            index
        } else {
            key
        };
        let value = reader.get(key);
        if value == REJECTED {
            return self.fail(ERROR);
        }
        self.own(value)
    }
    // A subsequent reply replaces the active response page. Persist only
    // JSON spans reachable through globals or the one suspended frame.
    pub(super) fn preserve_json(&mut self) {
        let first = self.d + VAR + 16;
        let last = first + get(self.d + VARS) * 32;
        let generation = get(self.fetch + fetch::GENERATION);
        let mut slot = first;
        while generation != 0 && slot < last {
            let v = get(slot);
            if v >= JSON && v < RESPONSE && (v - JSON) >> 32 == generation {
                if !self.valid(v) {
                    self.fail(ERROR);
                    return;
                }
                let from = v & 65535;
                let n = ((v >> 16) & 65535) - from;
                let write = get(self.values);
                if write < 8 || write + n > 4096 {
                    self.fail(SPACE);
                    return;
                }
                copy(self.values + write, self.fetch + fetch::BODY + from, n);
                set(self.values, write + n);
                let mut other = slot;
                while other < last {
                    if get(other) == v {
                        set(other, JSON | ((write + n) << 16) | write);
                    }
                    other = other + 32;
                }
            }
            slot = slot + 32;
        }
        wipe(self.fetch + fetch::BODY, self.fetch + fetch::BODY + 4096);
        set(self.fetch + fetch::SIZE, 0);
    }
    pub(super) fn parse_json(&mut self, v: u64) -> u64 {
        if v < STR || !self.tick(size(v)) {
            return self.fail(ERROR);
        }
        let start = get(self.values);
        let end = start + size(v);
        if start < 8 || end > 4096 {
            return self.fail(SPACE);
        }
        copy(self.values + start, v & MASK, size(v));
        self.save_value(start, end)
    }
    fn save_value(&mut self, start: u64, end: u64) -> u64 {
        let mut r = self.reader(start, end, 0);
        let value = r.read(0);
        r.skip();
        if value == REJECTED || r.p != r.end {
            return self.fail(ERROR);
        }
        if value >= JSON && value < RESPONSE {
            set(self.values, end);
        }
        self.own(value)
    }
    pub(super) fn options(&mut self, v: u64, dst: u64) -> u64 {
        if !self.valid(v) {
            return self.fail(ERROR);
        }
        let mut reader = self.container(v);
        let info = reader.options(dst);
        if info == REJECTED {
            return self.fail(ERROR);
        }
        info
    }
}

// Parse the complete options object, including duplicates. The broker gets
// a media-type code and a byte count. No script-supplied header is emitted.
impl Reader {
    fn header(&mut self) -> u64 {
        if !self.take(123) {
            return 0;
        }
        self.skip();
        let k = self.quoted();
        if k < STR || !eq(k & MASK, size(k), ptr!(b"content-type\0")) {
            return 0;
        }
        self.skip();
        if !self.take(58) {
            return 0;
        }
        self.skip();
        let value = self.quoted();
        self.skip();
        if value < STR || !self.take(125) {
            return 0;
        }
        let p = value & MASK;
        let n = size(value);
        if eq(p, n, ptr!(b"text/plain\0")) {
            1
        } else if eq(p, n, ptr!(b"application/json\0")) {
            2
        } else if eq(p, n, ptr!(b"application/x-www-form-urlencoded\0")) {
            3
        } else {
            0
        }
    }
    fn options(&mut self, dst: u64) -> u64 {
        if !self.take(123) {
            return REJECTED;
        }
        self.skip();
        if self.take(125) {
            return 0;
        }
        let mut seen = 0u64;
        let mut post = false;
        let mut kind = 1u64;
        let mut n = 0u64;
        loop {
            self.skip();
            let key = self.quoted();
            if key < STR {
                return REJECTED;
            }
            let p = key & MASK;
            let name = if same(p, size(key), ptr!(b"method"), 6) {
                1u64
            } else if same(p, size(key), ptr!(b"headers"), 7) {
                2
            } else if same(p, size(key), ptr!(b"body"), 4) {
                4
            } else {
                return REJECTED;
            };
            if seen & name != 0 {
                return REJECTED;
            }
            seen = seen | name;
            self.skip();
            if !self.take(58) {
                return REJECTED;
            }
            self.skip();
            if name == 2 {
                kind = self.header();
                if kind == 0 {
                    return REJECTED;
                }
            } else {
                let v = self.quoted();
                if v < STR {
                    return REJECTED;
                }
                if name == 1 {
                    post = eq(v & MASK, size(v), ptr!(b"post\0"));
                    if !post && !eq(v & MASK, size(v), ptr!(b"get\0")) {
                        return REJECTED;
                    }
                } else {
                    n = size(v);
                    if n > 1024 {
                        return REJECTED;
                    }
                    copy(dst, v & MASK, n);
                }
            }
            self.skip();
            if self.take(125) {
                break;
            }
            if !self.take(44) {
                return REJECTED;
            }
        }
        if post {
            (kind << 32) | n
        } else if seen & 6 == 0 {
            0
        } else {
            REJECTED
        }
    }
}
