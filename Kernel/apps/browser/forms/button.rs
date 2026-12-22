//! Parse a small, balanced set of formatting elements in a button label.
//! Never consume another form control, link or script as part of a label.
use super::*;

fn kind(p: u64, n: u64) -> u64 {
    if eq(p, n, ptr!(b"span\0")) {
        1
    } else if eq(p, n, ptr!(b"b\0")) {
        2
    } else if eq(p, n, ptr!(b"strong\0")) {
        3
    } else if eq(p, n, ptr!(b"i\0")) {
        4
    } else if eq(p, n, ptr!(b"em\0")) {
        5
    } else if eq(p, n, ptr!(b"small\0")) {
        6
    } else {
        0
    }
}

// The scratch span remains an HTML source span: entities are decoded
// once, together with the other field labels, by plain().
pub(super) fn read(mut p: u64, end: u64, dst: u64) -> u64 {
    let stop = min(end, p + 4096);
    let mut stack = 0u64;
    let mut length = 0u64;
    let mut gap = false;
    while p < stop {
        let c = byte(p);
        p = p + 1;
        if c != 60 {
            if space(c) {
                gap = length > 0;
            } else {
                if gap {
                    if length == 96 {
                        return 0;
                    }
                    put(dst + length, 32);
                    length = length + 1;
                    gap = false;
                }
                if length == 96 {
                    return 0;
                }
                put(dst + length, c);
                length = length + 1;
            }
            continue;
        }
        let close = p < stop && byte(p) == 47;
        if close {
            p = p + 1;
        }
        let tag = p;
        while p < stop && byte(p) != 62 && !space(byte(p)) {
            p = p + 1;
        }
        let n = p - tag;
        let attrs = p;
        let mut delimiter = 0u64;
        while p < stop {
            let b = byte(p);
            if delimiter == 0 && b == 62 {
                break;
            }
            if delimiter == 0 && quote(b) {
                delimiter = b;
            } else if b == delimiter {
                delimiter = 0;
            }
            p = p + 1;
        }
        if p >= stop {
            return 0;
        }
        if close && stack == 0 && eq(tag, n, ptr!(b"button\0")) {
            return (p + 1) | (length << 32);
        }
        let id = kind(tag, n);
        if id == 0 || hidden_attribute(attrs, p) {
            return 0;
        }
        if close {
            if stack & 7 != id {
                return 0;
            }
            stack = stack >> 3;
        } else {
            if stack >> 21 != 0 {
                return 0;
            }
            stack = (stack << 3) | id;
        }
        p = p + 1;
    }
    0
}
