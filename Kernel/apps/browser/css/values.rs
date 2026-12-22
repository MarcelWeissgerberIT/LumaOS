//! Parse declarations once per rule. Masks are disjoint per property.
use super::*;

const INVALID: u64 = ALL;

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
        let alpha = (sum & 255) * 200;
        sum = (sum >> 8) | ((SCALE - alpha) << 24);
    }
    sum
}

// Fixed-point CSS components. Six fractional digits fit even when a
// 1,000,000-radian hue is converted to millionths of a degree.
const UNIT: u64 = 1000000;
const PERCENT: u64 = 100 * UNIT;
const TURN: u64 = 360 * UNIT;
const SECTOR: u64 = 60 * UNIT;

fn number(p: &mut u64, end: u64) -> u64 {
    let mut i = *p;
    let mut value = 0u64;
    while i < end && byte(i) >= 48 && byte(i) <= 57 {
        value = value * 10 + byte(i) - 48;
        if value > 1000000 {
            return INVALID;
        }
        i = i + 1;
    }
    value = value * UNIT;
    if i < end && byte(i) == 46 {
        i = i + 1;
        let fraction = i;
        let mut scale = UNIT;
        while i < end && byte(i) >= 48 && byte(i) <= 57 {
            scale = div(scale, 10);
            if scale == 0 {
                return INVALID;
            }
            value = value + (byte(i) - 48) * scale;
            i = i + 1;
        }
        if fraction == i {
            return INVALID;
        }
    }
    if i == *p {
        return INVALID;
    }
    *p = i;
    value
}
fn angle(p: &mut u64, end: u64, mut v: u64, negative: bool) -> u64 {
    let start = *p;
    let stop = selectors::name(start, end);
    let len = stop - start;
    if eq(start, len, ptr!(b"turn\0")) {
        v = v * 360;
    } else if eq(start, len, ptr!(b"grad\0")) {
        v = div(v * 9 + 5, 10);
    } else if eq(start, len, ptr!(b"rad\0")) {
        // Split before multiplying by 180/pi to retain precision on large angles.
        let whole = div(v, UNIT);
        let fraction = v - whole * UNIT;
        v = div(
            whole * 57295779513 + div(fraction * 57295779513, UNIT) + 500,
            1000,
        );
    } else if len != 0 && !eq(start, len, ptr!(b"deg\0")) {
        return INVALID;
    }
    *p = stop;
    v = v - div(v, TURN) * TURN;
    if negative && v != 0 {
        TURN - v
    } else {
        v
    }
}
fn scaled(v: u64, limit: u64, range: u64) -> u64 {
    div(min(v, limit) * range + (limit >> 1), limit)
}
// HSL maps to six sectors of the sRGB cube. At each sector one channel
// follows the ramp between the darkest and lightest component.
fn hsl(h: u64, s: u64, l: u64) -> u64 {
    let half = div(min(l, PERCENT - l) * s + (PERCENT >> 1), PERCENT);
    let sector = div(h, SECTOR);
    let mut phase = h - sector * SECTOR;
    if sector & 1 != 0 {
        phase = SECTOR - phase;
    }
    let low = scaled(l - half, PERCENT, 255);
    let high = scaled(l + half, PERCENT, 255);
    let ramp = scaled(
        (l - half) * SECTOR + 2 * half * phase,
        PERCENT * SECTOR,
        255,
    );
    match sector {
        0 => (high << 16) | (ramp << 8) | low,
        1 => (ramp << 16) | (high << 8) | low,
        2 => (low << 16) | (high << 8) | ramp,
        3 => (low << 16) | (ramp << 8) | high,
        4 => (ramp << 16) | (low << 8) | high,
        _ => (high << 16) | (low << 8) | ramp,
    }
}
// A custom property may provide the channel list. Keep the optional
// alpha suffix in its own span instead of copying or expanding tokens.
fn channels(ui: &App, start: u64, stop: u64, polar: bool) -> u64 {
    let mut p = trivia(start, stop);
    let mut end = stop;
    let mut suffix = stop;
    if p + 4 <= end && eq(p, 4, ptr!(b"var(\0")) {
        let close = scan(p + 4, end, 41, 41);
        if close == end {
            return INVALID;
        }
        let span = variables::resolve(ui, p, close + 1 - p);
        suffix = trivia(close + 1, end);
        p = span.p;
        end = p + span.n;
    }
    let mut i = 0u64;
    let mut comma = false;
    let mut percentages = false;
    let mut first = 0u64;
    let mut second = 0u64;
    let mut rgb = 0u64;
    loop {
        p = trivia(p, end);
        if p == end {
            return INVALID;
        }
        let none = p + 4 <= end && eq(p, 4, ptr!(b"none\0"));
        let negative = byte(p) == 45;
        let mut value = 0u64;
        if none {
            p = p + 4;
        } else {
            if negative || byte(p) == 43 {
                p = p + 1;
            }
            value = number(&mut p, end);
            if value == INVALID {
                return INVALID;
            }
        }
        let pct = !none && p < end && byte(p) == 37;
        if polar && i == 0 {
            if !none {
                value = angle(&mut p, end, value, negative);
                if value == INVALID {
                    return INVALID;
                }
            }
        } else {
            if negative {
                value = 0;
            }
            if pct {
                p = p + 1;
            }
            if i == 3 {
                value = scaled(value, if pct { PERCENT } else { UNIT }, SCALE);
            } else if polar {
                if comma && !pct {
                    return INVALID;
                }
                value = min(value, PERCENT);
            } else {
                if comma && ((pct && !percentages) || (!pct && percentages)) {
                    return INVALID;
                }
                value = scaled(value, if pct { PERCENT } else { 255 * UNIT }, 255);
            }
        }
        let last = p;
        p = trivia(p, end);
        if i == 0 {
            comma = p < end && byte(p) == 44;
            percentages = pct;
            first = value;
        } else if i == 1 {
            second = value;
        } else if i == 2 {
            rgb = if polar {
                hsl(first, second, value)
            } else {
                (first << 16) | (second << 8) | value
            };
        }
        if comma && none {
            return INVALID;
        }
        if p == end && suffix < stop {
            if i != 2 {
                return INVALID;
            }
            p = suffix;
            end = stop;
            suffix = stop;
        }
        if p == end {
            return match i {
                2 => rgb,
                3 => rgb | ((SCALE - value) << 24),
                _ => INVALID,
            };
        }
        if i == 3 {
            return INVALID;
        }
        if comma || i == 2 {
            if byte(p) != if comma { 44u64 } else { 47u64 } {
                return INVALID;
            }
            p = p + 1;
        } else if p == last {
            return INVALID;
        }
        i = i + 1;
    }
}

pub(super) fn function(p: u64, n: u64) -> u64 {
    if n < 5 || byte(p + n - 1) != 41 {
        return 0;
    }
    if eq(p, 4, ptr!(b"rgb(\0")) || eq(p, 4, ptr!(b"hsl(\0")) {
        4
    } else if eq(p, 5, ptr!(b"rgba(\0")) || eq(p, 5, ptr!(b"hsla(\0")) {
        5
    } else {
        0
    }
}
fn color(ui: &App, p: u64, n: u64) -> u64 {
    if n == 0 {
        return INVALID;
    }
    if byte(p) == 35 {
        return hex(p, n);
    }
    let offset = function(p, n);
    if offset != 0 {
        return channels(ui, p + offset, p + n - 1, lower(byte(p)) == 104);
    }
    if eq(p, n, ptr!(b"transparent\0")) {
        return SCALE << 24;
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
// Parent-relative values share the usual per-property priority and
// source-order rules. Resolve this mask only after matching an element.
pub(super) fn properties(ui: &App, dst: u64, mut p: u64, end: u64, root: bool) -> u64 {
    let mut parents = 0u64;
    let mut fades = 0u64;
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
        let mut fade = 0u64;
        if root {
            variables::define(ui, key, n, start, m, priority);
            continue;
        }
        if n >= 2 && byte(key) == 45 && byte(key + 1) == 45 {
            continue;
        }
        let value = variables::resolve(ui, start, m);
        let start = value.p;
        let m = value.n;
        if m == 0 {
            continue;
        }
        let inherit = eq(start, m, ptr!(b"inherit\0"));
        let mut parent = inherit || eq(start, m, ptr!(b"unset\0"));
        let reset = parent || eq(start, m, ptr!(b"initial\0"));
        if eq(key, n, ptr!(b"color\0")) {
            let c = color(ui, start, m);
            if reset || eq(start, m, ptr!(b"currentcolor\0")) {
                bits = FG | RGB;
                parent = !reset || parent;
            } else if c != INVALID {
                bits = FG | RGB;
                val = FG | (c & RGB);
                fade = c >> 24;
            }
        } else if eq(key, n, ptr!(b"background-color\0")) || eq(key, n, ptr!(b"background\0")) {
            let c = color(ui, start, m);
            if reset {
                bits = BG | (RGB << 24);
                parent = inherit;
                fade = SCALE;
            } else if c != INVALID {
                bits = BG | (RGB << 24);
                val = BG | ((c & RGB) << 24);
                fade = c >> 24;
            }
        } else if eq(key, n, ptr!(b"text-align\0")) {
            if eq(start, m, ptr!(b"center\0")) {
                bits = ALIGN;
                val = CENTER;
            } else if eq(start, m, ptr!(b"right\0")) || eq(start, m, ptr!(b"end\0")) {
                bits = ALIGN;
                val = RIGHT;
            } else if reset || eq(start, m, ptr!(b"left\0")) || eq(start, m, ptr!(b"start\0")) {
                bits = ALIGN;
            }
        } else if eq(key, n, ptr!(b"text-decoration\0"))
            || eq(key, n, ptr!(b"text-decoration-line\0"))
        {
            if eq(start, m, ptr!(b"underline\0")) {
                bits = UNDER;
                val = UNDER;
            } else if reset || eq(start, m, ptr!(b"none\0")) {
                bits = UNDER;
                parent = inherit;
            }
        } else if eq(key, n, ptr!(b"font-weight\0")) {
            let v = weight(start, m);
            if reset {
                bits = BOLD;
            } else if v != ALL {
                bits = BOLD;
                val = v;
            }
        } else if eq(key, n, ptr!(b"white-space\0")) {
            if eq(start, m, ptr!(b"pre\0")) || eq(start, m, ptr!(b"pre-wrap\0")) {
                bits = PRE;
                val = PRE;
            } else if reset || eq(start, m, ptr!(b"normal\0")) {
                bits = PRE;
            }
        } else if eq(key, n, ptr!(b"display\0")) {
            if eq(start, m, ptr!(b"none\0")) {
                bits = HIDDEN | BOX;
                val = HIDDEN;
            } else if eq(start, m, ptr!(b"inline\0")) {
                bits = HIDDEN | BOX;
            } else if eq(start, m, ptr!(b"block\0")) {
                bits = HIDDEN | BOX;
                val = BLOCK;
            } else if eq(start, m, ptr!(b"inline-block\0")) {
                bits = HIDDEN | BOX;
                val = INLINE_BOX;
            } else if eq(start, m, ptr!(b"flex\0")) || eq(start, m, ptr!(b"inline-flex\0")) {
                bits = HIDDEN | BOX;
                val = FLEX;
            } else if eq(start, m, ptr!(b"grid\0")) || eq(start, m, ptr!(b"inline-grid\0")) {
                bits = HIDDEN | BOX;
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
        if bits & FG != 0 {
            fades = merge(fades, 65535, fade);
        } else if bits & BG != 0 {
            fades = merge(fades, 65535 << 16, fade << 16);
        }
        parents = merge(parents, bits, if parent { bits } else { 0 });
        result = merge(result, bits, val);
    }
    set(dst, mask);
    set(dst + 8, result);
    set(dst + 16, important);
    // A color mask is all-or-nothing. Its FG/BG flag is sufficient to
    // reconstruct inheritance, so use the low 32 bits for the two fades.
    (parents & (ALL - COLORS)) | fades
}
