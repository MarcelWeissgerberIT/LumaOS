//! Compile bounded selector chains. The 64-bit filter is a reject-only
//! optimization. Every surviving token is compared against the DOM stack.
use super::*;

fn ident(c: u64) -> bool {
    (lower(c) >= 97 && lower(c) <= 122) || c == 95 || c == 45 || c >= 128
}
pub(super) fn name(mut p: u64, end: u64) -> u64 {
    while p < end && (ident(byte(p)) || (byte(p) >= 48 && byte(p) <= 57)) {
        p = p + 1;
    }
    p
}
fn bit(p: u64, n: u64, kind: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    1u64 << ((lower(byte(p)) * 13 + lower(byte(p + n - 1)) * 7 + n * 5 + kind) & 63)
}
// These 16 KiB belong to layout boxes only after CSS preparation.
// The prepass starts on the cleared layout region. A hash collision
// merely retains a rule for the normal exact selector comparison.
fn class_slot(mut p: u64, end: u64) -> u64 {
    let mut hash = 0u64;
    while p < end {
        hash = hash * 131 + byte(p);
        p = p + 1;
    }
    WEB_BASE + (WEB_LAYOUT - WEB_EXTRA) * 4096 + 8192 + (hash & 16383)
}

pub(super) fn index(body: u64, node: u64, attrs: u64, end: u64) -> u64 {
    let id = attr(body, attrs, end, ptr!(b"id\0"));
    let class = attr(body, attrs, end, ptr!(b"class\0"));
    let mut mask = 0u64;
    let mut p = body + (class & 0xfffff);
    let stop = p + (class >> 20);
    while p < stop {
        let start = skip(p, stop);
        p = start;
        while p < stop && !space(byte(p)) {
            p = p + 1;
        }
        if node == 0 {
            put(class_slot(start, p), 1);
        } else {
            mask = mask | bit(start, p - start, 46);
        }
    }
    if node != 0 {
        set(node + 24, id);
        set(node + 32, class);
        set(node + 40, end);
        mask = mask | bit(get(node), get(node + 8), 0) | bit(body + (id & 0xfffff), id >> 20, 35);
        set(node + 48, mask);
    }
    mask
}
// Attribute operators compare byte spans. The i modifier folds ASCII only.
fn test(start: u64, len: u64, key: u64, n: u64, op: u64, fold: bool) -> bool {
    if len < n {
        return false;
    }
    if op == 61 {
        return len == n && same(start, key, n, fold);
    }
    if n == 0 {
        return false;
    }
    if op == 94 {
        return same(start, key, n, fold);
    }
    if op == 36 {
        return same(start + len - n, key, n, fold);
    }
    if op == 124 {
        return (len == n || byte(start + n) == 45) && same(start, key, n, fold);
    }
    let end = start + len;
    let mut at = start;
    if op == 126 {
        while at < end {
            let from = skip(at, end);
            at = from;
            while at < end && !space(byte(at)) {
                at = at + 1;
            }
            if at - from == n && same(from, key, n, fold) {
                return true;
            }
        }
        return false;
    }
    while at + n <= end {
        if same(at, key, n, fold) {
            return true;
        }
        at = at + 1;
    }
    false
}
// Attribute presence, exact value, substring, word and language tests.
// With a null node validate syntax only, otherwise match an open tag.
fn attribute(mut p: u64, end: u64, node: u64) -> u64 {
    p = skip(p, end);
    if p == end || !ident(byte(p)) {
        return 0;
    }
    let key = p;
    p = name(p, end);
    let n = p - key;
    p = skip(p, end);
    let mut value = 0u64;
    let mut size = 0u64;
    let mut op = 61u64;
    let mut fold = false;
    if p < end && byte(p) != 93 {
        op = byte(p);
        if op != 61 {
            if op != 94 && op != 36 && op != 42 && op != 126 && op != 124 {
                return 0;
            }
            p = p + 1;
            if p >= end || byte(p) != 61 {
                return 0;
            }
        }
        p = skip(p + 1, end);
        if p == end {
            return 0;
        }
        if quote(byte(p)) {
            let q = byte(p);
            value = p + 1;
            p = value;
            while p < end && byte(p) != q {
                if byte(p) == 92 {
                    return 0;
                }
                p = p + 1;
            }
            if p == end {
                return 0;
            }
            size = p - value;
            p = p + 1;
        } else {
            value = p;
            p = name(p, end);
            if value == p {
                return 0;
            }
            size = p - value;
        }
        p = skip(p, end);
        if p < end && byte(p) != 93 {
            let flag = lower(byte(p));
            if flag != 105 && flag != 115 {
                return 0;
            }
            fold = flag == 105;
            p = skip(p + 1, end);
        }
    }
    if p >= end || byte(p) != 93 {
        return 0;
    }
    if node == 0 {
        return p + 1;
    }
    let stop = get(node + 40);
    let mut at = get(node) + get(node + 8);
    if stop < at || stop - at > 2048 {
        return 0;
    }
    while at < stop {
        at = skip(at, stop);
        let k = at;
        while at < stop && !space(byte(at)) && byte(at) != 61 {
            at = at + 1;
        }
        let hit = at - k == n && same(k, key, n, true);
        at = skip(at, stop);
        let mut start = at;
        let mut len = 0u64;
        if at < stop && byte(at) == 61 {
            at = skip(at + 1, stop);
            if at < stop && quote(byte(at)) {
                let q = byte(at);
                start = at + 1;
                at = start;
                while at < stop && byte(at) != q {
                    at = at + 1;
                }
                if at == stop {
                    return 0;
                }
                len = at - start;
                at = at + 1;
            } else {
                start = at;
                while at < stop && !space(byte(at)) {
                    at = at + 1;
                }
                len = at - start;
            }
        }
        if hit {
            if value == 0 || test(start, len, value, size, op, fold) {
                return p + 1;
            }
            return 0;
        }
    }
    0
}
// +0 first byte, +8 length | specificity << 8, +48 last compound's
// filter, +56 start offsets + 1 in reverse order, one byte per compound.
pub(super) fn compile(rec: u64, key: u64, end: u64) -> bool {
    let mut rank = 0u64;
    let mut plan = 0u64;
    let mut mask = 0u64;
    let mut p = key;
    while p < end {
        if plan >> 40 != 0 {
            return false;
        }
        let start = p;
        plan = (plan << 8) | (start - key + 1);
        mask = 0;
        if byte(p) == 42 {
            p = p + 1;
        } else if ident(byte(p)) {
            p = name(p, end);
            rank = rank + 1;
            mask = bit(start, p - start, 0);
        }
        while p < end && !space(byte(p)) && byte(p) != 62 {
            let c = byte(p);
            p = p + 1;
            if c == 91 {
                p = attribute(p, end, 0);
                if p == 0 {
                    return false;
                }
                rank = rank + 256;
            } else if c == 58 && p + 4 <= end && eq(p, 4, ptr!(b"root\0")) {
                p = p + 4;
                rank = rank + 256;
            } else if (c == 35 || c == 46) && p < end && ident(byte(p)) {
                let k = p;
                p = name(p, end);
                if c == 46 && byte(class_slot(k, p)) == 0 {
                    return false;
                }
                mask = mask | bit(k, p - k, c);
                rank = rank + if c == 35 { 65536 } else { 256 };
            } else {
                return false;
            }
        }
        if start == p {
            return false;
        }
        p = skip(p, end);
        if p < end && byte(p) == 62 {
            p = skip(p + 1, end);
            if p == end {
                return false;
            }
        }
    }
    set(rec, key);
    set(rec + 8, (end - key) | (rank << 8));
    set(rec + 48, mask);
    set(rec + 56, plan);
    plan != 0
}
fn has_class(body: u64, key: u64, n: u64, meta: u64) -> bool {
    let mut p = body + (meta & 0xfffff);
    let end = p + (meta >> 20);
    while p < end {
        let start = skip(p, end);
        p = start;
        while p < end && !space(byte(p)) {
            p = p + 1;
        }
        if p - start == n && same(start, key, n, false) {
            return true;
        }
    }
    false
}
fn compound(ui: &App, depth: u64, mut p: u64, end: u64) -> bool {
    let node = ui.d + STACK + (depth - 1) * NODE;
    let body = ui.d + BODY;
    let filter = get(node + 48);
    if byte(p) == 42 {
        p = p + 1;
    } else if ident(byte(p)) {
        let start = p;
        p = name(p, end);
        if get(node + 8) != p - start || !same(start, get(node), p - start, true) {
            return false;
        }
    }
    while p < end {
        let kind = byte(p);
        p = p + 1;
        if kind == 91 {
            p = attribute(p, end, node);
            if p == 0 {
                return false;
            }
        } else if kind == 58 {
            if depth != 1 || !eq(get(node), get(node + 8), ptr!(b"html\0")) {
                return false;
            }
            p = p + 4;
        } else {
            let k = p;
            p = name(p, end);
            let n = p - k;
            if kind == 35 {
                let id = get(node + 24);
                if id >> 20 != n || !same(body + (id & 0xfffff), k, n, false) {
                    return false;
                }
            } else if filter & bit(k, n, 46) == 0 || !has_class(body, k, n, get(node + 32)) {
                return false;
            }
        }
    }
    true
}
// A bit per possible ancestor avoids recursive backtracking for chains
// such as ".outer > .card .label" with several nested .card elements.
pub(super) fn matches(ui: &App, depth: u64, rec: u64) -> bool {
    let key = get(rec);
    let mut end = key + (get(rec + 8) & 255);
    let mut plan = get(rec + 56);
    let mut candidates = 1u64 << depth;
    let mut level = depth;
    while plan != 0 && candidates != 0 {
        let start = key + (plan & 255) - 1;
        plan = plan >> 8;
        let mut prev = trim(key, start);
        let direct = prev > key && byte(prev - 1) == 62;
        if direct {
            prev = trim(key, prev - 1);
        }
        let mut next = 0u64;
        let mut i = level;
        while i > 0 && candidates != 0 {
            let flag = 1u64 << i;
            if candidates & flag != 0 {
                candidates = candidates - flag;
                if compound(ui, i, start, end) {
                    if plan == 0 {
                        return true;
                    }
                    if !direct {
                        next = flag - 1;
                        level = i;
                        break;
                    }
                    next = next | (flag >> 1);
                }
            }
            i = i - 1;
        }
        candidates = next & (ALL - 1);
        end = prev;
        level = level - 1;
    }
    false
}
