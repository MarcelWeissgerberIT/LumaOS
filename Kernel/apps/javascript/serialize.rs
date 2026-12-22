//! Encode literals and JSON.stringify into bounded data buffers. A string is
//! always escaped as data, never concatenated as an untrusted JSON fragment.
use super::*;

struct Writer {
    p: u64,
    end: u64,
}

impl Writer {
    fn byte(&mut self, c: u64) -> bool {
        if self.p == self.end {
            return false;
        }
        put(self.p, c);
        self.p = self.p + 1;
        true
    }
    fn quoted(&mut self, v: u64) -> bool {
        if v < STR || !self.byte(34) {
            return false;
        }
        let mut i = 0u64;
        while i < size(v) {
            let c = byte((v & MASK) + i);
            let escape = match c {
                34 | 92 => c,
                10 => 110u64,
                13 => 114,
                9 => 116,
                _ => 0,
            };
            if escape != 0 {
                if !self.byte(92) || !self.byte(escape) {
                    return false;
                }
            } else if c < 32 || !self.byte(c) {
                return false;
            }
            i = i + 1;
        }
        self.byte(34)
    }
    fn value(&mut self, engine: &mut Engine, v: u64) -> bool {
        if v >= STR {
            return self.quoted(v);
        }
        if v >= JSON && v < RESPONSE {
            if !engine.valid(v) {
                return false;
            }
            // Normalize strings and whitespace from JSON.parse / response.json.
            // Source spans are checked on each access, including tab moves.
            let mut reader = engine.container(v);
            while reader.p < reader.end {
                if reader.peek() == 34 {
                    if !self.quoted(reader.quoted()) {
                        return false;
                    }
                } else if whitespace(reader.peek()) {
                    reader.skip();
                } else if reader.peek() == 45
                    && reader.p + 1 < reader.end
                    && byte(reader.p + 1) == 48
                {
                    reader.p = reader.p + 1;
                } else {
                    if !self.byte(reader.peek()) {
                        return false;
                    }
                    reader.p = reader.p + 1;
                }
            }
            return true;
        }
        let s = engine.string(if v == UNDEFINED { NULL } else { v });
        if s < STR || self.p + size(s) > self.end {
            return false;
        }
        copy(self.p, s & MASK, size(s));
        self.p = self.p + size(s);
        true
    }
}

impl Engine {
    pub(in super::super) fn stringify(&mut self, value: u64) -> u64 {
        if value == UNDEFINED {
            return UNDEFINED;
        }
        let used = self.mem;
        let p = self.alloc(LIMIT);
        if p == 0 {
            return ZERO;
        }
        let mut writer = Writer { p, end: p + LIMIT };
        if !writer.value(self, value) {
            return self.fail(SPACE);
        }
        let n = writer.p - p;
        if !self.tick(n) {
            return ZERO;
        }
        self.mem = used + n;
        text(p, n)
    }

    // Pending member pairs use the otherwise idle commit buffer. Nested
    // literals share it and pop their entries before returning to the parent.
    pub(in super::super) fn aggregate(&mut self, first: u64, object: bool) -> u64 {
        self.project(first, object, 0)
    }

    // Write Object.entries directly into a single array. Building one
    // persistent intermediate array per key would use the value page twice.
    pub(super) fn project(&mut self, first: u64, object: bool, mode: u64) -> u64 {
        let start = get(self.values);
        if start < 8 || start >= 4096 {
            return self.fail(SPACE);
        }
        let mut writer = Writer {
            p: self.values + start,
            end: self.values + 4096,
        };
        writer.byte(if object { 123 } else { 91 });
        let mut i = first;
        let mut comma = false;
        while i < self.pairs {
            let slot = self.d + PACK + i * 16;
            let key = get(slot);
            let v = get(slot + 8);
            i = i + 1;
            if object && v == UNDEFINED {
                continue;
            }
            if comma && !writer.byte(44) {
                return self.fail(SPACE);
            }
            comma = true;
            if object && (!writer.quoted(key) || !writer.byte(58)) {
                return self.fail(SPACE);
            }
            if mode == ENTRIES && (!writer.byte(91) || !writer.quoted(key) || !writer.byte(44)) {
                return self.fail(SPACE);
            }
            if !writer.value(self, if mode == KEYS { key } else { v })
                || (mode == ENTRIES && !writer.byte(93))
            {
                return self.fail(SPACE);
            }
        }
        if !writer.byte(if object { 125 } else { 93 }) {
            return self.fail(SPACE);
        }
        let end = writer.p - self.values;
        if !self.tick(end - start) {
            return ZERO;
        }
        self.save_value(start, end)
    }

    // Between events only globals can retain local objects. Relocate them
    // in source order. A retained child span stays inside its retained parent.
    pub(in super::super) fn compact_values(&mut self) {
        let first = self.d + VAR + 16;
        let last = first + get(self.d + VARS) * 32;
        let limit = get(self.values);
        let mut next = 8u64;
        let mut written = 8u64;
        while next < limit {
            let mut start = limit;
            let mut end = limit;
            let mut slot = first;
            while slot < last {
                let v = get(slot);
                let from = v & 65535;
                if v >= JSON && v < JSON + (1u64 << 32) && from >= next && from < start {
                    start = from;
                    end = (v >> 16) & 65535;
                }
                slot = slot + 32;
            }
            if start == limit {
                break;
            }
            if end <= start || end > limit || start < written || limit > 4096 {
                self.fail(ERROR);
                return;
            }
            if written != start {
                copy(self.values + written, self.values + start, end - start);
                let delta = start - written;
                slot = first;
                while slot < last {
                    let v = get(slot);
                    if v >= JSON
                        && v < JSON + (1u64 << 32)
                        && (v & 65535) >= start
                        && ((v >> 16) & 65535) <= end
                    {
                        set(slot, v - (delta << 16) - delta);
                    }
                    slot = slot + 32;
                }
            }
            next = end;
            written = written + end - start;
        }
        set(self.values, written);
        let mut i = written;
        while i < limit {
            put(self.values + i, 0);
            i = i + 1;
        }
    }
}
