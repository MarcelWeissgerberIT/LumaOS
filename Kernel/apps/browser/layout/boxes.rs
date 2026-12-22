//! Resolve widths after collecting the direct children, then size the
//! rows after measuring their wrapped text. All coordinates are pixels.
use super::*;

fn max(a: u64, b: u64) -> u64 {
    if a > b {
        a
    } else {
        b
    }
}
pub(super) fn pad(card: u64) -> u64 {
    min(value(card, PAD_X, 0), (get(card + W) - 32) >> 1)
}
fn dimension(raw: u64, total: u64, default: u64) -> u64 {
    if raw == AUTO {
        default
    } else {
        super::dimension(raw, total)
    }
}
fn minimum(card: u64, w: u64) -> u64 {
    min(w, max(48, minimum_width(card, w)))
}
fn preferred(card: u64, w: u64) -> u64 {
    let auto = get(card + NATURAL) + value(card, PAD_X, 0) * 2;
    let width = dimension(value(card, WIDTH, AUTO), w, auto);
    let basis = dimension(value(card, BASIS, AUTO), w, width);
    if basis == 0 && value(card, GROW, 0) > 0 {
        return 0;
    }
    let limit = dimension(value(card, MAX_W, AUTO), w, w);
    min(w, max(minimum(card, w), min(basis, limit)))
}
fn offset(justify: u64, space: u64, i: u64, n: u64) -> u64 {
    match justify {
        2 => space >> 1,
        3 => space,
        4 => {
            if n > 1 {
                div(space * i, n - 1)
            } else {
                0
            }
        }
        5 => div(space * (2 * i + 1), n * 2),
        6 => div(space * (i + 1), n + 1),
        _ => 0,
    }
}
// Distribute surplus by flex-grow, deficits by scaled flex-shrink while
// respecting a minimum text width. Refused lines use the block renderer.
fn flex_line(parent: u64, first: u64, end: u64, row: u64, x: u64, w: u64, gap: u64) -> bool {
    let mut grow = 0u64;
    let mut used = 0u64;
    let mut c = first;
    while c < end {
        let basis = preferred(c, w);
        set(c + W, basis);
        used = used + basis + if c == first { 0 } else { gap };
        grow = grow + value(c, GROW, 0);
        c = c + STRIDE;
    }
    let count = (end - first) >> 7;
    // Each iteration finishes the line or freezes at least one minimum.
    let mut attempts = 0u64;
    while used > w && attempts < count {
        let mut shrink = 0u64;
        c = first;
        while c < end {
            if get(c + W) > minimum(c, w) {
                shrink = shrink + value(c, SHRINK, 1) * get(c + W);
            }
            c = c + STRIDE;
        }
        if shrink == 0 {
            return false;
        }
        c = first;
        while c < end && shrink > 0 && used > w {
            let size = get(c + W);
            let low = minimum(c, w);
            if size > low {
                let weight = value(c, SHRINK, 1) * size;
                let cut = min(size - low, div((used - w) * weight, shrink));
                set(c + W, size - cut);
                used = used - cut;
                shrink = shrink - weight;
            }
            c = c + STRIDE;
        }
        attempts = attempts + 1;
    }
    if used > w {
        return false;
    }
    let mut free = w - used;
    let extra = if grow == 0 { free } else { 0 };
    let mut left = 0u64;
    let justify = value(parent, JUSTIFY, 0);
    let reverse = value(parent, AXIS, 0) == 2;
    c = first;
    while c < end {
        let weight = value(c, GROW, 0);
        let add = if grow > 0 {
            div(free * weight, grow)
        } else {
            0
        };
        free = free - add;
        grow = grow - weight;
        let size = get(c + W) + add;
        if size < minimum(c, w) {
            return false;
        }
        let pos = left + offset(justify, extra, (c - first) >> 7, count);
        set(c + X, x + if reverse { w - pos - size } else { pos });
        set(c + W, size);
        set(c + ROW, row);
        left = left + size + gap;
        c = c + STRIDE;
    }
    true
}
fn flex(parent: u64, end: u64, x: u64, w: u64) -> bool {
    let gap = value(parent, X_GAP, 0);
    let column = value(parent, AXIS, 0) == 1;
    let wrap = value(parent, WRAP, 0) != 0;
    let mut row = 0u64;
    let mut first = parent + STRIDE;
    while first < end {
        if column {
            let width = dimension(value(first, WIDTH, AUTO), w, w);
            let limit = dimension(value(first, MAX_W, AUTO), w, w);
            let size = min(w, max(minimum(first, w), min(width, limit)));
            set(
                first + X,
                x + offset(value(parent, ALIGN_ITEMS, 0), w - size, 0, 1),
            );
            set(first + W, size);
            set(first + ROW, row);
            first = first + STRIDE;
        } else {
            let mut last = first;
            let mut used = 0u64;
            while last < end {
                let size = max(minimum(last, w), preferred(last, w));
                if wrap && last != first && used + size > w {
                    break;
                }
                used = used + size + gap;
                last = last + STRIDE;
            }
            if !flex_line(parent, first, last, row, x, w, gap) {
                return false;
            }
            first = last;
        }
        row = row + 1;
    }
    true
}
fn grid(parent: u64, end: u64, x: u64, w: u64) -> bool {
    let gap = value(parent, X_GAP, 0);
    let spec = value(parent, TEMPLATE, 0);
    let auto = spec & (AUTO_FIT | AUTO_FILL) != 0;
    let mut columns = if auto {
        let n = max(1, min(8, div(w + gap, (spec & 8191) + gap)));
        if spec & AUTO_FIT != 0 {
            min(n, get(parent + CHILDREN))
        } else {
            n
        }
    } else {
        max(1, spec)
    };
    // Small windows collapse dense templates before a glyph could extend
    // into the next column. Very narrow layouts use equal tracks.
    columns = min(columns, max(1, div(w + gap, 48 + gap)));
    let usable = w - (columns - 1) * gap;
    let mut fixed = 0u64;
    let mut weight = 0u64;
    let mut i = 0u64;
    let equal = auto || spec == 0 || spec != columns;
    while i < columns {
        let track = if equal { FR | 1 } else { read(parent, 16 + i) };
        if track & FR != 0 {
            weight = weight + (track & 32767);
        } else {
            fixed = fixed + track;
        }
        i = i + 1;
    }
    let shrink = fixed + weight * 48 > usable;
    let mut free = if shrink { usable } else { usable - fixed };
    let slack = if weight == 0 && !shrink { free } else { 0 };
    let mut left = x;
    let justify = value(parent, JUSTIFY, 0);
    // Eight temporary (x,width) pairs, immediately consumed below.
    i = 0;
    while i < columns {
        let track = if equal { FR | 1 } else { read(parent, 16 + i) };
        let mut size = track;
        if shrink {
            size = div(free, columns - i);
            free = free - size;
        } else if track & FR != 0 {
            size = div(free * (track & 32767), weight);
            weight = weight - (track & 32767);
            free = free - size;
        }
        if size < 32 {
            return false;
        }
        set(TRACKS + i * 16, left + offset(justify, slack, i, columns));
        set(TRACKS + i * 16 + 8, size);
        left = left + size + gap;
        i = i + 1;
    }
    let mut col = 0u64;
    let mut row = 0u64;
    let mut c = parent + STRIDE;
    while c < end {
        let span = min(columns, value(c, SPAN, 1));
        if col + span > columns {
            col = 0;
            row = row + 1;
        }
        let start = get(TRACKS + col * 16);
        let last = TRACKS + (col + span - 1) * 16;
        set(c + X, start);
        set(c + W, get(last) + get(last + 8) - start);
        set(c + ROW, row);
        col = col + span;
        c = c + STRIDE;
    }
    true
}
pub(super) fn horizontal(parent: u64, left: u64, available: u64) -> bool {
    let end = parent + STRIDE * (get(parent + CHILDREN) + 1);
    let bounds = column(parent, available);
    let width = bounds.width;
    let left = left + bounds.offset;
    if width < 48 || end == parent + STRIDE {
        return false;
    }
    let inset = min(value(parent, PAD_X, 0), (width - 48) >> 1);
    let x = left + inset;
    let w = width - 2 * inset;
    set(parent + X, left);
    set(parent + W, width);
    if get(parent + DISPLAY) == css::GRID {
        grid(parent, end, x, w)
    } else {
        flex(parent, end, x, w)
    }
}
pub(super) fn measured(card: u64, lines: u64) {
    let content = max(1, lines) * STEP + 2 * value(card, PAD_Y, 0);
    set(card + H, max(content, value(card, MIN_H, 0)));
}
pub(super) fn vertical(parent: u64) {
    let end = parent + STRIDE * (get(parent + CHILDREN) + 1);
    let align = if get(parent + DISPLAY) == css::FLEX && value(parent, AXIS, 0) == 1 {
        0
    } else {
        value(parent, ALIGN_ITEMS, 0)
    };
    let mut y = value(parent, PAD_Y, 0);
    let mut first = parent + STRIDE;
    while first < end {
        if first != parent + STRIDE {
            y = y + value(parent, Y_GAP, 0);
        }
        let mut last = first;
        let mut h = 0u64;
        while last < end && get(last + ROW) == get(first + ROW) {
            h = max(h, get(last + H));
            last = last + STRIDE;
        }
        while first < last {
            let height = get(first + H);
            let extra = h - height;
            set(first + Y, y + offset(align, extra, 0, 1));
            if align == 0 {
                set(first + H, h);
            }
            first = first + STRIDE;
        }
        first = last;
        y = y + h;
    }
    set(parent + H, y + value(parent, PAD_Y, 0));
}
