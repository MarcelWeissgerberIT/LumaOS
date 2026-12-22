//! Immutable JSON collection operations. Temporary entries use the same
//! bounded stack as literals. No references into the decoder survive a read.
use super::*;

// Only canonical index keys sort before ordinary strings.
const ORDINARY: u64 = 0xffff_ffff;
fn index(key: u64) -> u64 {
    let n = size(key);
    let p = key & MASK;
    if n == 0 || n > 10 || (n > 1 && byte(p) == 48) {
        return ORDINARY;
    }
    let mut i = 0u64;
    let mut v = 0u64;
    while i < n {
        let c = byte(p + i);
        if c < 48 || c > 57 {
            return ORDINARY;
        }
        v = v * 10 + c - 48;
        i = i + 1;
    }
    if v < ORDINARY {
        v
    } else {
        ORDINARY
    }
}

impl Engine {
    pub(in super::super) fn push_pair(&mut self, key: u64, value: u64) {
        if self.pairs >= 256 {
            self.fail(SPACE);
            return;
        }
        let slot = self.d + PACK + self.pairs * 16;
        set(slot, key);
        set(slot + 8, value);
        self.pairs = self.pairs + 1;
    }

    // Stable order, with the last value winning for a repeated key.
    // Charge comparisons to the execution budget even on collisions.
    pub(in super::super) fn order_keys(&mut self, first: u64) {
        let start = self.d + PACK + first * 16;
        let mut next = start;
        let mut src = start;
        let end = self.d + PACK + self.pairs * 16;
        while src < end {
            let key = get(src);
            let value = get(src + 8);
            src = src + 16;
            let number = index(key);
            let mut slot = start;
            while slot < next {
                let prior = get(slot);
                if !self.tick(
                    1 + if size(key) == size(prior) {
                        size(key)
                    } else {
                        0
                    },
                ) {
                    return;
                }
                if same(key & MASK, size(key), prior & MASK, size(prior)) {
                    break;
                }
                if number < ORDINARY && number < index(prior) {
                    break;
                }
                slot = slot + 16;
            }
            if slot == next || !same(key & MASK, size(key), get(slot) & MASK, size(get(slot))) {
                let mut move_to = next;
                while move_to > slot {
                    set(move_to, get(move_to - 16));
                    set(move_to + 8, get(move_to - 8));
                    move_to = move_to - 16;
                }
                next = next + 16;
            }
            set(slot, key);
            set(slot + 8, value);
        }
        self.pairs = first + ((next - start) >> 4);
    }

    pub(in super::super) fn spread(&mut self, v: u64, object: bool) {
        if object && (v == NULL || v == UNDEFINED) {
            return;
        }
        if !self.valid(v) {
            self.fail(ERROR);
            return;
        }
        let mut r = self.container(v);
        let source_object = r.take(123);
        if (source_object && !object) || (!source_object && !r.take(91)) {
            self.fail(ERROR);
            return;
        }
        r.skip();
        let mut i = ZERO;
        while r.p + 1 < r.end && self.err == 0 {
            let key = if source_object {
                let k = self.own(r.quoted());
                r.skip();
                if k < STR || !r.take(58) {
                    self.fail(ERROR);
                    return;
                }
                k
            } else if object {
                self.string(i)
            } else {
                UNDEFINED
            };
            let item = self.own(r.read(1));
            if item == REJECTED {
                self.fail(ERROR);
                return;
            }
            self.push_pair(key, item);
            i = i + 1;
            r.skip();
            if !r.take(44) {
                break;
            }
            r.skip();
        }
    }

    fn from_entries(&mut self, v: u64) {
        let mut r = self.container(v);
        if !r.take(91) {
            self.fail(ERROR);
            return;
        }
        r.skip();
        while r.p + 1 < r.end && self.err == 0 {
            if !r.take(91) {
                self.fail(ERROR);
                return;
            }
            let name = self.own(r.read(2));
            let key = self.string(name);
            r.skip();
            if key < STR || !r.take(44) {
                self.fail(ERROR);
                return;
            }
            let item = self.own(r.read(2));
            r.skip();
            if item == REJECTED || !r.take(93) {
                self.fail(ERROR);
                return;
            }
            self.push_pair(key, item);
            r.skip();
            if !r.take(44) {
                break;
            }
            r.skip();
        }
    }

    pub(in super::super) fn object_method(&mut self, v: u64, method: u64, key: u64) -> u64 {
        if !self.valid(v) {
            return self.fail(ERROR);
        }
        let array = self.container(v).peek() == 91;
        if method == HAS_OWN {
            let mut name = self.string(key);
            if name < STR {
                return self.fail(ERROR);
            }
            if array && index(name) < ORDINARY {
                name = ZERO + index(name);
            }
            return if self.field(v, name) == UNDEFINED {
                FALSE
            } else {
                TRUE
            };
        }
        let first = self.pairs;
        if method == FROM_ENTRIES {
            self.from_entries(v);
        } else {
            self.spread(v, true);
        }
        if self.err == 0 && (!array || method == FROM_ENTRIES) {
            self.order_keys(first);
        }
        let result = if self.err == 0 {
            self.project(first, method == FROM_ENTRIES, method)
        } else {
            ZERO
        };
        self.pairs = first;
        result
    }
}
