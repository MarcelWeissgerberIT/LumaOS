//! Volatile first-party cookies for Zunder. The transport owns all values.
//! Terminal, HTTP and scripts have no cookie interface. Even a Domain
//! attribute cannot extend a cookie beyond the exact HTTPS host and port.
use super::*;
use crate::paint::div;
use crate::vault;

// Separate from the browser worker stack and the restart checkpoint.
// One page for response metadata, followed by 24 fixed-size records.
const META: u64 = 0xcd18_0000;
const FIRST: u64 = META + 4096;
const LAST: u64 = FIRST + 24 * 4096;
pub(crate) const BYTES: u64 = LAST - META;
const REDIRECT: u64 = META + 64;
const HOST: u64 = 64;
const PATH: u64 = 320;
const PAIR: u64 = 832;
const PAIR_LIMIT: u64 = 4096 - PAIR;
const PORT: u64 = 8;
const HOST_LEN: u64 = 16;
const PATH_LEN: u64 = 24;
const NAME_LEN: u64 = 32;
const PAIR_LEN: u64 = 40;
const STRICT: u64 = 48;

pub(crate) fn clear() {
    vault::clear(META, BYTES);
}
pub(crate) fn begin() {
    vault::clear(META, 4096);
}
pub(super) fn validated(end: u64) {
    save(META, end);
}
fn present(p: u64, now: u64) -> bool {
    if at(p) == 0 {
        return false;
    }
    if at(p) <= now {
        vault::clear(p, 4096);
        return false;
    }
    true
}
pub(crate) fn any() -> bool {
    let now = tls::now();
    let mut p = FIRST;
    while p < LAST {
        if present(p, now) {
            return true;
        }
        p = p + 4096;
    }
    false
}

fn until(mut p: u64, end: u64, c: u64) -> u64 {
    while p < end && b(p) != c {
        p = p + 1;
    }
    p
}
fn trim(p: u64, mut end: u64) -> u64 {
    while p < end && space(b(end - 1)) {
        end = end - 1;
    }
    end
}
fn skip(mut p: u64, end: u64) -> u64 {
    while p < end && space(b(p)) {
        p = p + 1;
    }
    p
}
fn host(t: &Target, p: u64, n: u64) -> bool {
    if n != t.name_len {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if fold(b(t.host + i)) != fold(b(p + i)) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn same(t: &Target, r: u64) -> bool {
    at(r + PORT) == t.port && host(t, r + HOST, at(r + HOST_LEN))
}
fn path_length(t: &Target) -> u64 {
    until(t.path, t.path + t.path_len, 63) - t.path
}
fn default_len(t: &Target) -> u64 {
    let mut n = path_length(t);
    while n > 1 {
        n = n - 1;
        if b(t.path + n) == 47 {
            return n;
        }
    }
    1
}
fn matches_path(t: &Target, r: u64) -> bool {
    let n = at(r + PATH_LEN);
    if n == 1 {
        return true;
    }
    let size = path_length(t);
    n <= size
        && eq(t.path, r + PATH, n)
        && (n == size || b(r + PATH + n - 1) == 47 || b(t.path + n) == 47)
}
fn valid_name(c: u64) -> bool {
    let l = fold(c);
    digit(c)
        || (l >= 97 && l <= 122)
        || c == 33
        || c == 35
        || c == 36
        || c == 37
        || c == 38
        || c == 39
        || c == 42
        || c == 43
        || c == 45
        || c == 46
        || c == 94
        || c == 95
        || c == 96
        || c == 124
        || c == 126
}
fn valid_pair(p: u64, sep: u64, end: u64) -> bool {
    if sep == p || sep >= end || end - p > PAIR_LIMIT {
        return false;
    }
    let mut i = p;
    while i < sep {
        if !valid_name(b(i)) {
            return false;
        }
        i = i + 1;
    }
    i = sep + 1;
    let mut last = end;
    if i < end && b(i) == 34 {
        if i + 1 == end || b(end - 1) != 34 {
            return false;
        }
        i = i + 1;
        last = last - 1;
    }
    while i < last {
        let c = b(i);
        if c < 33 || c > 126 || c == 34 || c == 44 || c == 59 || c == 92 {
            return false;
        }
        i = i + 1;
    }
    true
}
fn leap(year: u64) -> bool {
    year & 3 == 0 && (year != div(year, 100) * 100 || year == div(year, 400) * 400)
}
fn days(month: u64, year: u64) -> u64 {
    if month == 2 {
        if leap(year) {
            29
        } else {
            28
        }
    } else if month == 4 || month == 6 || month == 9 || month == 11 {
        30
    } else {
        31
    }
}
// IMF-fixdate. Invalid dates cannot extend the lifetime of a stored value.
fn expires(p: u64, n: u64) -> u64 {
    if n != 29
        || b(p + 3) != 44
        || b(p + 4) != 32
        || b(p + 7) != 32
        || b(p + 11) != 32
        || b(p + 16) != 32
        || b(p + 19) != 58
        || b(p + 22) != 58
        || b(p + 25) != 32
        || !text_eq(p + 26, 3, b"gmt\0" as *const _ as u64)
    {
        return 0;
    }
    let mut month = 1u64;
    let names = b"janfebmaraprmayjunjulaugsepoctnovdec" as *const _ as u64;
    while month <= 12
        && !(fold(b(p + 8)) == b(names + (month - 1) * 3)
            && fold(b(p + 9)) == b(names + (month - 1) * 3 + 1)
            && fold(b(p + 10)) == b(names + (month - 1) * 3 + 2))
    {
        month = month + 1;
    }
    let year = number(p + 12, p + 16, 10);
    let day = number(p + 5, p + 7, 10);
    let hour = number(p + 17, p + 19, 10);
    let minute = number(p + 20, p + 22, 10);
    let sec = number(p + 23, p + 25, 10);
    if month > 12
        || year < 1970
        || year > 9999
        || day == 0
        || day > days(month, year)
        || hour > 23
        || minute > 59
        || sec > 59
    {
        return 0;
    }
    let y = year - 1;
    let mut d = 365 * (year - 1970) + div(y, 4) - div(y, 100) + div(y, 400) - 477;
    let mut m = 1u64;
    while m < month {
        d = d + days(m, year);
        m = m + 1;
    }
    (d + day - 1) * 86400 + hour * 3600 + minute * 60 + sec
}
fn remember(t: &Target, start: u64, end: u64) {
    let mut scan = start;
    while scan < end {
        if b(scan) < 32 || b(scan) > 126 {
            return;
        }
        scan = scan + 1;
    }
    let mut p = until(start, end, 59);
    let stop = trim(start, p);
    let sep = until(start, stop, 61);
    if !valid_pair(start, sep, stop) {
        return;
    }
    let mut path = 0u64;
    let mut pn = default_len(t);
    let now = tls::now();
    let mut expiry = LIMIT;
    let mut life = LIMIT;
    let mut secure = false;
    let mut domain = false;
    let mut http_only = false;
    let mut strict = false;
    let mut unrestricted = false;
    while p < end {
        let name = skip(p + 1, end);
        p = until(name, end, 59);
        let s = until(name, p, 61);
        let k = trim(name, s) - name;
        let v = if s < p { skip(s + 1, p) } else { p };
        let z = trim(v, p);
        let n = z - v;
        if text_eq(name, k, b"path\0" as *const _ as u64) {
            if n == 0 || n > 512 || b(v) != 47 {
                return;
            }
            path = v;
            pn = n;
        } else if text_eq(name, k, b"domain\0" as *const _ as u64) {
            let from = if n > 0 && b(v) == 46 { v + 1 } else { v };
            if t.ip != 0 && digit(b(t.host)) && address(t.host, t.name_len) != 0 {
                return;
            }
            if !host(t, from, z - from) {
                return;
            }
            domain = true;
        } else if text_eq(name, k, b"max-age\0" as *const _ as u64) {
            let neg = n > 0 && b(v) == 45;
            let mut j = if neg { v + 1 } else { v };
            if j >= z {
                return;
            }
            let mut seconds = 0u64;
            while j < z {
                if !digit(b(j)) {
                    return;
                }
                if seconds < 34560000 {
                    seconds = seconds * 10 + b(j) - 48;
                    if seconds > 34560000 {
                        seconds = 34560000;
                    }
                }
                j = j + 1;
            }
            life = if neg { 0 } else { now + seconds };
        } else if text_eq(name, k, b"expires\0" as *const _ as u64) {
            expiry = expires(v, n);
        } else if text_eq(name, k, b"secure\0" as *const _ as u64) {
            secure = true;
        } else if text_eq(name, k, b"httponly\0" as *const _ as u64) {
            http_only = true;
        } else if text_eq(name, k, b"samesite\0" as *const _ as u64) {
            if text_eq(v, n, b"strict\0" as *const _ as u64) {
                strict = true;
            }
            if text_eq(v, n, b"none\0" as *const _ as u64) {
                unrestricted = true;
            }
        } else if text_eq(name, k, b"partitioned\0" as *const _ as u64) {
            return;
        }
    }
    if unrestricted && !secure {
        return;
    }
    let key = sep - start;
    let strong = key >= 7 && text_eq(start, 7, b"__host-\0" as *const _ as u64);
    if strong && (!secure || domain || path == 0 || pn != 1) {
        return;
    }
    if key >= 9 && text_eq(start, 9, b"__secure-\0" as *const _ as u64) && !secure {
        return;
    }
    if ((strong && key >= 12 && text_eq(start + 7, 5, b"http-\0" as *const _ as u64))
        || (key >= 7 && text_eq(start, 7, b"__http-\0" as *const _ as u64)))
        && (!secure || !http_only)
    {
        return;
    }
    if pn > PAIR - PATH {
        return;
    }
    if path == 0 {
        path = if pn == 1 {
            b"/" as *const _ as u64
        } else {
            t.path
        };
    }
    if life != LIMIT {
        expiry = life;
    }
    let mut free = 0u64;
    let mut r = FIRST;
    while r < LAST {
        if !present(r, now) {
            if free == 0 {
                free = r;
            }
        } else if same(t, r)
            && key == at(r + NAME_LEN)
            && eq(start, r + PAIR, key)
            && pn == at(r + PATH_LEN)
            && eq(path, r + PATH, pn)
        {
            vault::clear(r, 4096);
            free = r;
            break;
        }
        r = r + 4096;
    }
    if free == 0 || expiry <= now {
        return;
    }
    save(free + HOST_LEN, t.name_len);
    save(free + PORT, t.port);
    save(free + PATH_LEN, pn);
    save(free + NAME_LEN, key);
    save(free + PAIR_LEN, stop - start);
    save(free + STRICT, if strict { 1 } else { 0 });
    copy(free + HOST, t.host, t.name_len);
    copy(free + PATH, path, pn);
    copy(free + PAIR, start, stop - start);
    save(free, expiry);
}

// Match the effective port as well as the hostname. Emit longer paths
// first. Refuse an over-budget header instead of silently truncating it.
pub(super) fn write_header(t: &Target, mut p: u64) -> u64 {
    let mut mask = 0u64;
    let now = tls::now();
    let cross = crate::browser::cross_site();
    loop {
        let mut best = 0u64;
        let mut r = FIRST;
        while r < LAST {
            let bit = 1u64 << ((r - FIRST) >> 12);
            if mask & bit == 0
                && present(r, now)
                && (!cross || at(r + STRICT) == 0)
                && same(t, r)
                && matches_path(t, r)
                && (best == 0 || at(r + PATH_LEN) > at(best + PATH_LEN))
            {
                best = r;
            }
            r = r + 4096;
        }
        if best == 0 {
            return p;
        }
        let n = at(best + PAIR_LEN);
        if p + n > REQUEST + 8192 {
            return 0;
        }
        p = if mask == 0 {
            append(p, b"\r\nCookie: \0" as *const _ as u64)
        } else {
            append(p, b"; \0" as *const _ as u64)
        };
        copy(p, best + PAIR, n);
        p = p + n;
        mask = mask | (1u64 << ((best - FIRST) >> 12));
    }
}

// Read only final response headers. A chunk trailer, malformed header,
// incomplete transport or unverified peer cannot supply cookies.
pub(crate) fn commit(t: &Target) {
    let end = at(META);
    if end < RESPONSE + 4 || end > RESPONSE + HEAD_MAX {
        return;
    }
    let mut p = line(RESPONSE, end) + 2;
    let mut location = 0u64;
    let mut length = 0u64;
    while p + 2 < end {
        let e = line(p, end);
        let colon = until(p, e, 58);
        if e <= p || colon >= e {
            return;
        }
        let value = skip(colon + 1, e);
        let last = trim(value, e);
        if text_eq(p, colon - p, b"set-cookie\0" as *const _ as u64) {
            remember(t, value, last);
        } else if text_eq(p, colon - p, b"location\0" as *const _ as u64) {
            if location != 0 {
                return;
            }
            location = value;
            length = last - value;
        }
        p = e + 2;
    }
    if !redirect_status(status()) || location == 0 || length == 0 || length > AUTH_URL {
        return;
    }
    let mut i = 0u64;
    while i < length {
        let c = b(location + i);
        if c < 33 || c > 126 || c == 64 || c == 92 || c == 34 || c == 60 || c == 62 {
            return;
        }
        i = i + 1;
    }
    let mut prefix = 0u64;
    if b(location) == 47 {
        if length > 1 && b(location + 1) == 47 {
            return;
        }
        prefix = 8 + t.authority;
    } else if length < 9 || !text_eq(location, 8, b"https://\0" as *const _ as u64) {
        // Only document GETs and reviewed provider POSTs ending in
        // 302/303 can supply a relative reference. The latter is visible
        // to the OAuth broker alone, never to the ordinary POST handler.
        if !crate::browser::document_get() && !crate::browser::provider_post() {
            return;
        }
        let first = until(location, location + length, 63);
        let last = until(location, first, 47);
        if until(location, last, 58) != last {
            return;
        }
        let mut path = path_length(t);
        if b(location) != 63 {
            while path > 0 && b(t.path + path - 1) != 47 {
                path = path - 1;
            }
        }
        prefix = 8 + t.authority + path;
        if prefix + length + (if path == 0 { 1 } else { 0 }) > AUTH_URL {
            return;
        }
        copy(REDIRECT, t.host - 8, prefix);
        if path == 0 {
            set(REDIRECT + prefix, 47);
            prefix = prefix + 1;
        }
        copy(REDIRECT + prefix, location, length);
        save(META + 24, prefix + length);
        return;
    }
    if prefix + length > AUTH_URL {
        return;
    }
    copy(REDIRECT, t.host - 8, prefix);
    copy(REDIRECT + prefix, location, length);
    save(META + 16, prefix + length);
    if same_origin(t.host - 8, 8 + t.authority, REDIRECT, prefix + length) {
        save(META + 8, prefix + length);
    }
}
// dst has room for AUTH_URL bytes. Only the desktop worker consumes cross-origin locations. The ordinary
// POST redirect permit below remains restricted to the same origin.
pub(crate) fn location(dst: u64) -> u64 {
    let n = at(META + 16);
    if n > AUTH_URL {
        return 0;
    }
    copy(dst, REDIRECT, n);
    n
}
pub(crate) fn navigation_location(dst: u64) -> u64 {
    let relative = at(META + 24);
    if relative == 0 {
        return location(dst);
    }
    if relative > AUTH_URL {
        return 0;
    }
    copy(dst, REDIRECT, relative);
    relative
}
pub(crate) fn redirect(url: u64, length: u64) -> bool {
    let n = at(META + 8);
    if n == 0 || n > 512 {
        return false;
    }
    copy(url, REDIRECT, n);
    save(length, n);
    begin();
    true
}
