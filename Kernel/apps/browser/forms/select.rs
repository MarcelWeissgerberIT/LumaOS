//! Single-choice fields. Keep only the selected entry and two bounded
//! source offsets in a normal control slot. No script access to values.
use super::*;

fn spaces(mut p: u64, end: u64) -> u64 {
    while p < end && space(byte(p)) {
        p = p + 1;
    }
    p
}

fn closing(p: u64, end: u64, tag: u64) -> u64 {
    if p + 9 <= end && byte(p) == 60 && byte(p + 1) == 47 && eq(p + 2, 6, tag) {
        let q = spaces(p + 8, end);
        if q < end && byte(q) == 62 {
            return q + 1;
        }
    }
    0
}

fn attributes(mut p: u64, end: u64) -> u64 {
    let stop = min(end, p + 2048);
    let mut q = 0u64;
    while p < stop {
        let b = byte(p);
        if q == 0 && b == 62 {
            return p;
        }
        if q == 0 && quote(b) {
            q = b;
        } else if b == q {
            q = 0;
        }
        p = p + 1;
    }
    0
}

// Only option text collapses whitespace. Attribute values keep their
// original spacing. Work in place after decoding character references.
fn collapse(p: u64, n: u64) -> u64 {
    let mut out = 0u64;
    let mut gap = false;
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        if c == 32 {
            gap = out > 0;
        } else {
            if gap {
                put(p + out, 32);
                out = out + 1;
                gap = false;
            }
            put(p + out, c);
            out = out + 1;
        }
        i = i + 1;
    }
    out
}

// Scan only flat option lists. A zero slot is a validation pass.
// The initial selection uses the last selected option, then the first
// enabled entry. Changes use one-based indices among enabled options.
pub(super) fn read(start: u64, limit: u64, r: u64, requested: u64) -> u64 {
    let end = min(limit, start + 32768);
    let mut p = start;
    let mut count = 0u64;
    let mut index = 0u64;
    let mut caption = 0u64;
    let mut value = 0u64;
    let mut total = 0u64;
    let mut from_text = false;
    loop {
        p = spaces(p, end);
        let after = closing(p, end, ptr!(b"select\0"));
        if after != 0 {
            if count == 0 || caption == 0 {
                return 0;
            }
            if r != 0 {
                let text = plain(r + HINT, 96, caption);
                let bytes = plain(r + VALUE, 160, value);
                if text == 0 || text > 96 || bytes > 160 {
                    return 0;
                }
                let visible = collapse(r + HINT, text);
                if visible == 0 {
                    return 0;
                }
                set(r + LABEL_LEN, visible);
                set(
                    r + LENGTH,
                    if from_text {
                        collapse(r + VALUE, bytes)
                    } else {
                        bytes
                    },
                );
                set(r + CHECK, index);
                set(r + MAX_LEN, count);
                set(r + HIDDEN_SPAN, start | (after << 32));
            }
            return after;
        }
        if total == 256
            || p + 8 > end
            || byte(p) != 60
            || !eq(p + 1, 6, ptr!(b"option\0"))
            || (!space(byte(p + 7)) && byte(p + 7) != 62)
        {
            return 0;
        }
        total = total + 1;
        let a = p + 7;
        let b = attributes(a, end);
        if b == 0 {
            return 0;
        }
        p = spaces(b + 1, end);
        let left = p;
        while p < end && byte(p) != 60 {
            p = p + 1;
        }
        let mut right = p;
        while right > left && space(byte(right - 1)) {
            right = right - 1;
        }
        let next = closing(p, end, ptr!(b"option\0"));
        if next != 0 {
            p = next;
        }
        let selected = attribute(a, b, ptr!(b"selected\0")) != 0;
        let label = attribute(a, b, ptr!(b"label\0"));
        let field = attribute(a, b, ptr!(b"value\0"));
        let content = left | ((right - left) << 32);
        let text = if label >> 32 == 0 { content } else { label };
        let data = if field == 0 { content } else { field };
        let disabled = attribute(a, b, ptr!(b"disabled\0")) != 0;
        if disabled || hidden_attribute(a, b) {
            // A disabled, empty first option may be a prompt. Preserve it
            // until the user chooses. Never substitute a different account.
            if selected {
                if !disabled
                    || total != 1
                    || field == 0
                    || field >> 32 != 0
                    || text >> 32 == 0
                    || text >> 32 > 96
                {
                    return 0;
                }
                if requested == 0 {
                    caption = text;
                    value = field;
                }
            }
            continue;
        }
        count = count + 1;
        if text >> 32 == 0 || text >> 32 > 96 || data >> 32 > 160 {
            return 0;
        }
        if count == requested || (requested == 0 && (caption == 0 || selected)) {
            index = count;
            caption = text;
            value = data;
            from_text = field == 0;
        }
    }
}

pub(super) fn step(r: u64, back: bool) {
    let i = get(r + CHECK);
    let count = get(r + MAX_LEN);
    let next = if back {
        if i <= 1 {
            count
        } else {
            i - 1
        }
    } else if i == count {
        1
    } else {
        i + 1
    };
    let span = get(r + HIDDEN_SPAN);
    if read(points(span), span >> 32, r, next) == 0 {
        set(r + KIND, BLOCKED);
    }
}
