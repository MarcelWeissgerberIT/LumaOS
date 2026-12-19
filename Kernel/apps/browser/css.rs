//! Lokale, begrenzte Regeln für blockorientierten Text. Alle Selektoren
//! sind Bereiche im aktuellen Dokument. Keine URLs, Importe oder Ausdrücke.
use super::*;
const CACHE: u64 = 28 * 4096;
const RULES: u64 = CACHE + 64;
const STACK: u64 = CACHE + 2048;
const COUNT: u64 = 32;
pub(super) const FG: u64 = 1u64 << 48;
pub(super) const BG: u64 = 1u64 << 49;
const ALIGN: u64 = 3u64 << 50;
const CENTER: u64 = 1u64 << 50;
const RIGHT: u64 = 2u64 << 50;
pub(super) const UNDER: u64 = 1u64 << 52;
pub(super) const HIDDEN: u64 = 1u64 << 53;
pub(super) const PRE: u64 = 1u64 << 54;
pub(super) const BAR: u64 = 1u64 << 55;
pub(super) const RGB: u64 = 0xffffff;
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
fn lower(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn color(p: u64, n: u64) -> u64 {
    if n == 0 {
        return RGB + 1;
    }
    if byte(p) == 35 && (n == 4 || n == 7) {
        let mut i = 1u64;
        let mut sum = 0u64;
        while i < n {
            let c = lower(byte(p + i));
            let x = if c >= 48 && c <= 57 {
                c - 48
            } else if c >= 97 && c <= 102 {
                c - 87
            } else {
                return RGB + 1;
            };
            sum = if n == 4 {
                sum * 256 + x * 17
            } else {
                sum * 16 + x
            };
            i = i + 1;
        }
        return sum;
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
    } else if eq(p, n, ptr!(b"gray\0")) {
        0x808080
    } else {
        RGB + 1
    }
}
fn merge(old: u64, mut mask: u64, value: u64) -> u64 {
    if old & HIDDEN != 0 {
        mask = mask & (0xffffffffffffffff - HIDDEN);
    }
    (old & (0xffffffffffffffff - mask)) | value
}
fn properties(dst: u64, mut p: u64, end: u64) {
    let mut mask = 0u64;
    let mut result = 0u64;
    while p < end {
        let key = skip(p, end);
        p = key;
        while p < end && byte(p) != 58 && byte(p) != 59 {
            p = p + 1;
        }
        if p >= end || byte(p) != 58 {
            p = p + 1;
            continue;
        }
        let n = trim(key, p) - key;
        let start = skip(p + 1, end);
        p = start;
        while p < end && byte(p) != 59 {
            p = p + 1;
        }
        let m = trim(start, p) - start;
        p = p + 1;
        let mut bits = 0u64;
        let mut val = 0u64;
        if eq(key, n, ptr!(b"color\0")) {
            let c = color(start, m);
            if c <= RGB {
                bits = FG | RGB;
                val = FG | c;
            }
        } else if eq(key, n, ptr!(b"background-color\0")) || eq(key, n, ptr!(b"background\0")) {
            let c = color(start, m);
            if c <= RGB {
                bits = BG | (RGB << 24);
                val = BG | (c << 24);
            }
        } else if eq(key, n, ptr!(b"text-align\0")) {
            if eq(start, m, ptr!(b"center\0")) {
                bits = ALIGN;
                val = CENTER;
            } else if eq(start, m, ptr!(b"right\0")) {
                bits = ALIGN;
                val = RIGHT;
            } else if eq(start, m, ptr!(b"left\0")) {
                bits = ALIGN;
            }
        } else if eq(key, n, ptr!(b"text-decoration\0")) && eq(start, m, ptr!(b"underline\0")) {
            bits = UNDER;
            val = UNDER;
        } else if eq(key, n, ptr!(b"display\0")) && eq(start, m, ptr!(b"none\0")) {
            bits = HIDDEN;
            val = HIDDEN;
        }
        mask = mask | bits;
        result = merge(result, bits, val);
    }
    set(dst, mask);
    set(dst + 8, result);
}
pub(super) fn prepare(ui: &App) {
    set(ui.d + CACHE, 0);
    tabs::reset_title(ui);
    layout(ui, 0, 0, 2);
}
pub(super) fn sheet(ui: &App, mut p: u64, end: u64) {
    while p < end && get(ui.d + CACHE) < COUNT {
        p = skip(p, end);
        if p + 1 < end && byte(p) == 47 && byte(p + 1) == 42 {
            p = p + 2;
            while p + 1 < end && !(byte(p) == 42 && byte(p + 1) == 47) {
                p = p + 1;
            }
            p = p + 2;
            continue;
        }
        let mut key = p;
        while p < end && byte(p) != 123 {
            p = p + 1;
        }
        let start = p + 1;
        let finish = p;
        while p < end && byte(p) != 125 {
            p = p + 1;
        }
        if p >= end {
            break;
        }
        properties(ui.d + CACHE + 16, start, p);
        while key < finish && get(ui.d + CACHE) < COUNT {
            key = skip(key, finish);
            let mut last = key;
            while last < finish && byte(last) != 44 {
                last = last + 1;
            }
            let n = trim(key, last) - key;
            if n > 0 && n <= 65 {
                let i = get(ui.d + CACHE);
                let at = ui.d + RULES + i * 32;
                set(at, key);
                set(at + 8, n);
                set(at + 16, get(ui.d + CACHE + 16));
                set(at + 24, get(ui.d + CACHE + 24));
                set(ui.d + CACHE, i + 1);
            }
            key = last + 1;
        }
        p = p + 1;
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
fn hit(base: u64, k: u64, n: u64, meta: u64) -> bool {
    let mut p = base + (meta & 65535);
    let end = p + (meta >> 16);
    while p < end {
        let start = skip(p, end);
        p = start;
        while p < end && !space(byte(p)) {
            p = p + 1;
        }
        if p - start == n && same(start, k, n, false) {
            return true;
        }
    }
    false
}
pub(super) fn left(ui: &App, style: u64, len: u64) -> u64 {
    let indent = if style & BAR != 0 { 16u64 } else { 0 };
    match style & ALIGN {
        CENTER => (ui.w - len * 12) >> 1,
        RIGHT => ui.w - 30 - len * 12,
        _ => 30 + indent,
    }
}
pub(super) fn apply(ui: &App, tag: u64, n: u64, attrs: u64, end: u64, mut style: u64) -> u64 {
    let body = ui.d + BODY;
    let id = attr(body, attrs, end, ptr!(b"id\0"));
    let class = attr(body, attrs, end, ptr!(b"class\0"));
    let mut level = 0u64;
    while level < 3 {
        let mut i = 0u64;
        while i < get(ui.d + CACHE) {
            let rec = ui.d + RULES + i * 32;
            let key = get(rec);
            let len = get(rec + 8);
            let test = if byte(key) == 35 {
                level == 2
                    && (id >> 16) == len - 1
                    && same(key + 1, body + (id & 65535), len - 1, false)
            } else if byte(key) == 46 {
                level == 1 && len > 1 && hit(body, key + 1, len - 1, class)
            } else {
                level == 0 && n == len && same(key, tag, n, true)
            };
            if test {
                style = merge(style, get(rec + 16), get(rec + 24));
            }
            i = i + 1;
        }
        level = level + 1;
    }
    let inline = attr(body, attrs, end, ptr!(b"style\0"));
    if inline != 0 {
        let p = body + (inline & 65535);
        properties(ui.d + CACHE + 16, p, p + (inline >> 16));
        style = merge(style, get(ui.d + CACHE + 16), get(ui.d + CACHE + 24));
    }
    style
}
pub(super) fn push(ui: &App, depth: u64, tag: u64, n: u64, style: u64) {
    let at = ui.d + STACK + depth * 24;
    set(at, tag);
    set(at + 8, n);
    set(at + 16, style);
}
pub(super) fn pop(ui: &App, depth: u64, tag: u64, n: u64) -> u64 {
    let mut i = depth;
    while i > 0 {
        i = i - 1;
        let at = ui.d + STACK + i * 24;
        if get(at + 8) == n && same(get(at), tag, n, true) {
            return i;
        }
    }
    depth
}
pub(super) fn style(ui: &App, depth: u64) -> u64 {
    get(ui.d + STACK + depth * 24 + 16)
}
