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

pub(super) fn index(ui: &App, tag: u64, node: u64, attrs: u64, end: u64) -> u64 {
    let body = ui.d + BODY;
    let id = attr(body, attrs, end, ptr!(b"id\0"));
    // Both the rule prefilter and exact matching use the same live value.
    // The span may refer to a script string outside the HTML buffer.
    let mut class = javascript::class_override(ui, tag);
    if class == 0 {
        let raw = attr(body, attrs, end, ptr!(b"class\0"));
        if raw != 0 {
            class = (body + (raw & 0xfffff)) | ((raw >> 20) << 32);
        }
    }
    let mut mask = 0u64;
    let mut p = class & 0xffffffff;
    let stop = p + (class >> 32);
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
        mask = mask | bit(get(node), tag_len(node), 0) | bit(body + (id & 0xfffff), id >> 20, 35);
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
fn attribute(mut p: u64, end: u64, node: u64, hit: &mut bool) -> u64 {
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
    if node != 0 && *hit {
        let span = field(node, key, n);
        *hit =
            span != 0 && (value == 0 || test(span & 0xffffffff, span >> 32, value, size, op, fold));
    }
    p + 1
}
// Lookup distinguishes missing from empty boolean attributes. Use the
// same bounded 32-bit source spans as the HTML form parser.
fn field(node: u64, key: u64, n: u64) -> u64 {
    if n == 5 && get(node + 32) != 0 && eq(key, n, ptr!(b"class\0")) {
        return get(node + 32);
    }
    let stop = get(node + 40) & 0xffffffff;
    let mut at = get(node) + tag_len(node);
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
            return start | (len << 32);
        }
    }
    0
}

// Cache the language in the upper half of the source-end word, using
// 20-bit document offsets like id/class. An empty lang clears inheritance.
fn language(root: u64, node: u64) -> u64 {
    let body = root - STACK + BODY;
    let mut at = node;
    let mut span;
    loop {
        span = get(at + 40) >> 32;
        if span != 0 {
            break;
        }
        let local = field(at, ptr!(b"lang\0"), 4);
        if local != 0 || at == root {
            span = if local >> 32 == 0 {
                1
            } else {
                ((local & 0xffffffff) - body) | ((local >> 32) << 20)
            };
            break;
        }
        at = at - NODE;
    }
    while at <= node {
        set(at + 40, get(at + 40) | (span << 32));
        at = at + NODE;
    }
    span
}
fn lang(root: u64, node: u64, mut p: u64, end: u64) -> u64 {
    let data = if node == 0 {
        0u64
    } else {
        language(root, node)
    };
    let mut hit = 0u64;
    loop {
        let start = trivia(p, end);
        let stop = scan(start, end, 44, 44);
        let mut finish = tail(start, stop);
        let mut first = start;
        if first + 1 < finish && quote(byte(first)) && byte(first) == byte(finish - 1) {
            first = first + 1;
            finish = finish - 1;
        }
        if first == finish || name(first, finish) != finish {
            return ALL;
        }
        if data != 0
            && test(
                root - STACK + BODY + (data & 0xfffff),
                data >> 20,
                first,
                finish - first,
                124,
                true,
            )
        {
            hit = 1;
        }
        if stop == end {
            return hit;
        }
        p = stop + 1;
    }
}

// An+B uses unsigned magnitudes. Limit each term before the next
// multiplication and distinguish invalid syntax from a valid non-match.
fn magnitude(p: &mut u64, end: u64) -> u64 {
    let mut i = *p;
    let mut value = 0u64;
    while i < end && byte(i) >= 48 && byte(i) <= 57 {
        value = value * 10 + byte(i) - 48;
        if value > 2147483647 {
            return ALL;
        }
        i = i + 1;
    }
    if i == *p {
        return ALL;
    }
    *p = i;
    value
}
fn nth(mut p: u64, end: u64, mut index: u64) -> u64 {
    p = trivia(p, end);
    let end = tail(p, end);
    if p == end {
        return ALL;
    }
    if eq(p, end - p, ptr!(b"odd\0")) {
        return index & 1;
    }
    if eq(p, end - p, ptr!(b"even\0")) {
        return 1 - (index & 1);
    }
    let descending = byte(p) == 45;
    if descending || byte(p) == 43 {
        p = p + 1;
    }
    let mut step = 1u64;
    if p == end || lower(byte(p)) != 110 {
        step = magnitude(&mut p, end);
        if step == ALL {
            return ALL;
        }
        if p == end {
            return if !descending && index == step { 1 } else { 0 };
        }
        if lower(byte(p)) != 110 {
            return ALL;
        }
    }
    p = trivia(p + 1, end);
    let mut first = 0u64;
    if p < end {
        let minus = byte(p) == 45;
        if !minus && byte(p) != 43 {
            return ALL;
        }
        p = trivia(p + 1, end);
        let b = magnitude(&mut p, end);
        if b == ALL || p != end {
            return ALL;
        }
        // Move negative B to the index side of the equation.
        if minus {
            index = index + b;
        } else {
            first = b;
        }
    }
    if index == first {
        return 1;
    }
    if step == 0 || (descending && first < index) || (!descending && first > index) {
        return 0;
    }
    let delta = if descending {
        first - index
    } else {
        index - first
    };
    if div(delta, step) * step == delta {
        1
    } else {
        0
    }
}

// Most native controls have custom paint. Match only static HTML state,
// never focus, draft values, toggles, visited history or account data.
fn state(root: u64, node: u64, p: u64, n: u64) -> u64 {
    let tag = if node == 0 { 0u64 } else { get(node) };
    let size = if node == 0 { 0u64 } else { tag_len(node) };
    if eq(p, n, ptr!(b"first-child\0")) {
        return if position(root, node) == 1 { 1 } else { 0 };
    }
    if eq(p, n, ptr!(b"root\0")) {
        return if root == node && eq(tag, size, ptr!(b"html\0")) {
            1
        } else {
            0
        };
    }
    if eq(p, n, ptr!(b"link\0")) || eq(p, n, ptr!(b"any-link\0")) {
        return if (eq(tag, size, ptr!(b"a\0")) || eq(tag, size, ptr!(b"area\0")))
            && field(node, ptr!(b"href\0"), 4) != 0
        {
            1
        } else {
            0
        };
    }
    let disabled = eq(p, n, ptr!(b"disabled\0"));
    let required = eq(p, n, ptr!(b"required\0"));
    let control = eq(tag, size, ptr!(b"select\0"))
        || eq(tag, size, ptr!(b"textarea\0"))
        || eq(tag, size, ptr!(b"input\0"));
    if disabled || eq(p, n, ptr!(b"enabled\0")) {
        if control
            || eq(tag, size, ptr!(b"button\0"))
            || eq(tag, size, ptr!(b"fieldset\0"))
            || eq(tag, size, ptr!(b"optgroup\0"))
            || eq(tag, size, ptr!(b"option\0"))
        {
            let present = field(node, ptr!(b"disabled\0"), 8) != 0;
            if (disabled && present) || (!disabled && !present) {
                return 1;
            }
        }
        return 0;
    }
    if required || eq(p, n, ptr!(b"optional\0")) {
        if control {
            if eq(tag, size, ptr!(b"input\0")) {
                let kind = field(node, ptr!(b"type\0"), 4);
                let from = kind & 0xffffffff;
                let len = kind >> 32;
                if eq(from, len, ptr!(b"button\0"))
                    || eq(from, len, ptr!(b"image\0"))
                    || eq(from, len, ptr!(b"hidden\0"))
                    || eq(from, len, ptr!(b"submit\0"))
                    || eq(from, len, ptr!(b"reset\0"))
                    || eq(from, len, ptr!(b"range\0"))
                    || eq(from, len, ptr!(b"color\0"))
                {
                    return 0;
                }
            }
            let present = field(node, ptr!(b"required\0"), 8) != 0;
            if (required && present) || (!required && !present) {
                return 1;
            }
        }
        return 0;
    }
    ALL
}

struct Part {
    stop: u64,
    rank: u64,
    mask: u64,
    hit: bool,
}
fn failure(stop: u64) -> Part {
    Part {
        stop,
        rank: 0,
        mask: 0,
        hit: false,
    }
}
fn pseudo(root: u64, node: u64, key: u64, end: u64, level: u64) -> Part {
    let open = name(key, end);
    let n = open - key;
    if open == end || byte(open) != 40 {
        let yes = state(root, node, key, n);
        if yes == ALL {
            return failure(0);
        }
        return Part {
            stop: open,
            rank: 256,
            mask: 0,
            hit: node == 0 || yes != 0,
        };
    }
    let mut p = open + 1;
    let close = scan(p, end, 41, 41);
    if close == end {
        return failure(0);
    }
    let child = eq(key, n, ptr!(b"nth-child\0"));
    if child || eq(key, n, ptr!(b"lang\0")) {
        let yes = if child {
            nth(p, close, position(root, node))
        } else {
            lang(root, node, p, close)
        };
        if yes == ALL {
            return failure(0);
        }
        return Part {
            stop: close + 1,
            rank: 256,
            mask: 0,
            hit: node == 0 || yes != 0,
        };
    }
    let negative = eq(key, n, ptr!(b"not\0"));
    let zero = eq(key, n, ptr!(b"where\0"));
    if !negative && !zero && !eq(key, n, ptr!(b"is\0")) {
        return failure(0);
    }
    if level >= 3 {
        return failure(ALL);
    }
    let mut mask = ALL;
    let mut rank = 0u64;
    let mut any = false;
    loop {
        let start = trivia(p, close);
        let next = scan(start, close, 44, 44);
        let stop = tail(start, next);
        let item = part(root, node, start, stop, level + 1);
        // A resource limit rejects the whole selector even inside :is().
        if item.stop == ALL {
            return failure(ALL);
        }
        if item.stop != stop {
            if negative {
                return failure(0);
            }
        } else {
            // Specificity includes valid branches which do not match.
            if item.rank > rank {
                rank = item.rank;
            }
            if item.hit {
                mask = mask & item.mask;
                any = true;
            }
        }
        if next == close {
            break;
        }
        p = next + 1;
    }
    Part {
        stop: close + 1,
        rank: if zero { 0 } else { rank },
        mask: if negative { 0 } else { mask },
        hit: if negative { node == 0 || !any } else { any },
    }
}

// Share the grammar between compilation and matching. A null node
// checks syntax and document-wide class availability. A missing class
// remains a valid selector, especially inside :not() or a specificity tie.
fn part(root: u64, node: u64, start: u64, end: u64, level: u64) -> Part {
    if start == end {
        return failure(0);
    }
    let mut p = start;
    let mut rank = 0u64;
    let mut mask = 0u64;
    let mut hit = true;
    if byte(p) == 42 {
        p = p + 1;
    } else if ident(byte(p)) {
        p = name(p, end);
        rank = 1;
        if node == 0 {
            mask = bit(start, p - start, 0);
        } else {
            hit = tag_len(node) == p - start && same(start, get(node), p - start, true);
        }
    }
    while p < end && !space(byte(p)) && byte(p) != 62 {
        // Only top-level compounds are known valid at match time.
        // Nested alternatives still have to distinguish invalid from false.
        if node != 0 && level == 0 && !hit {
            return failure(0);
        }
        let c = byte(p);
        p = p + 1;
        if c == 91 {
            p = attribute(p, end, node, &mut hit);
            if p == 0 {
                return failure(0);
            }
            rank = rank + 256;
        } else if c == 58 {
            let sub = pseudo(root, node, p, end, level);
            if sub.stop == 0 || sub.stop == ALL {
                return failure(sub.stop);
            }
            p = sub.stop;
            rank = rank + sub.rank;
            mask = mask | sub.mask;
            hit = hit && sub.hit;
        } else if (c == 35 || c == 46) && p < end && ident(byte(p)) {
            let k = p;
            p = name(p, end);
            let n = p - k;
            rank = rank + if c == 35 { 65536 } else { 256 };
            if node == 0 {
                mask = mask | bit(k, n, c);
                hit = hit && (c != 46 || byte(class_slot(k, p)) != 0);
            } else if hit {
                let body = root - STACK + BODY;
                if c == 35 {
                    let id = get(node + 24);
                    hit = id >> 20 == n && same(body + (id & 0xfffff), k, n, false);
                } else {
                    hit = get(node + 48) & bit(k, n, 46) != 0 && has_class(k, n, get(node + 32));
                }
            }
        } else {
            return failure(0);
        }
    }
    if p == start {
        return failure(0);
    }
    Part {
        stop: p,
        rank,
        mask,
        hit,
    }
}

// Ordinary comma lists are strict, unlike :is() and :where(). Validate
// before inserting any alternative. A lone selector is checked at insert.
pub(super) fn valid(mut key: u64, end: u64) -> bool {
    let mut count = 0u64;
    loop {
        key = trivia(key, end);
        let next = scan(key, end, 44, 44);
        if count == 0 && next == end {
            return true;
        }
        let finish = tail(key, next);
        if count == COUNT || finish == key || finish - key > 160 || !compile(0, key, finish) {
            return false;
        }
        count = count + 1;
        if next == end {
            return true;
        }
        key = next + 1;
    }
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
        plan = (plan << 8) | (p - key + 1);
        let item = part(0, 0, p, end, 0);
        if item.stop == 0 || item.stop == ALL || (rec != 0 && !item.hit) {
            return false;
        }
        rank = rank + item.rank;
        mask = item.mask;
        p = skip(item.stop, end);
        if p < end && byte(p) == 62 {
            p = skip(p + 1, end);
            if p == end {
                return false;
            }
        }
    }
    if rec != 0 {
        set(rec, key);
        set(rec + 8, (end - key) | (rank << 8));
        set(rec + 48, mask);
        set(rec + 56, plan);
    }
    plan != 0
}
fn has_class(key: u64, n: u64, meta: u64) -> bool {
    let mut p = meta & 0xffffffff;
    let end = p + (meta >> 32);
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
                let root = ui.d + STACK;
                let m = part(root, root + (i - 1) * NODE, start, end, 0);
                if m.hit && m.stop == end {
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
