//! A static NodeList is a snapshot of at most 16 prevalidated text leaves.
//! Neither selectors nor callbacks can navigate beyond the current document.
use super::*;

// Before script execution, preserve the original ID interface on long pages.
// A broad query must fail rather than report a partial result as complete.
pub(super) fn retain_ids(d: u64) -> u64 {
    let mut read = 0u64;
    let mut count = 0u64;
    while read < 16 {
        let node = d + DOM + read * 64;
        if get(node) != 0 {
            if count != read {
                copy(d + DOM + count * 64, node, 64);
                copy(d + META + count * 16, d + META + read * 16, 16);
            }
            count = count + 1;
        }
        read = read + 1;
    }
    set(d + NODES, count);
    set(d + ID_ONLY, 1);
    count
}

fn name(p: u64, n: u64) -> bool {
    if n == 0 || n > 64 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        if !(c == 95
            || c == 45
            || (c >= 65 && c <= 90)
            || (c >= 97 && c <= 122)
            || (i != 0 && c >= 48 && c <= 57))
        {
            return false;
        }
        i = i + 1;
    }
    true
}

fn tag_matches(tag: u64, p: u64, n: u64) -> bool {
    if n == 0 {
        return true;
    }
    if n != size(tag) {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if byte((tag & MASK) + i) | 32 != byte(p + i) | 32 {
            return false;
        }
        i = i + 1;
    }
    true
}

fn has_class(mut start: u64, end: u64, p: u64, n: u64) -> bool {
    while start < end {
        let mut stop = start;
        while stop < end && !space(byte(stop)) {
            stop = stop + 1;
        }
        if same(start, stop - start, p, n) {
            return true;
        }
        start = stop + 1;
    }
    false
}

impl Engine {
    pub(super) fn tag_name(&mut self, v: u64) -> u64 {
        if self.node(v) == 0 {
            return ZERO;
        }
        self.change_case(get(self.d + META + (v - NODE) * 16), true)
    }

    // Support a tag and/or one class or ID. Reject a more complex selector
    // as a whole instead of matching a more permissive prefix.
    fn selection(&mut self, selector: u64, single: bool) -> u64 {
        if selector < STR || size(selector) == 0 || !self.tick(size(selector)) {
            return self.fail(ERROR);
        }
        let p = selector & MASK;
        let n = size(selector);
        let mut tag = 0u64;
        while tag < n && byte(p + tag) != 35 && byte(p + tag) != 46 {
            tag = tag + 1;
        }
        let id = tag < n && byte(p + tag) == 35;
        let key = p + tag + 1;
        if (tag != 0 && !name(p, tag)) || (tag < n && !name(key, n - tag - 1)) {
            return self.fail(ERROR);
        }
        if !single && !id && get(self.d + ID_ONLY) != 0 {
            return self.fail(SPACE);
        }
        let mut mask = 0u64;
        let mut i = 0u64;
        while i < get(self.d + NODES) {
            let meta = self.d + META + i * 16;
            if !self.tick(8) {
                return 0;
            }
            if tag_matches(get(meta), p, tag) {
                let matched = if tag == n {
                    true
                } else if id {
                    let value = get(self.d + DOM + i * 64);
                    same(
                        self.d + BODY + (value & 0xfffff),
                        value >> 20,
                        key,
                        n - tag - 1,
                    )
                } else {
                    let value = get(meta + 8);
                    let start = self.d + BODY + (value & 0xfffff);
                    self.tick(value >> 20)
                        && has_class(start, start + (value >> 20), key, n - tag - 1)
                };
                if matched {
                    mask = mask | (1u64 << i);
                }
            }
            i = i + 1;
        }
        mask
    }

    pub(super) fn element_matches(&mut self, node: u64, selector: u64) -> u64 {
        if self.node(node) == 0 {
            return ZERO;
        }
        if self.selection(selector, true) & (1u64 << (node - NODE)) != 0 {
            TRUE
        } else {
            FALSE
        }
    }

    pub(super) fn query(&mut self, selector: u64, all: bool) -> u64 {
        let mask = self.selection(selector, false);
        if self.err != 0 {
            return ZERO;
        }
        if !all {
            return self.list_entry(NODE_LIST + mask, ZERO, NULL);
        }
        // Keep separate querySelectorAll results distinct under ===.
        let serial = get(self.d + LIST_SERIAL) + 1;
        if serial > 0xffffffff {
            return self.fail(SPACE);
        }
        set(self.d + LIST_SERIAL, serial);
        NODE_LIST + (serial << 16) + mask
    }

    pub(super) fn list_entry(&mut self, v: u64, key: u64, missing: u64) -> u64 {
        if !node_list(v) || !self.tick(16) {
            return self.fail(ERROR);
        }
        let mut i = 0u64;
        let mut index = ZERO;
        while i < get(self.d + NODES) {
            if v & (1u64 << i) != 0 {
                if index == key {
                    return NODE + i;
                }
                index = index + 1;
            }
            i = i + 1;
        }
        if key == UNSET {
            index
        } else {
            missing
        }
    }

    pub(super) fn visit_nodes(&mut self, v: u64, f: u64) -> u64 {
        let mut i = 0u64;
        let mut index = ZERO;
        while i < get(self.d + NODES) && self.err == 0 {
            if v & (1u64 << i) != 0 {
                self.invoke(f, NODE + i, index);
                index = index + 1;
            }
            i = i + 1;
        }
        UNDEFINED
    }
}
