//! One short-lived OAuth authorization per document. Only the two public
//! endpoint paths leave EL1. The web application's backend holds the PKCE
//! verifier, redeems the code and authenticates the resulting session.
use super::*;

const EXPIRES: u64 = 0;
const STAGE_ID: u64 = 8;
const REVIEW: u64 = 1;
const PROVIDER: u64 = 2;
const REQUEST_LEN: u64 = 16;
const ENDPOINT_LEN: u64 = 24;
const CALLBACK_LEN: u64 = 32;
const STATE_LEN: u64 = 40;
const REQUEST: u64 = 64;
const CALLBACK: u64 = 576;
const STATE: u64 = 1088;
const TEMP: u64 = 1280;
const DECODED: u64 = 1792;
pub(super) const BYTES: u64 = 1280;

fn until(mut p: u64, end: u64, ch: u64) -> u64 {
    while p < end && get(p) != ch {
        p = p + 1;
    }
    p
}
fn same(p: u64, q: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(p + i) != get(q + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn token(p: u64, n: u64, base64: bool) -> bool {
    let mut i = 0u64;
    while i < n {
        let c = get(p + i);
        if !(c >= 65 && c <= 90
            || c >= 97 && c <= 122
            || c >= 48 && c <= 57
            || c == 45
            || c == 95
            || (!base64 && (c == 46 || c == 126)))
        {
            return false;
        }
        i = i + 1;
    }
    n > 0
}
fn hex(c: u64) -> u64 {
    if c >= 48 && c <= 57 {
        c - 48
    } else if c >= 65 && c <= 70 {
        c - 55
    } else if c >= 97 && c <= 102 {
        c - 87
    } else {
        256
    }
}
fn decode(mut p: u64, end: u64, dst: u64) -> u64 {
    let mut i = 0u64;
    while p < end {
        let mut c = get(p);
        if c == 37 {
            if end - p < 3 {
                return 0;
            }
            c = hex(get(p + 1)) * 16 + hex(get(p + 2));
            p = p + 2;
        } else if c == 43 {
            c = 32;
        }
        if c < 32 || c > 126 || i >= URL_LIMIT {
            return 0;
        }
        set(dst + i, c);
        i = i + 1;
        p = p + 1;
    }
    i
}
// A literal HTTPS endpoint with a path, no query, fragment, escaped
// separators, userinfo or dot segments. Target::parse checks host and port.
fn endpoint(p: u64, n: u64) -> bool {
    if !valid(p, n)
        || !starts(p, n, b"https://\0" as *const _ as u64, false)
        || !net::same_origin(p, n, p, n)
    {
        return false;
    }
    let end = p + n;
    let mut i = p + 8;
    let mut path = false;
    while i < end {
        let c = get(i);
        if c == 47 {
            if i + 1 < end && (get(i + 1) == 47 || get(i + 1) == 46) {
                return false;
            }
            path = true;
        } else if !token(i, 1, false) && !(c == 58 && !path) {
            return false;
        }
        i = i + 1;
    }
    path
}
fn parameters(f: u64, mut p: u64, end: u64, request: bool) -> bool {
    let mut seen = 0u64;
    let value = f + DECODED;
    while p < end {
        let stop = until(p, end, 38);
        let eq = until(p, stop, 61);
        if eq == p || eq == stop || stop + 1 == end {
            return false;
        }
        let n = decode(eq + 1, stop, value);
        if n == 0 {
            return false;
        }
        let k = eq - p;
        let bit = if starts(p, k, b"state\0" as *const _ as u64, true) {
            if n < 16 || n > 128 || !token(value, n, false) {
                return false;
            }
            if request {
                vault::copy(f + STATE, value, n);
                save(f + STATE_LEN, n);
            } else if n != at(f + STATE_LEN) || !same(value, f + STATE, n) {
                return false;
            }
            1u64
        } else if !request {
            if !starts(p, k, b"code\0" as *const _ as u64, true) || !token(value, n, false) {
                return false;
            }
            2
        } else if starts(p, k, b"response_type\0" as *const _ as u64, true) {
            if !starts(value, n, b"code\0" as *const _ as u64, true) {
                return false;
            }
            2
        } else if starts(p, k, b"client_id\0" as *const _ as u64, true) {
            if !token(value, n, false) {
                return false;
            }
            4
        } else if starts(p, k, b"redirect_uri\0" as *const _ as u64, true) {
            if !endpoint(value, n) {
                return false;
            }
            vault::copy(f + CALLBACK, value, n);
            save(f + CALLBACK_LEN, n);
            8
        } else if starts(p, k, b"code_challenge\0" as *const _ as u64, true) {
            if n != 43 || !token(value, n, true) {
                return false;
            }
            16
        } else if starts(p, k, b"code_challenge_method\0" as *const _ as u64, true) {
            if !starts(value, n, b"S256\0" as *const _ as u64, true) {
                return false;
            }
            32
        } else if starts(p, k, b"scope\0" as *const _ as u64, true) {
            64
        } else if starts(p, k, b"nonce\0" as *const _ as u64, true) && token(value, n, false) {
            128
        } else {
            return false;
        };
        if seen & bit != 0 {
            return false;
        }
        seen = seen | bit;
        p = stop + 1;
    }
    if request {
        seen & 63 == 63
    } else {
        seen == 3
    }
}

pub(super) fn ready(f: u64) -> bool {
    at(f + STAGE_ID) == REVIEW && at(f + EXPIRES) > net::time()
}
pub(super) fn provider(f: u64) -> bool {
    at(f + STAGE_ID) == PROVIDER
}
pub(super) fn activate(slot: u64) {
    let f = slot + FLOW;
    save(f + STAGE_ID, PROVIDER);
    save(slot + CROSS, 1);
    save(slot + SIZE, at(f + ENDPOINT_LEN));
    vault::copy(slot + URL, f + REQUEST, at(f + ENDPOINT_LEN));
}
fn blocked() -> Page {
    say!(b"ZUNDER OAUTH BLOCKED\r\n\0");
    Page { status: 7, n: 0 }
}
pub(super) fn review(slot: u64, page: Page) -> Page {
    let f = slot + FLOW;
    let p = f + REQUEST;
    let n = net::location(p);
    if n == 0 || net::same_origin(slot + URL, at(slot + SIZE), p, n) {
        return page;
    }
    let q = until(p, p + n, 63);
    if q == p + n
        || !endpoint(p, q - p)
        || until(q, p + n, 35) != p + n
        || !parameters(f, q + 1, p + n, true)
        || !net::same_origin(
            slot + URL,
            at(slot + SIZE),
            f + CALLBACK,
            at(f + CALLBACK_LEN),
        )
    {
        return blocked();
    }
    save(f + REQUEST_LEN, n);
    save(f + ENDPOINT_LEN, q - p);
    save(f + EXPIRES, net::time() + 600);
    save(f + STAGE_ID, REVIEW);
    let dst = slot + BODY;
    vault::copy(dst, p, q - p);
    set(dst + (q - p), 10);
    vault::copy(dst + (q - p) + 1, f + CALLBACK, at(f + CALLBACK_LEN));
    say!(b"ZUNDER OAUTH REVIEW\r\n\0");
    Page {
        status: WEB_REVIEW_CODE,
        n: q - p + 1 + at(f + CALLBACK_LEN),
    }
}
pub(super) fn authorize(slot: u64) -> Page {
    let f = slot + FLOW;
    if at(f + EXPIRES) <= net::time() {
        return blocked();
    }
    let page = download(f + REQUEST, at(f + REQUEST_LEN), slot + BODY, true);
    vault::clear(f + REQUEST, 512);
    page
}
// A successful provider GET may either show a sign-in form or immediately
// return to the application. No request body crosses the origin boundary.
pub(super) fn finish(slot: u64) -> Page {
    let f = slot + FLOW;
    let p = f + TEMP;
    let n = net::location(p);
    let k = at(f + CALLBACK_LEN);
    if at(f + EXPIRES) <= net::time()
        || k == 0
        || k >= n
        || get(p + k) != 63
        || !same(p, f + CALLBACK, k)
        || !parameters(f, p + k + 1, p + n, false)
        || at(CANCEL) != 0
    {
        return blocked();
    }
    save(slot + CROSS, 1);
    vault::copy(slot + URL, f + CALLBACK, k);
    save(slot + SIZE, k);
    vault::clear(f, BYTES);
    say!(b"ZUNDER OAUTH RETURN\r\n\0");
    let page = download(p, n, slot + BODY, true);
    if (page.status != 302 && page.status != 303) || at(CANCEL) != 0 {
        return page;
    }
    // A final redirect can only strip the callback parameters and select
    // another clean application path. Never expose the redirect query.
    let m = net::location(p);
    if !endpoint(p, m) || !net::same_origin(slot + URL, k, p, m) {
        return blocked();
    }
    vault::copy(slot + URL, p, m);
    save(slot + SIZE, m);
    download(p, m, slot + BODY, true)
}
