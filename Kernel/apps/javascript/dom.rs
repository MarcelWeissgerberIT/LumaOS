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

fn skip_space(mut p: u64, end: u64) -> u64 {
    while p < end && space(byte(p)) {
        p = p + 1;
    }
    p
}

fn word_end(mut p: u64, end: u64) -> u64 {
    while p < end {
        let c = byte(p);
        if !(c == 95
            || c == 45
            || (c >= 48 && c <= 57)
            || (c >= 65 && c <= 90)
            || (c >= 97 && c <= 122))
        {
            break;
        }
        p = p + 1;
    }
    p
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

// Until the first write, the metadata still contains an HTML-relative
// attribute. Thereafter it holds the same immutable string as className.
fn classes(d: u64, slot: u64) -> u64 {
    let value = get(slot);
    if value >= STR {
        value
    } else {
        text(d + BODY + (value & 0xfffff), value >> 20)
    }
}

impl Engine {
    pub(super) fn tokens(&mut self, node: u64) -> u64 {
        if self.node(node) == 0 {
            ZERO
        } else {
            CLASS_LIST + (node - NODE)
        }
    }

    pub(super) fn set_classes(&mut self, slot: u64, value: u64) {
        if value < STR {
            self.fail(ERROR);
            return;
        }
        if size(value) > URL_LIMIT || !self.tick(size(value)) {
            self.fail(SPACE);
            return;
        }
        let mut p = value & MASK;
        let end = p + size(value);
        while p < end {
            let start = p;
            while p < end && !space(byte(p)) {
                p = p + 1;
            }
            if p != start && !name(start, p - start) {
                self.fail(ERROR);
                return;
            }
            p = p + 1;
        }
        set(slot, value);
        set(self.d + CLASS_STATE, 3);
    }

    pub(super) fn update_token(&mut self, list: u64, op: u64, token: u64, force: u64) -> u64 {
        if !class_list(list)
            || list - CLASS_LIST >= get(self.d + NODES)
            || token < STR
            || !name(token & MASK, size(token))
        {
            return self.fail(ERROR);
        }
        let slot = self.d + META + (list - CLASS_LIST) * 16 + 8;
        let class = classes(self.d, slot);
        if !self.tick(size(class) + size(token)) {
            return ZERO;
        }
        let mut p = class & MASK;
        let end = p + size(class);
        let present = has_class(p, end, token & MASK, size(token));
        if op == CLASS_CONTAINS {
            return if present { TRUE } else { FALSE };
        }
        let add = if op == CLASS_TOGGLE {
            if force == UNSET {
                !present
            } else {
                values::truth(force)
            }
        } else {
            op == CLASS_ADD
        };
        if op == CLASS_TOGGLE && ((add && present) || (!add && !present)) {
            return if present { TRUE } else { FALSE };
        }
        if op == CLASS_REMOVE && get(slot) == 0 {
            return UNDEFINED;
        }
        // Rebuild an ordered set without mutating earlier snapshots of
        // className. Even duplicate detection consumes the script budget.
        let used = self.mem;
        let buf = self.alloc(size(class) + size(token) + 1);
        if buf == 0 {
            return ZERO;
        }
        let mut n = 0u64;
        while p < end {
            let start = p;
            while p < end && !space(byte(p)) {
                p = p + 1;
            }
            let len = p - start;
            p = p + 1;
            if len == 0 || (!add && same(start, len, token & MASK, size(token))) {
                continue;
            }
            if !self.tick(n) {
                return ZERO;
            }
            if !has_class(buf, buf + n, start, len) {
                if n != 0 {
                    put(buf + n, 32);
                    n = n + 1;
                }
                copy(buf + n, start, len);
                n = n + len;
            }
        }
        if add && !present {
            if n != 0 {
                put(buf + n, 32);
                n = n + 1;
            }
            copy(buf + n, token & MASK, size(token));
            n = n + size(token);
        }
        self.mem = used + n;
        self.set_classes(slot, text(buf, n));
        if op != CLASS_TOGGLE {
            UNDEFINED
        } else if add {
            TRUE
        } else {
            FALSE
        }
    }

    pub(super) fn tag_name(&mut self, v: u64) -> u64 {
        if self.node(v) == 0 {
            return ZERO;
        }
        self.change_case(get(self.d + META + (v - NODE) * 16), true)
    }

    // Normalize only data-* names. There is deliberately no general
    // attribute accessor or fallback to form state or event properties.
    fn data_key(&mut self, key: u64, camel: bool) -> bool {
        if key < STR || size(key) > 64 || !self.tick(size(key)) {
            return false;
        }
        let p = key & MASK;
        if !camel && (size(key) < 6 || !eq(p, 5, ptr!(b"data-\0"))) {
            return false;
        }
        let dst = self.d + DATA_KEY;
        copy(dst, ptr!(b"data-"), 5);
        let mut i = if camel { 0u64 } else { 5 };
        let mut n = 5u64;
        while i < size(key) {
            let c = byte(p + i);
            i = i + 1;
            let upper = c >= 65 && c <= 90;
            if upper && camel {
                put(dst + n, 45);
                n = n + 1;
            }
            if n >= 64
                || !(upper || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95 || c == 45)
            {
                return false;
            }
            // dataset["task-id"] cannot alias dataset.taskId.
            if camel && c == 45 && i < size(key) && byte(p + i) >= 97 && byte(p + i) <= 122 {
                return false;
            }
            put(dst + n, if upper { c + 32 } else { c });
            n = n + 1;
        }
        put(dst + n, 0);
        n > 5
    }

    // Only the immutable opening tag of an already registered text leaf
    // is scanned. Both bounds belong to this document's active HTML slot.
    fn read_data(&mut self, i: u64, has: bool) -> u64 {
        if i >= get(self.d + NODES) {
            return self.fail(ERROR);
        }
        let tag = get(self.d + META + i * 16);
        let start = (tag & MASK) + size(tag);
        let stop = get(self.d + DOM + i * 64 + 8) - 1;
        if start < self.d + BODY || stop < start || stop >= self.html_end || byte(stop) != 62 {
            return self.fail(ERROR);
        }
        if stop - start > 2048 || !self.tick(1 + stop - start) {
            return self.fail(SPACE);
        }
        let value = forms::attribute(start, stop, self.d + DATA_KEY);
        if has {
            return if value == 0 { FALSE } else { TRUE };
        }
        if value == 0 {
            return NULL;
        }
        let p = value & MASK;
        self.literal(p, p + (value >> 32), true)
    }

    pub(super) fn data_property(&mut self, map: u64, key: u64) -> u64 {
        if !dataset(map) || !self.data_key(key, true) {
            return self.fail(ERROR);
        }
        let value = self.read_data(map - DATASET, false);
        if value == NULL {
            UNDEFINED
        } else {
            value
        }
    }

    pub(super) fn data_attribute(&mut self, node: u64, key: u64, has: bool) -> u64 {
        if self.node(node) == 0 || !self.data_key(key, false) {
            return self.fail(ERROR);
        }
        self.read_data(node - NODE, has)
    }

    // Parse a complete presence or equality test, even when a previous
    // part has already eliminated every node.
    fn data_filter(&mut self, start: u64, end: u64, expected: &mut u64) -> u64 {
        let key = skip_space(start, end);
        let mut p = word_end(key, end);
        if !self.data_key(text(key, p - key), false) {
            return 0;
        }
        p = skip_space(p, end);
        if p < end && byte(p) == 61 {
            p = skip_space(p + 1, end);
            if p == end {
                return 0;
            }
            if quote(byte(p)) {
                let q = byte(p);
                p = p + 1;
                let first = p;
                while p < end && byte(p) != q {
                    if byte(p) == 92 || byte(p) < 32 {
                        return 0;
                    }
                    p = p + 1;
                }
                if p == end {
                    return 0;
                }
                *expected = text(first, p - first);
                p = p + 1;
            } else {
                let first = p;
                p = word_end(p, end);
                if !name(first, p - first) {
                    return 0;
                }
                *expected = text(first, p - first);
            }
            p = skip_space(p, end);
        }
        if p < end && byte(p) == 93 {
            p + 1
        } else {
            0
        }
    }

    fn data_match(&mut self, i: u64, expected: u64) -> bool {
        if expected == UNSET {
            return self.read_data(i, true) == TRUE;
        }
        // Never retain decoded text from an intermediate selector test.
        let used = self.mem;
        let value = self.read_data(i, false);
        let hit = value >= STR && same(value & MASK, size(value), expected & MASK, size(expected));
        self.mem = used;
        hit
    }

    // Intersect at most eight simple selectors on the same text element.
    // The mask doubles as the result and a filter for subsequent scans.
    fn selection(&mut self, selector: u64, only: u64) -> u64 {
        if selector < STR || size(selector) == 0 || !self.tick(size(selector)) {
            return self.fail(ERROR);
        }
        let mut p = selector & MASK;
        let end = p + size(selector);
        let nodes = get(self.d + NODES);
        let mut mask = if only == 0 { (1u64 << nodes) - 1 } else { only };
        let mut parts = 0u64;
        let mut id = false;
        while p < end && self.err == 0 {
            if parts >= 8 {
                return self.fail(SPACE);
            }
            let kind = byte(p);
            let mut expected = UNSET;
            let mut key = p;
            if kind == 91 {
                p = self.data_filter(p + 1, end, &mut expected);
                if p == 0 {
                    return self.fail(ERROR);
                }
            } else {
                if kind == 35 || kind == 46 {
                    id = id || kind == 35;
                    key = p + 1;
                } else if parts != 0 {
                    return self.fail(ERROR);
                }
                p = word_end(key, end);
                if !name(key, p - key) {
                    return self.fail(ERROR);
                }
            }
            let mut i = 0u64;
            while i < nodes && self.err == 0 {
                let bit = 1u64 << i;
                if mask & bit != 0 {
                    let meta = self.d + META + i * 16;
                    if !self.tick(8) {
                        return 0;
                    }
                    let matched = if kind == 91 {
                        self.data_match(i, expected)
                    } else if kind == 35 {
                        let value = get(self.d + DOM + i * 64);
                        same(self.d + BODY + (value & 0xfffff), value >> 20, key, p - key)
                    } else if kind == 46 {
                        let value = classes(self.d, meta + 8);
                        let start = value & MASK;
                        self.tick(size(value))
                            && has_class(start, start + size(value), key, p - key)
                    } else {
                        tag_matches(get(meta), key, p - key)
                    };
                    if !matched {
                        mask = mask - bit;
                    }
                }
                i = i + 1;
            }
            parts = parts + 1;
        }
        if only == 0 && !id && get(self.d + ID_ONLY) != 0 {
            return self.fail(SPACE);
        }
        mask
    }

    pub(super) fn element_matches(&mut self, node: u64, selector: u64) -> u64 {
        if self.node(node) == 0 {
            return ZERO;
        }
        if self.selection(selector, 1u64 << (node - NODE)) != 0 {
            TRUE
        } else {
            FALSE
        }
    }

    pub(super) fn query(&mut self, selector: u64, all: bool) -> u64 {
        let mask = self.selection(selector, 0);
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
