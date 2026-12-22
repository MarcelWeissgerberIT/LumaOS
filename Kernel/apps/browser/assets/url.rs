//! Resolve a resource or form action against the committed page only.
//! Network requests pass an independent origin check in the kernel.
use super::*;

fn scheme(p: u64, n: u64) -> u64 {
    if n >= 8 && eq(p, 8, ptr!(b"https://\0")) {
        8
    } else if n >= 7 && eq(p, 7, ptr!(b"http://\0")) {
        7
    } else {
        0
    }
}
fn until(p: u64, mut i: u64, n: u64, slash: bool) -> u64 {
    while i < n && byte(p + i) != 63 && byte(p + i) != 35 && (!slash || byte(p + i) != 47) {
        i = i + 1;
    }
    i
}
fn lower(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn port(p: u64, mut i: u64, n: u64, scheme: u64) -> u64 {
    if i == n {
        return if scheme == 8 { 443 } else { 80 };
    }
    if byte(p + i) != 58 {
        return 0;
    }
    let mut value = 0u64;
    i = i + 1;
    while i < n {
        let c = byte(p + i);
        if c < 48 || c > 57 {
            return 0;
        }
        value = value * 10 + c - 48;
        if value > 65535 {
            return 0;
        }
        i = i + 1;
    }
    value
}
fn origin(a: u64, an: u64, b: u64, bn: u64, s: u64) -> bool {
    let mut i = s;
    while i < an && byte(a + i) != 58 {
        if i >= bn || lower(byte(a + i)) != lower(byte(b + i)) {
            return false;
        }
        i = i + 1;
    }
    let v = port(a, i, an, s);
    v != 0 && v == port(b, i, bn, s)
}
// Compact only literal dot segments, preserving empty segments and queries.
fn normalize(p: u64, start: u64, n: u64) -> u64 {
    let end = until(p, start, n, false);
    let mut i = start;
    let mut out = start;
    while i < end {
        let last = until(p, i + 1, end, true);
        let count = last - i - 1;
        if (count == 1 || (count == 2 && byte(p + i + 2) == 46)) && byte(p + i + 1) == 46 {
            if count == 2 && out > start {
                while out > start && byte(p + out - 1) != 47 {
                    out = out - 1;
                }
                if out > start {
                    out = out - 1;
                }
            }
            if last == end {
                put(p + out, 47);
                out = out + 1;
            }
        } else {
            copy(p + out, p + i, last - i);
            out = out + last - i;
        }
        i = last;
    }
    copy(p + out, p + end, n - end);
    out + n - end
}
pub(crate) fn resolve(ui: &App, src: u64, n: u64, dst: u64) -> u64 {
    // Decode HTML attribute references once, before scheme, authority
    // and path checks. Script-created URLs are already literal strings.
    if src >= ui.d + BODY && src < ui.d + BODY + DOCUMENT_LIMIT && n <= URL_LIMIT {
        let tmp = ui.d + WEB_URL_PAGE * 4096 + URL_LIMIT;
        let mut i = 0u64;
        let mut count = 0u64;
        while i < n {
            let ch = next_text(src + i, src + n);
            if ch.code <= 32 || ch.code > 126 {
                tabs::erase(tmp, count);
                return 0;
            }
            put(tmp + count, ch.code);
            count = count + 1;
            i = i + ch.len;
        }
        let result = address_of(ui, tmp, count, dst);
        tabs::erase(tmp, count);
        return result;
    }
    address_of(ui, src, n, dst)
}
fn address_of(ui: &App, src: u64, n: u64, dst: u64) -> u64 {
    let base = ui.d + FIELD + URL_LIMIT;
    let active = min(get(ui.s + CURRENT), URL_LIMIT);
    let s = scheme(base, active);
    if get(ui.s + STATUS_CODE) != 200 || s == 0 || n > URL_LIMIT {
        return 0;
    }
    let authority = until(base, s, active, true);
    if n == 0 {
        let mut len = 0u64;
        while len < active && byte(base + len) != 35 {
            len = len + 1;
        }
        copy(dst, base, len);
        return len;
    }
    if byte(src) == 35 || (n > 1 && byte(src) == 47 && byte(src + 1) == 47) {
        return 0;
    }
    let absolute = scheme(src, n);
    let mut len: u64;
    if absolute != 0 {
        if absolute != s || !origin(base, authority, src, until(src, s, n, true), s) {
            return 0;
        }
        copy(dst, base, s);
        len = s;
    } else {
        let stop = until(src, 0, n, true);
        let mut i = 0u64;
        while i < stop {
            if byte(src + i) == 58 {
                return 0;
            }
            i = i + 1;
        }
        len = authority;
        if byte(src) != 47 {
            len = until(base, authority, active, false);
            if byte(src) != 63 {
                while len > authority && byte(base + len - 1) != 47 {
                    len = len - 1;
                }
            }
        }
        copy(dst, base, len);
        if len == authority && byte(src) != 47 {
            if len >= URL_LIMIT {
                return 0;
            }
            put(dst + len, 47);
            len = len + 1;
        }
    }
    let mut i = absolute;
    while i < n && byte(src + i) != 35 {
        let c = byte(src + i);
        if c <= 32
            || c > 126
            || c == 64
            || c == 92
            || c == 34
            || c == 60
            || c == 62
            || len >= URL_LIMIT
        {
            return 0;
        }
        put(dst + len, c);
        len = len + 1;
        i = i + 1;
    }
    normalize(dst, until(dst, s, len, true), len)
}
