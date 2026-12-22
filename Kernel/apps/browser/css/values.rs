//! Parse declarations once per rule. Masks are disjoint per property.
use super::*;

const INVALID: u64 = RGB + 1;
const COLORS: u64 = CACHE + 1536;

fn hex(p: u64, n: u64) -> u64 {
    let short = n == 4 || n == 5;
    if !short && n != 7 && n != 9 {
        return INVALID;
    }
    let mut i = 1u64;
    let mut sum = 0u64;
    while i < n {
        let c = lower(byte(p + i));
        let x = if c >= 48 && c <= 57 {
            c - 48
        } else if c >= 97 && c <= 102 {
            c - 87
        } else {
            return INVALID;
        };
        sum = if short {
            sum * 256 + x * 17
        } else {
            sum * 16 + x
        };
        i = i + 1;
    }
    if n == 5 || n == 9 {
        if sum & 255 != 255 {
            return INVALID;
        }
        sum = sum >> 8;
    }
    sum
}
// Integer channels or percentages. Accept only fully opaque alpha, since
// this renderer paints solid text lines, without a compositing surface.
fn channels(mut p: u64, end: u64) -> u64 {
    let mut sum = 0u64;
    let mut i = 0u64;
    let mut comma = false;
    while i < 3 {
        p = skip(p, end);
        let start = p;
        let mut v = 0u64;
        while p < end && byte(p) >= 48 && byte(p) <= 57 {
            v = v * 10 + byte(p) - 48;
            if v > 255 {
                return INVALID;
            }
            p = p + 1;
        }
        if p == start {
            return INVALID;
        }
        if p < end && byte(p) == 37 {
            if v > 100 {
                return INVALID;
            }
            v = div(v * 255 + 50, 100);
            p = p + 1;
        }
        sum = sum * 256 + v;
        let last = p;
        p = skip(p, end);
        if i == 0 {
            comma = p < end && byte(p) == 44;
        }
        if i < 2 {
            if comma {
                if p >= end || byte(p) != 44 {
                    return INVALID;
                }
                p = p + 1;
            } else if p == last {
                return INVALID;
            }
        }
        i = i + 1;
    }
    if p == end {
        return sum;
    }
    if byte(p) != if comma { 44u64 } else { 47u64 } {
        return INVALID;
    }
    p = skip(p + 1, end);
    let n = trim(p, end) - p;
    if eq(p, n, ptr!(b"1\0")) || eq(p, n, ptr!(b"1.0\0")) || eq(p, n, ptr!(b"100%\0")) {
        sum
    } else {
        INVALID
    }
}
fn color(p: u64, n: u64) -> u64 {
    if n == 0 {
        return INVALID;
    }
    if byte(p) == 35 {
        return hex(p, n);
    }
    if n >= 5 && byte(p + n - 1) == 41 {
        if eq(p, 4, ptr!(b"rgb(\0")) {
            return channels(p + 4, p + n - 1);
        }
        if eq(p, 5, ptr!(b"rgba(\0")) {
            return channels(p + 5, p + n - 1);
        }
    }
    if eq(p, n, ptr!(b"black\0")) {
        0
    } else if eq(p, n, ptr!(b"white\0")) {
        RGB
    } else if eq(p, n, ptr!(b"red\0")) {
        0xff0000
    } else if eq(p, n, ptr!(b"blue\0")) {
        0x0000ff
    } else if eq(p, n, ptr!(b"green\0")) {
        0x008000
    } else if eq(p, n, ptr!(b"yellow\0")) {
        0xffff00
    } else if eq(p, n, ptr!(b"teal\0")) {
        0x008080
    } else if eq(p, n, ptr!(b"navy\0")) {
        0x000080
    } else if eq(p, n, ptr!(b"orange\0")) {
        0xffa500
    } else if eq(p, n, ptr!(b"purple\0")) {
        0x800080
    } else if eq(p, n, ptr!(b"gray\0")) || eq(p, n, ptr!(b"grey\0")) {
        0x808080
    } else if eq(p, n, ptr!(b"silver\0")) {
        0xc0c0c0
    } else if eq(p, n, ptr!(b"maroon\0")) {
        0x800000
    } else if eq(p, n, ptr!(b"olive\0")) {
        0x808000
    } else if eq(p, n, ptr!(b"lime\0")) {
        0x00ff00
    } else if eq(p, n, ptr!(b"aqua\0")) || eq(p, n, ptr!(b"cyan\0")) {
        0x00ffff
    } else if eq(p, n, ptr!(b"fuchsia\0")) || eq(p, n, ptr!(b"magenta\0")) {
        0xff00ff
    } else if eq(p, n, ptr!(b"rebeccapurple\0")) {
        0x663399
    } else {
        INVALID
    }
}
// Up to 16 direct, case-sensitive :root color bindings, in source order.
// No indirection or token substitution into selectors, URLs or functions.
fn lookup(ui: &App, key: u64, n: u64) -> u64 {
    let mut i = 0u64;
    while i < get(ui.d + CACHE + 8) {
        let at = ui.d + COLORS + i * 32;
        if get(at + 8) == n && same(key, get(at), n, false) {
            return at;
        }
        i = i + 1;
    }
    0
}
fn define(ui: &App, key: u64, n: u64, value: u64, priority: bool) {
    if value > RGB || n > 64 {
        return;
    }
    let mut at = lookup(ui, key, n);
    if at == 0 {
        let count = get(ui.d + CACHE + 8);
        if count >= 16 {
            return;
        }
        at = ui.d + COLORS + count * 32;
        set(ui.d + CACHE + 8, count + 1);
        set(at, key);
        set(at + 8, n);
    } else if !priority && get(at + 24) != 0 {
        return;
    }
    set(at + 16, value);
    set(at + 24, priority as u64);
}
fn resolve(ui: &App, p: u64, n: u64) -> u64 {
    if n < 8 || !eq(p, 4, ptr!(b"var(\0")) || byte(p + n - 1) != 41 {
        return color(p, n);
    }
    let end = p + n - 1;
    let key = skip(p + 4, end);
    let comma = scan(key, end, 44, 44);
    let size = trim(key, comma) - key;
    if size < 3 || byte(key) != 45 || byte(key + 1) != 45 {
        return INVALID;
    }
    let at = lookup(ui, key, size);
    if at != 0 {
        return get(at + 16);
    }
    if comma == end {
        return INVALID;
    }
    let start = skip(comma + 1, end);
    color(start, trim(start, end) - start)
}
fn weight(p: u64, n: u64) -> u64 {
    if eq(p, n, ptr!(b"normal\0")) || eq(p, n, ptr!(b"lighter\0")) {
        return 0;
    }
    if eq(p, n, ptr!(b"bold\0")) || eq(p, n, ptr!(b"bolder\0")) {
        return BOLD;
    }
    if n == 3 && byte(p) >= 49 && byte(p) <= 57 && byte(p + 1) == 48 && byte(p + 2) == 48 {
        return if byte(p) >= 54 { BOLD } else { 0 };
    }
    ALL
}
pub(super) fn properties(ui: &App, dst: u64, mut p: u64, end: u64, root: bool) {
    geometry::clear(geometry::TEMP);
    let mut mask = 0u64;
    let mut result = 0u64;
    let mut important = 0u64;
    while p < end {
        let key = trivia(p, end);
        p = scan(key, end, 58, 59);
        if p >= end || byte(p) != 58 {
            p = p + 1;
            continue;
        }
        let n = tail(key, p) - key;
        let start = trivia(p + 1, end);
        let stop = scan(start, end, 59, 59);
        p = stop + 1;
        let bang = scan(start, stop, 33, 33);
        let priority = bang < stop;
        if priority {
            let suffix = trivia(bang + 1, stop);
            if !eq(suffix, tail(suffix, stop) - suffix, ptr!(b"important\0")) {
                continue;
            }
        }
        let m = tail(start, bang) - start;
        if m == 0 {
            continue;
        }
        let mut bits = 0u64;
        let mut val = 0u64;
        if root && n >= 3 && byte(key) == 45 && byte(key + 1) == 45 {
            define(ui, key, n, color(start, m), priority);
            continue;
        }
        if eq(key, n, ptr!(b"color\0")) {
            let c = resolve(ui, start, m);
            if c <= RGB {
                bits = FG | RGB;
                val = FG | c;
            }
        } else if eq(key, n, ptr!(b"background-color\0")) || eq(key, n, ptr!(b"background\0")) {
            let c = resolve(ui, start, m);
            if c <= RGB {
                bits = BG | (RGB << 24);
                val = BG | (c << 24);
            }
        } else if eq(key, n, ptr!(b"text-align\0")) {
            if eq(start, m, ptr!(b"center\0")) {
                bits = ALIGN;
                val = CENTER;
            } else if eq(start, m, ptr!(b"right\0")) || eq(start, m, ptr!(b"end\0")) {
                bits = ALIGN;
                val = RIGHT;
            } else if eq(start, m, ptr!(b"left\0")) || eq(start, m, ptr!(b"start\0")) {
                bits = ALIGN;
            }
        } else if eq(key, n, ptr!(b"text-decoration\0"))
            || eq(key, n, ptr!(b"text-decoration-line\0"))
        {
            if eq(start, m, ptr!(b"underline\0")) {
                bits = UNDER;
                val = UNDER;
            } else if eq(start, m, ptr!(b"none\0")) {
                bits = UNDER;
            }
        } else if eq(key, n, ptr!(b"font-weight\0")) {
            let v = weight(start, m);
            if v != ALL {
                bits = BOLD;
                val = v;
            }
        } else if eq(key, n, ptr!(b"white-space\0")) {
            if eq(start, m, ptr!(b"pre\0")) || eq(start, m, ptr!(b"pre-wrap\0")) {
                bits = PRE;
                val = PRE;
            } else if eq(start, m, ptr!(b"normal\0")) {
                bits = PRE;
            }
        } else if eq(key, n, ptr!(b"display\0")) {
            if eq(start, m, ptr!(b"none\0")) {
                bits = HIDDEN | DISPLAY;
                val = HIDDEN;
            } else if eq(start, m, ptr!(b"block\0"))
                || eq(start, m, ptr!(b"inline\0"))
                || eq(start, m, ptr!(b"inline-block\0"))
            {
                bits = HIDDEN | DISPLAY;
            } else if eq(start, m, ptr!(b"flex\0")) || eq(start, m, ptr!(b"inline-flex\0")) {
                bits = HIDDEN | DISPLAY;
                val = FLEX;
            } else if eq(start, m, ptr!(b"grid\0")) || eq(start, m, ptr!(b"inline-grid\0")) {
                bits = HIDDEN | DISPLAY;
                val = GRID;
            }
        } else {
            geometry::parse(key, n, start, m, priority);
        }
        if !priority && bits & important != 0 {
            continue;
        }
        if priority {
            important = important | bits;
        }
        mask = mask | bits;
        result = merge(result, bits, val);
    }
    set(dst, mask);
    set(dst + 8, result);
    set(dst + 16, important);
}
