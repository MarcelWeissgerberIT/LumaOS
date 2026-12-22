//! Non-inherited CSS sizing fields. Each rule stores its own mask and
//! priority bits. A grid track list is a single property in the cascade.
use super::*;

#[path = "math.rs"]
mod math;

pub(crate) const X_GAP: u64 = 0;
pub(crate) const Y_GAP: u64 = 1;
pub(crate) const WRAP: u64 = 2;
pub(crate) const AXIS: u64 = 3;
pub(crate) const JUSTIFY: u64 = 4;
pub(crate) const ALIGN_ITEMS: u64 = 5;
pub(crate) const PAD_X: u64 = 6;
pub(crate) const PAD_Y: u64 = 7;
pub(crate) const WIDTH: u64 = 8;
pub(crate) const BASIS: u64 = 9;
pub(crate) const GROW: u64 = 10;
pub(crate) const SHRINK: u64 = 11;
pub(crate) const MIN_W: u64 = 12;
pub(crate) const MIN_H: u64 = 13;
pub(crate) const SPAN: u64 = 14;
pub(crate) const TEMPLATE: u64 = 15;
// Indices 16..23 hold grid track sizes and share the TEMPLATE bit.
pub(crate) const MARGIN_LEFT: u64 = 24;
pub(crate) const MARGIN_RIGHT: u64 = 25;
pub(crate) const RADIUS: u64 = 26;
pub(crate) const PAD_LEFT: u64 = 27;
pub(crate) const PAD_RIGHT: u64 = 28;
pub(crate) const MAX_W: u64 = 29;
const MASK: u64 = 0xffffffff;
pub(crate) const FR: u64 = 32768;
pub(crate) const AUTO_FIT: u64 = 16384;
pub(crate) const AUTO_FILL: u64 = 8192;
pub(crate) const AUTO: u64 = 65535;
const INVALID: u64 = 65536;
const STRIDE: u64 = 64;
const BASE: u64 = WEB_BASE + (WEB_LAYOUT - WEB_EXTRA) * 4096;
const RULE: u64 = BASE;
pub(super) const TEMP: u64 = BASE + 96 * STRIDE;
pub(crate) const CURRENT: u64 = TEMP + STRIDE;

pub(super) fn clear(at: u64) {
    set(at, 0);
    set(at + 8, 0);
}
// The low halves of the first two words are masks. The high halves
// hold two 16-bit margins, a 13-bit radius and two 9-bit paddings.
fn offset(id: u64) -> u64 {
    match id {
        // Pack the two small enums into one word to make room for
        // max-width without moving the fixed style and grid tables.
        WRAP => 20,
        AXIS => 21,
        MAX_W => 22,
        MARGIN_LEFT => 4,
        MARGIN_RIGHT => 6,
        _ => 16 + id * 2,
    }
}
fn shift(id: u64) -> u64 {
    if id == RADIUS {
        32
    } else if id == PAD_LEFT {
        45
    } else {
        54
    }
}
fn store(at: u64, id: u64, v: u64) {
    if id >= RADIUS && id != MAX_W {
        let bits = if id == RADIUS { 8191u64 } else { 511u64 };
        let amount = shift(id);
        set(at + 8, merge(get(at + 8), bits << amount, v << amount));
        return;
    }
    let p = at + offset(id);
    put(p, v);
    if id != WRAP && id != AXIS {
        put(p + 1, v >> 8);
    }
}
pub(crate) fn read(at: u64, id: u64) -> u64 {
    if id >= RADIUS && id != MAX_W {
        let bits = if id == RADIUS { 8191u64 } else { 511u64 };
        return (get(at + 8) >> shift(id)) & bits;
    }
    let p = at + offset(id);
    if id == WRAP || id == AXIS {
        byte(p)
    } else {
        byte(p) | (byte(p + 1) << 8)
    }
}
pub(crate) fn value(at: u64, id: u64, default: u64) -> u64 {
    if get(at) & (1u64 << id) == 0 {
        default
    } else {
        read(at, id)
    }
}
fn assign(at: u64, id: u64, val: u64, priority: bool) -> bool {
    let mask = 1u64 << id;
    if val >= INVALID || (!priority && get(at + 8) & mask != 0) {
        return false;
    }
    set(at, get(at) | mask);
    if priority {
        set(at + 8, get(at + 8) | mask);
    }
    store(at, id, val);
    true
}
pub(super) fn save(i: u64) {
    tabs::move64(RULE + i * STRIDE, TEMP, STRIDE);
}
pub(super) fn cascade(i: u64) {
    let source = RULE + i * STRIDE;
    let priority = get(source + 8) & MASK;
    let mut mask = get(source) & MASK & ((ALL - get(CURRENT + 8)) | priority);
    if mask == 0 {
        return;
    }
    set(CURRENT, get(CURRENT) | mask);
    set(CURRENT + 8, get(CURRENT + 8) | priority);
    if mask & (1u64 << TEMPLATE) != 0 {
        set(CURRENT + 48, get(source + 48));
        set(CURRENT + 56, get(source + 56));
    }
    let mut id = 0u64;
    while mask != 0 {
        if mask & 1 != 0 {
            store(CURRENT, id, read(source, id));
        }
        mask = mask >> 1;
        id = id + 1;
    }
}
fn number(p: u64, n: u64) -> u64 {
    if n == 0 || n > 4 {
        return INVALID;
    }
    let mut i = 0u64;
    let mut sum = 0u64;
    while i < n {
        let c = byte(p + i);
        if c < 48 || c > 57 {
            return INVALID;
        }
        sum = sum * 10 + c - 48;
        i = i + 1;
    }
    if sum > 4096 {
        INVALID
    } else {
        sum
    }
}
fn px(p: u64, n: u64) -> u64 {
    let v = media::length(p, p + n);
    if v > 4096000 {
        INVALID
    } else {
        div(v + 500, 1000)
    }
}
fn size(p: u64, n: u64) -> u64 {
    if eq(p, n, ptr!(b"auto\0")) {
        return AUTO;
    }
    if n > 4 && byte(p + n - 1) == 41 {
        return math::parse(p, n);
    }
    scalar(p, n)
}
fn scalar(p: u64, n: u64) -> u64 {
    if n > 1 && byte(p + n - 1) == 37 {
        let v = number(p, n - 1);
        if v <= 100 {
            return FR | v;
        }
        return INVALID;
    }
    px(p, n)
}
pub(crate) fn dimension(raw: u64, space: u64) -> u64 {
    if raw == AUTO {
        space
    } else if raw & FR != 0 {
        div(space * (raw & 32767), 100)
    } else if raw > 4096 {
        math::resolve(raw, space)
    } else {
        min(raw, space)
    }
}
fn token(mut p: u64, end: u64) -> u64 {
    while p < end && !space(byte(p)) {
        p = p + 1;
    }
    p
}
fn pair(p: u64, n: u64, first: u64, second: u64, priority: bool) {
    let split = token(p, p + n);
    let next = skip(split, p + n);
    let y = px(p, split - p);
    let x = if next == p + n {
        y
    } else {
        px(next, p + n - next)
    };
    if y <= 256 && x <= 256 {
        assign(TEMP, first, y, priority);
        assign(TEMP, second, x, priority);
    }
}
fn margin(p: u64, n: u64) -> u64 {
    if eq(p, n, ptr!(b"auto\0")) {
        AUTO
    } else {
        px(p, n)
    }
}
fn spacing(mut p: u64, end: u64, priority: bool, padding: bool) {
    let mut left = 0u64;
    let mut right = 0u64;
    let mut count = 0u64;
    let mut top = 0u64;
    while p < end {
        let next = token(p, end);
        let v = if padding {
            px(p, next - p)
        } else {
            margin(p, next - p)
        };
        if v == INVALID || count == 4 || (padding && v > 256) {
            return;
        }
        if count == 0 {
            top = v;
        }
        if count < 2 {
            left = v;
            right = v;
        } else if count == 3 {
            left = v;
        }
        count = count + 1;
        p = skip(next, end);
    }
    if padding {
        assign(TEMP, PAD_X, left, priority);
        assign(TEMP, PAD_Y, top, priority);
        assign(TEMP, PAD_LEFT, left, priority);
        assign(TEMP, PAD_RIGHT, right, priority);
    } else {
        assign(TEMP, MARGIN_LEFT, left, priority);
        assign(TEMP, MARGIN_RIGHT, right, priority);
    }
}
fn track(p: u64, n: u64) -> u64 {
    if n > 2 && eq(p + n - 2, 2, ptr!(b"fr\0")) {
        let weight = number(p, n - 2);
        if weight > 0 && weight <= 64 {
            return FR | weight;
        }
    }
    if eq(p, n, ptr!(b"auto\0")) {
        return FR | 1;
    }
    let fixed = px(p, n);
    if fixed == 0 {
        INVALID
    } else {
        fixed
    }
}
fn tracks(mut p: u64, n: u64, priority: bool) {
    let end = p + n;
    if n > 9 && eq(p, 7, ptr!(b"repeat(\0")) && byte(end - 1) == 41 {
        let first = skip(p + 7, end - 1);
        let sep = scan(first, end - 1, 44, 44);
        if sep >= end - 1 {
            return;
        }
        let len = trim(first, sep) - first;
        let arg = skip(sep + 1, end - 1);
        let last = trim(arg, end - 1);
        let fit = eq(first, len, ptr!(b"auto-fit\0"));
        let fill = eq(first, len, ptr!(b"auto-fill\0"));
        let count = number(first, len);
        let mut v = track(arg, last - arg);
        let mut minimum = 0u64;
        if last > arg + 9 && eq(arg, 7, ptr!(b"minmax(\0")) && byte(last - 1) == 41 {
            let from = skip(arg + 7, last - 1);
            let comma = scan(from, last - 1, 44, 44);
            if comma == last - 1 {
                return;
            }
            minimum = px(from, trim(from, comma) - from);
            let right = skip(comma + 1, last - 1);
            v = track(right, trim(right, last - 1) - right);
            if minimum > 4096 || v != FR + 1 {
                return;
            }
        }
        if fit || fill {
            if minimum > 0 {
                assign(
                    TEMP,
                    TEMPLATE,
                    minimum | if fit { AUTO_FIT } else { AUTO_FILL },
                    priority,
                );
            }
            return;
        }
        if count > 0 && count <= 8 && v < INVALID && assign(TEMP, TEMPLATE, count, priority) {
            let mut j = 0u64;
            while j < count {
                store(TEMP, 16 + j, v);
                j = j + 1;
            }
        }
        return;
    }
    let mut count = 0u64;
    let scratch = CURRENT + STRIDE;
    while p < end && count < 8 {
        let stop = token(p, end);
        let v = track(p, stop - p);
        if v >= INVALID {
            return;
        }
        store(scratch, 16 + count, v);
        count = count + 1;
        p = skip(stop, end);
    }
    if p == end && count > 0 && assign(TEMP, TEMPLATE, count, priority) {
        set(TEMP + 48, get(scratch + 48));
        set(TEMP + 56, get(scratch + 56));
    }
}
fn flex(p: u64, n: u64, priority: bool) {
    let mut grow = 0u64;
    let mut shrink = 1u64;
    let mut basis = AUTO;
    if eq(p, n, ptr!(b"none\0")) {
        shrink = 0;
    } else if eq(p, n, ptr!(b"auto\0")) {
        grow = 1;
    } else if !eq(p, n, ptr!(b"initial\0")) {
        let end = p + n;
        let split = token(p, end);
        grow = number(p, split - p);
        if grow >= INVALID {
            grow = 1;
            basis = size(p, n);
        } else {
            basis = 0;
            let second = skip(split, end);
            if second < end {
                let stop = token(second, end);
                shrink = number(second, stop - second);
                if shrink >= INVALID {
                    shrink = 1;
                    basis = size(second, end - second);
                } else if stop < end {
                    let third = skip(stop, end);
                    basis = size(third, end - third);
                }
            }
        }
    }
    if basis < INVALID {
        assign(TEMP, GROW, grow, priority);
        assign(TEMP, SHRINK, shrink, priority);
        assign(TEMP, BASIS, basis, priority);
    }
}
fn alignment(p: u64, n: u64) -> u64 {
    if eq(p, n, ptr!(b"flex-start\0")) || eq(p, n, ptr!(b"start\0")) {
        1
    } else if eq(p, n, ptr!(b"center\0")) {
        2
    } else if eq(p, n, ptr!(b"flex-end\0")) || eq(p, n, ptr!(b"end\0")) {
        3
    } else if eq(p, n, ptr!(b"space-between\0")) {
        4
    } else if eq(p, n, ptr!(b"space-around\0")) {
        5
    } else if eq(p, n, ptr!(b"space-evenly\0")) {
        6
    } else if eq(p, n, ptr!(b"stretch\0")) {
        0
    } else {
        INVALID
    }
}
pub(super) fn parse(key: u64, n: u64, p: u64, len: u64, priority: bool) {
    if eq(key, n, ptr!(b"gap\0")) || eq(key, n, ptr!(b"grid-gap\0")) {
        pair(p, len, Y_GAP, X_GAP, priority);
    } else if eq(key, n, ptr!(b"padding\0")) {
        spacing(p, p + len, priority, true);
    } else if eq(key, n, ptr!(b"padding-left\0")) || eq(key, n, ptr!(b"padding-right\0")) {
        let v = px(p, len);
        if v <= 256 {
            assign(
                TEMP,
                if n == 12 { PAD_LEFT } else { PAD_RIGHT },
                v,
                priority,
            );
        }
    } else if eq(key, n, ptr!(b"margin\0")) {
        spacing(p, p + len, priority, false);
    } else if eq(key, n, ptr!(b"margin-left\0")) {
        assign(TEMP, MARGIN_LEFT, margin(p, len), priority);
    } else if eq(key, n, ptr!(b"margin-right\0")) {
        assign(TEMP, MARGIN_RIGHT, margin(p, len), priority);
    } else if eq(key, n, ptr!(b"margin-inline\0")) {
        let end = p + len;
        let split = token(p, end);
        let next = skip(split, end);
        let left = margin(p, split - p);
        let right = if next == end {
            left
        } else {
            margin(next, end - next)
        };
        if left < INVALID && right < INVALID {
            assign(TEMP, MARGIN_LEFT, left, priority);
            assign(TEMP, MARGIN_RIGHT, right, priority);
        }
    } else if eq(key, n, ptr!(b"border-radius\0")) {
        assign(TEMP, RADIUS, px(p, len), priority);
    } else if eq(key, n, ptr!(b"row-gap\0")) {
        assign(TEMP, Y_GAP, px(p, len), priority);
    } else if eq(key, n, ptr!(b"column-gap\0")) {
        assign(TEMP, X_GAP, px(p, len), priority);
    } else if eq(key, n, ptr!(b"flex-wrap\0")) {
        if eq(p, len, ptr!(b"wrap\0")) {
            assign(TEMP, WRAP, 1, priority);
        }
        if eq(p, len, ptr!(b"nowrap\0")) {
            assign(TEMP, WRAP, 0, priority);
        }
    } else if eq(key, n, ptr!(b"flex-direction\0")) {
        if eq(p, len, ptr!(b"column\0")) {
            assign(TEMP, AXIS, 1, priority);
        }
        if eq(p, len, ptr!(b"row\0")) {
            assign(TEMP, AXIS, 0, priority);
        }
        if eq(p, len, ptr!(b"row-reverse\0")) {
            assign(TEMP, AXIS, 2, priority);
        }
    } else if eq(key, n, ptr!(b"justify-content\0")) {
        assign(TEMP, JUSTIFY, alignment(p, len), priority);
    } else if eq(key, n, ptr!(b"align-items\0")) {
        let a = alignment(p, len);
        if a < 4 {
            assign(TEMP, ALIGN_ITEMS, a, priority);
        }
    } else if eq(key, n, ptr!(b"width\0")) || eq(key, n, ptr!(b"inline-size\0")) {
        assign(TEMP, WIDTH, size(p, len), priority);
    } else if eq(key, n, ptr!(b"max-width\0")) || eq(key, n, ptr!(b"max-inline-size\0")) {
        let v = if eq(p, len, ptr!(b"none\0")) {
            AUTO
        } else {
            size(p, len)
        };
        assign(TEMP, MAX_W, v, priority);
    } else if eq(key, n, ptr!(b"min-width\0")) || eq(key, n, ptr!(b"min-inline-size\0")) {
        assign(TEMP, MIN_W, size(p, len), priority);
    } else if eq(key, n, ptr!(b"min-height\0")) || eq(key, n, ptr!(b"height\0")) {
        assign(TEMP, MIN_H, px(p, len), priority);
    } else if eq(key, n, ptr!(b"flex-basis\0")) {
        assign(TEMP, BASIS, size(p, len), priority);
    } else if eq(key, n, ptr!(b"flex-grow\0")) {
        assign(TEMP, GROW, number(p, len), priority);
    } else if eq(key, n, ptr!(b"flex-shrink\0")) {
        assign(TEMP, SHRINK, number(p, len), priority);
    } else if eq(key, n, ptr!(b"flex\0")) {
        flex(p, len, priority);
    } else if eq(key, n, ptr!(b"grid-template-columns\0")) {
        tracks(p, len, priority);
    } else if eq(key, n, ptr!(b"grid-column\0")) || eq(key, n, ptr!(b"grid-column-end\0")) {
        if len > 5 && eq(p, 4, ptr!(b"span\0")) && space(byte(p + 4)) {
            let start = skip(p + 4, p + len);
            let count = number(start, p + len - start);
            if count > 0 && count <= 8 {
                assign(TEMP, SPAN, count, priority);
            }
        }
    }
}
