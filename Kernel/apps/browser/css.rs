//! Text cascade. Selectors refer to stable spans in the active HTML or
//! stylesheet. Rebuild before layout whenever either backing store changes.
use super::*;

#[path = "css/geometry.rs"]
pub(super) mod geometry;
#[path = "css/selectors.rs"]
mod selectors;
#[path = "css/values.rs"]
mod values;

// Two non-contiguous pages. Page 28 holds a header, 24 open elements,
// a sorted index, then the first 32 records. The other 64 occupy page 31.
// Pages 29 and 30 belong to navigation and POST respectively.
const CACHE: u64 = 28 * 4096;
const TEMP: u64 = CACHE + 16;
const STACK: u64 = CACHE + 64;
const NODE: u64 = 56;
const ORDER: u64 = STACK + 24 * NODE;
const COUNT: u64 = 96;
const ALL: u64 = 0xffffffffffffffff;
const VIEW: u64 = 0xffffffff00000000;
pub(super) const FG: u64 = 1u64 << 48;
pub(super) const BG: u64 = 1u64 << 49;
const ALIGN: u64 = 3u64 << 50;
pub(super) const CENTER: u64 = 1u64 << 50;
const RIGHT: u64 = 2u64 << 50;
pub(super) const UNDER: u64 = 1u64 << 52;
pub(super) const HIDDEN: u64 = 1u64 << 53;
pub(super) const PRE: u64 = 1u64 << 54;
pub(super) const BAR: u64 = 1u64 << 55;
pub(super) const BOLD: u64 = 1u64 << 56;
pub(super) const FLEX: u64 = 1u64 << 57;
pub(super) const GRID: u64 = 1u64 << 58;
pub(super) const DISPLAY: u64 = FLEX | GRID;
pub(super) const RGB: u64 = 0xffffff;

fn record(ui: &App, i: u64) -> u64 {
    if i < 32 {
        ui.d + CACHE + 2048 + i * 64
    } else {
        ui.d + 31 * 4096 + (i - 32) * 64
    }
}
fn lower(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn same(p: u64, k: u64, n: u64, fold: bool) -> bool {
    let mut i = 0u64;
    while i < n {
        let a = byte(p + i);
        let b = byte(k + i);
        if if fold { lower(a) != lower(b) } else { a != b } {
            return false;
        }
        i = i + 1;
    }
    true
}
fn skip(mut p: u64, end: u64) -> u64 {
    while p < end && space(byte(p)) {
        p = p + 1;
    }
    p
}
fn trim(p: u64, mut end: u64) -> u64 {
    while p < end && space(byte(end - 1)) {
        end = end - 1;
    }
    end
}
fn comment(p: u64, end: u64) -> bool {
    p + 1 < end && byte(p) == 47 && byte(p + 1) == 42
}
fn trivia(mut p: u64, end: u64) -> u64 {
    p = skip(p, end);
    while comment(p, end) {
        p = p + 2;
        while p + 1 < end && !(byte(p) == 42 && byte(p + 1) == 47) {
            p = p + 1;
        }
        if p + 1 >= end {
            return end;
        }
        p = skip(p + 2, end);
    }
    p
}
// Skip delimited tokens, including strings, functions and nested blocks.
// Stop only at an unquoted delimiter at the original nesting level.
fn scan(mut p: u64, end: u64, a: u64, b: u64) -> u64 {
    let mut q = 0u64;
    let mut nest = 0u64;
    while p < end {
        let c = byte(p);
        if c == 92 {
            p = min(end, p + 2);
            continue;
        }
        if q != 0 {
            if c == q {
                q = 0;
            }
        } else if quote(c) {
            q = c;
        } else if comment(p, end) {
            p = trivia(p, end);
            continue;
        } else if nest == 0 && (c == a || c == b) {
            break;
        } else if c == 123 || c == 40 || c == 91 {
            nest = nest + 1;
        } else if nest != 0 && (c == 125 || c == 41 || c == 93) {
            nest = nest - 1;
        }
        p = p + 1;
    }
    p
}
// Ignore trailing comments only at token boundaries.
fn tail(start: u64, end: u64) -> u64 {
    let mut p = start;
    let mut last = p;
    while p < end {
        if space(byte(p)) || comment(p, end) {
            p = trivia(p, end);
        } else {
            p = p + 1;
            last = p;
        }
    }
    last
}
fn merge(old: u64, mask: u64, value: u64) -> u64 {
    (old & (ALL - mask)) | (value & mask)
}

// Supported media queries are conjunctions of screen/all and px width bounds.
// Store their intersection. Window resizes need no stylesheet reparse.
fn media(mut p: u64, end: u64, view: u64) -> u64 {
    let mut lo = view & 0xffffffff;
    let mut hi = view >> 32;
    let mut terms = 0u64;
    p = trivia(p, end);
    while p < end {
        if terms != 0 {
            if p + 3 >= end || !eq(p, 3, ptr!(b"and\0")) {
                return 0;
            }
            p = trivia(p + 3, end);
        }
        if p < end && byte(p) == 40 {
            let start = trivia(p + 1, end);
            p = start;
            while p < end && byte(p) != 58 {
                p = p + 1;
            }
            if p >= end {
                return 0;
            }
            let n = trim(start, p) - start;
            let number = trivia(p + 1, end);
            p = number;
            let mut size = 0u64;
            while p < end && byte(p) >= 48 && byte(p) <= 57 {
                size = size * 10 + byte(p) - 48;
                if size > 1000000 {
                    return 0;
                }
                p = p + 1;
            }
            if p == number || p + 2 >= end || !eq(p, 2, ptr!(b"px\0")) {
                return 0;
            }
            p = trivia(p + 2, end);
            if p >= end || byte(p) != 41 {
                return 0;
            }
            p = p + 1;
            if eq(start, n, ptr!(b"min-width\0")) {
                if size > lo {
                    lo = size;
                }
            } else if eq(start, n, ptr!(b"max-width\0")) {
                hi = min(hi, size);
            } else {
                return 0;
            }
        } else if terms == 0 {
            let first = p;
            while p < end && !space(byte(p)) {
                p = p + 1;
            }
            if !eq(first, p - first, ptr!(b"screen\0")) && !eq(first, p - first, ptr!(b"all\0")) {
                return 0;
            }
        } else {
            return 0;
        }
        terms = terms + 1;
        p = trivia(p, end);
    }
    if terms == 0 || lo > hi {
        0
    } else {
        lo | (hi << 32)
    }
}
pub(super) fn prepare(ui: &App) {
    set(ui.d + CACHE, 0);
    set(ui.d + CACHE + 8, 0);
    layout::reset(ui);
    tabs::reset_title(ui);
    // Discard impossible class selectors before spending the 96-rule budget.
    walk(ui, 0, 0, 7);
    layout(ui, 0, 0, 2);
}
pub(super) fn classes(body: u64, attrs: u64, end: u64) {
    selectors::index(body, 0, attrs, end);
}
pub(super) fn sheet(ui: &App, p: u64, end: u64) {
    rules(ui, p, end, VIEW, 0);
}
fn rules(ui: &App, mut p: u64, end: u64, view: u64, level: u64) {
    let temp = ui.d + TEMP;
    while p < end && get(ui.d + CACHE) < COUNT {
        let start = trivia(p, end);
        let open = scan(start, end, 123, 59);
        if open == end {
            break;
        }
        if byte(open) == 59 {
            p = open + 1;
            continue;
        }
        let close = scan(open + 1, end, 125, 125);
        if close == end {
            break;
        }
        p = close + 1;
        if byte(start) == 64 {
            if level < 3 && start + 6 < open && eq(start, 6, ptr!(b"@media\0")) {
                let range = media(start + 6, open, view);
                if range != 0 {
                    rules(ui, open + 1, close, range, level + 1);
                }
            }
            continue;
        }
        let root = level == 0 && eq(start, tail(start, open) - start, ptr!(b":root\0"));
        values::properties(ui, temp, open + 1, close, root);
        if get(temp) == 0 && get(geometry::TEMP) == 0 {
            continue;
        }
        let mut key = start;
        while key < open && get(ui.d + CACHE) < COUNT {
            key = trivia(key, open);
            let next = scan(key, open, 44, 44);
            let finish = tail(key, next);
            if finish > key && finish - key <= 160 {
                insert(ui, key, finish, view);
            }
            key = next + 1;
        }
    }
}
// Insertion sort the small byte index once. Later rules of equal specificity
// win. An important property is protected independently from the other bits.
fn insert(ui: &App, key: u64, end: u64, view: u64) {
    let count = get(ui.d + CACHE);
    let at = record(ui, count);
    if !selectors::compile(at, key, end) {
        return;
    }
    geometry::save(count);
    if get(ui.d + TEMP + 8) & DISPLAY != 0 {
        layout::enable();
    }
    set(at + 16, get(ui.d + TEMP));
    set(at + 24, get(ui.d + TEMP + 8));
    set(at + 32, get(ui.d + TEMP + 16));
    set(at + 40, view);
    let rank = get(at + 8) >> 8;
    let order = ui.d + ORDER;
    let mut j = count;
    while j > 0 {
        let prev = byte(order + j - 1);
        if get(record(ui, prev) + 8) >> 8 <= rank {
            break;
        }
        put(order + j, prev);
        j = j - 1;
    }
    put(order + j, count);
    set(ui.d + CACHE, count + 1);
}
pub(super) fn alignment(style: u64) -> u64 {
    style & ALIGN
}
// Replaced elements participate in the cascade but cannot become ancestors.
pub(super) fn leaf(ui: &App, line: &Layout, tag: u64, n: u64, attrs: u64, end: u64) -> u64 {
    if line.depth >= 24 {
        return line.style;
    }
    push(ui, line.depth, tag, n, line.style);
    apply(ui, tag, n, attrs, end, line.style, line.depth + 1)
}
pub(super) fn left(ui: &App, style: u64, pixels: u64) -> u64 {
    let indent = if style & BAR != 0 { 16u64 } else { 0 };
    match style & ALIGN {
        CENTER => (ui.w - pixels) >> 1,
        RIGHT => ui.w - 30 - pixels,
        _ => 30 + indent,
    }
}
pub(super) fn apply(
    ui: &App,
    tag: u64,
    n: u64,
    attrs: u64,
    end: u64,
    mut style: u64,
    depth: u64,
) -> u64 {
    let inherited = style;
    style = style & (ALL - DISPLAY);
    let collecting = layout::collecting();
    if collecting {
        geometry::clear(geometry::CURRENT);
    }
    if eq(tag, n, ptr!(b"pre\0")) {
        style = style | PRE;
    }
    if eq(tag, n, ptr!(b"b\0")) || eq(tag, n, ptr!(b"strong\0")) {
        style = style | BOLD;
    }
    if eq(tag, n, ptr!(b"u\0")) {
        style = style | UNDER;
    }
    let body = ui.d + BODY;
    // HTML presentational hints precede author rules, including inline styles.
    // The presence of hidden counts even without a value. A descendant
    // cannot undo the display state inherited from a hidden ancestor.
    if forms::hidden_attribute(attrs, end) {
        style = style | HIDDEN;
    }
    if eq(tag, n, ptr!(b"center\0")) {
        style = (style & (ALL - ALIGN)) | CENTER;
    } else if eq(tag, n, ptr!(b"div\0"))
        || eq(tag, n, ptr!(b"td\0"))
        || eq(tag, n, ptr!(b"th\0"))
        || eq(tag, n, ptr!(b"p\0"))
    {
        let span = attr(body, attrs, end, ptr!(b"align\0"));
        let p = body + (span & 0xfffff);
        if eq(p, span >> 20, ptr!(b"center\0")) {
            style = (style & (ALL - ALIGN)) | CENTER;
        } else if eq(p, span >> 20, ptr!(b"right\0")) {
            style = (style & (ALL - ALIGN)) | RIGHT;
        } else if eq(p, span >> 20, ptr!(b"left\0")) {
            style = style & (ALL - ALIGN);
        }
    }
    let count = get(ui.d + CACHE);
    let mut important = 0u64;
    if count > 0 {
        let node = ui.d + STACK + (depth - 1) * NODE;
        let filter = selectors::index(body, node, attrs, end);
        let mut i = 0u64;
        while i < count {
            let index = byte(ui.d + ORDER + i);
            let rec = record(ui, index);
            i = i + 1;
            let need = get(rec + 48);
            if filter & need != need {
                continue;
            }
            let view = get(rec + 40);
            if ui.w < (view & 0xffffffff) || ui.w > (view >> 32) {
                continue;
            }
            if selectors::matches(ui, depth, rec) {
                if collecting {
                    geometry::cascade(index);
                }
                let priority = get(rec + 32);
                let mask = get(rec + 16) & ((ALL - important) | priority);
                style = merge(style, mask, get(rec + 24));
                important = important | priority;
            }
        }
    }
    let inline = attr(body, attrs, end, ptr!(b"style\0"));
    if inline != 0 {
        let p = body + (inline & 0xfffff);
        let dst = ui.d + TEMP;
        values::properties(ui, dst, p, p + (inline >> 20), false);
        if collecting {
            geometry::cascade(COUNT);
        }
        let mask = get(dst) & ((ALL - important) | get(dst + 16));
        style = merge(style, mask, get(dst + 8));
    }
    style | (inherited & HIDDEN)
}
pub(super) fn push(ui: &App, depth: u64, tag: u64, n: u64, style: u64) {
    let at = ui.d + STACK + depth * NODE;
    set(at, tag);
    set(at + 8, n);
    set(at + 16, style);
}
pub(super) fn pop(ui: &App, depth: u64, tag: u64, n: u64) -> u64 {
    let mut i = depth;
    while i > 0 {
        i = i - 1;
        let at = ui.d + STACK + i * NODE;
        if get(at + 8) == n && same(get(at), tag, n, true) {
            return i;
        }
    }
    depth
}
pub(super) fn style(ui: &App, depth: u64) -> u64 {
    get(ui.d + STACK + depth * NODE + 16)
}
