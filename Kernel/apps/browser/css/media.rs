//! Evaluate each media list against the actual tab viewport. A matched
//! branch contributes its declarations in place, including :root rules.
use super::*;

// Thousandths of a CSS pixel. Keep fractional breakpoints precise even
// though final box dimensions are rounded to whole drawing pixels.
pub(super) fn length(mut p: u64, end: u64) -> u64 {
    let first = p;
    let mut value = 0u64;
    while p < end && byte(p) >= 48 && byte(p) <= 57 {
        value = value * 10 + byte(p) - 48;
        if value > 1000000 {
            return ALL;
        }
        p = p + 1;
    }
    value = value * 1000;
    if p < end && byte(p) == 46 {
        p = p + 1;
        let frac = p;
        let mut scale = 100u64;
        while p < end && byte(p) >= 48 && byte(p) <= 57 && scale > 0 {
            value = value + (byte(p) - 48) * scale;
            scale = div(scale, 10);
            p = p + 1;
        }
        if p == frac {
            return ALL;
        }
    }
    if p == first {
        return ALL;
    }
    let n = end - p;
    if (value == 0 && n == 0) || eq(p, n, ptr!(b"px\0")) {
        value
    } else if eq(p, n, ptr!(b"em\0")) || eq(p, n, ptr!(b"rem\0")) {
        value * 16
    } else {
        ALL
    }
}
fn axis(ui: &App, p: u64, n: u64) -> u64 {
    if eq(p, n, ptr!(b"width\0")) {
        ui.w * 1000
    } else if eq(p, n, ptr!(b"height\0")) {
        ui.h * 1000
    } else {
        ALL
    }
}
fn compare(left: u64, op: u64, equal: bool, right: u64) -> bool {
    left != ALL
        && right != ALL
        && ((equal && left == right) || (op == 60 && left < right) || (op == 62 && left > right))
}
fn feature(ui: &App, mut p: u64, end: u64) -> bool {
    let mut lhs = ALL;
    let mut previous = 0u64;
    let mut first_is_size = false;
    let mut inclusive = false;
    loop {
        let start = p;
        while p < end && !(byte(p) >= 60 && byte(p) <= 62) && byte(p) != 58 {
            p = p + 1;
        }
        let stop = tail(start, p);
        if stop == start {
            return false;
        }
        if p < end && byte(p) == 58 && previous == 0 {
            let from = trivia(p + 1, end);
            if eq(start, stop - start, ptr!(b"orientation\0")) {
                return if ui.w > ui.h {
                    eq(from, end - from, ptr!(b"landscape\0"))
                } else {
                    eq(from, end - from, ptr!(b"portrait\0"))
                };
            }
            let low = start + 4 < stop && eq(start, 4, ptr!(b"min-\0"));
            let high = start + 4 < stop && eq(start, 4, ptr!(b"max-\0"));
            let key = if low || high { start + 4 } else { start };
            let dim = axis(ui, key, stop - key);
            let value = length(from, end);
            return compare(
                dim,
                if low {
                    62
                } else if high {
                    60
                } else {
                    61
                },
                true,
                value,
            );
        }
        let dim = axis(ui, start, stop - start);
        let value = if dim == ALL { length(start, stop) } else { dim };
        if previous == 0 {
            first_is_size = dim == ALL;
        } else {
            if (first_is_size && dim == ALL)
                || (!first_is_size && dim != ALL)
                || !compare(lhs, previous, inclusive, value)
            {
                return false;
            }
            if p == end {
                return true;
            }
            // Only size < axis < size and its reverse may be chained.
            if dim == ALL || previous == 61 || byte(p) != previous {
                return false;
            }
            first_is_size = false;
        }
        if p == end || byte(p) == 58 {
            return false;
        }
        lhs = value;
        previous = byte(p);
        p = p + 1;
        inclusive = previous == 61;
        if !inclusive && p < end && byte(p) == 61 {
            inclusive = true;
            p = p + 1;
        }
        p = trivia(p, end);
    }
}
fn query(ui: &App, mut p: u64, end: u64) -> bool {
    let mut first = true;
    if p < end && byte(p) != 40 {
        if p + 4 < end && eq(p, 4, ptr!(b"only\0")) && space(byte(p + 4)) {
            p = trivia(p + 4, end);
        }
        let stop = selectors::name(p, end);
        if !eq(p, stop - p, ptr!(b"screen\0")) && !eq(p, stop - p, ptr!(b"all\0")) {
            return false;
        }
        p = trivia(stop, end);
        first = false;
    }
    while p < end {
        if !first {
            if p + 3 >= end || !eq(p, 3, ptr!(b"and\0")) {
                return false;
            }
            p = trivia(p + 3, end);
        }
        if p >= end || byte(p) != 40 {
            return false;
        }
        let start = trivia(p + 1, end);
        let close = scan(start, end, 41, 41);
        if close == end || !feature(ui, start, tail(start, close)) {
            return false;
        }
        first = false;
        p = trivia(close + 1, end);
    }
    !first
}
pub(super) fn matches(ui: &App, mut p: u64, end: u64) -> bool {
    set(ui.d + VIEWPORT, dimensions(ui));
    while p < end {
        let from = trivia(p, end);
        let stop = scan(from, end, 44, 44);
        if query(ui, from, stop) {
            return true;
        }
        p = stop + 1;
    }
    false
}
