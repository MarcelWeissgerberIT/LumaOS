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
const PROFILE: u64 = 48;
const HOPS: u64 = 56;
const CALLBACK: u64 = 64;
const STATE: u64 = 576;
const STATE_LIMIT: u64 = 1024;
const REQUEST: u64 = 1024;
// The 3072-byte record holds the full request during review. Once approved,
// only the decoded state needs to survive across provider documents.
pub(super) const BYTES: u64 = REQUEST + net::AUTH_URL;
// Reuse the job's POST page only after any payload was wiped. These two
// disjoint buffers never enter the document record or the EL0 address bar.
const DECODED: u64 = POST_BODY - FLOW;
const REDIRECT: u64 = DECODED + net::AUTH_URL;
#[path = "providers.rs"]
mod providers;
use self::providers::token;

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
fn decode(mut p: u64, end: u64, dst: u64, limit: u64) -> u64 {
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
        if c < 32 || c > 126 || i >= limit {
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
// RFC 6749 §3.1.2. A registered callback may already carry application
// routing fields. Keep its exact spelling for the return GET but never
// expose the query to the address bar, scripts or history. Limit
// the keys to single-use routing selectors, with no URL-valued parameters
// and no overlap with OAuth response fields. The query has already been
// decoded once as part of redirect_uri. Do not decode its values again.
fn route(p: u64, n: u64, profile: u64) -> u64 {
    let end = p + n;
    let q = until(p, end, 63);
    if n > URL_LIMIT || !endpoint(p, q - p) {
        return 0;
    }
    if q == end {
        return n;
    }
    let mut name = q + 1;
    let mut seen = 0u64;
    loop {
        let stop = until(name, end, 38);
        let eq = until(name, stop, 61);
        if eq == stop || !token(eq + 1, stop - eq - 1, false) {
            return 0;
        }
        let k = eq - name;
        let bit = if starts(name, k, b"provider\0" as *const _ as u64, true) {
            1u64
        } else if starts(name, k, b"tenant\0" as *const _ as u64, true) {
            2
        } else if starts(name, k, b"locale\0" as *const _ as u64, true) {
            4
        } else if starts(name, k, b"connection\0" as *const _ as u64, true) {
            8
        } else if providers::selector(profile, name, k, eq + 1, stop - eq - 1) {
            16
        } else {
            return 0;
        };
        if seen & bit != 0 {
            return 0;
        }
        seen = seen | bit;
        // Do not mix provider selectors, regardless of parameter order.
        if seen & 16 != 0 && seen & (1 | 8) != 0 {
            return 0;
        }
        if stop == end {
            return q - p;
        }
        name = stop + 1;
    }
}
// A literal '+' is a space after form decoding, so clients carrying
// standard Base64 must escape it as %2B. Keep delimiters out and allow
// at most two trailing padding characters in a state or Google nonce.
fn opaque(value: u64, n: u64) -> bool {
    if n < 16 || n > STATE_LIMIT {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = get(value + i);
        if c == 61 {
            return n - i == 1 || (n - i == 2 && get(value + i + 1) == 61);
        }
        if c != 43 && c != 47 && !token(value + i, 1, false) {
            return false;
        }
        i = i + 1;
    }
    true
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
        let k = eq - p;
        let is_state = starts(p, k, b"state\0" as *const _ as u64, true);
        let limit = if is_state { STATE_LIMIT } else { URL_LIMIT };
        let n = decode(eq + 1, stop, value, limit);
        if n == 0 {
            return false;
        }
        let bit = if is_state {
            if !opaque(value, n) {
                return false;
            }
            if request {
                // The record can move while the user reviews the endpoints.
                // Keep offsets into the immutable request, never pointers.
                save(f + STATE, eq + 1 - (f + REQUEST));
                save(f + STATE_LEN, stop - eq - 1);
            } else if n != at(f + STATE_LEN) || !same(value, f + STATE, n) {
                return false;
            }
            1u64
        } else if !request {
            providers::response(at(f + PROFILE), p, k, value, n)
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
            if route(value, n, at(f + PROFILE)) == 0 {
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
        } else if starts(p, k, b"nonce\0" as *const _ as u64, true)
            && (token(value, n, false)
                || (at(f + PROFILE) == providers::GOOGLE && opaque(value, n)))
        {
            128
        } else {
            providers::option(at(f + PROFILE), p, k, value, n)
        };
        if bit == 0 || seen & bit != 0 {
            return false;
        }
        seen = seen | bit;
        p = stop + 1;
    }
    if request {
        // GitHub defaults to the authorization code grant. If supplied,
        // response_type must still be "code". All profiles require S256.
        let required = if at(f + PROFILE) == providers::GITHUB {
            61u64
        } else {
            63
        };
        seen & required == required
    } else {
        providers::complete(seen)
    }
}

pub(super) fn ready(f: u64) -> bool {
    at(f + STAGE_ID) == REVIEW && at(f + EXPIRES) > net::time()
}
pub(super) fn provider(f: u64) -> bool {
    at(f + STAGE_ID) == PROVIDER
}
// A provider can offer a link to select an account or a GET form before
// the consent screen. The broker has checked the old document's token and
// HTTPS origin. Never duplicate a permit, extend its lifetime or transfer
// it on a subresource request. A pending review cannot be resumed here.
pub(super) fn resume_get(slot: u64, source: u64, url: u64, n: u64) {
    let f = source + FLOW;
    if provider(f)
        && at(f + EXPIRES) > net::time()
        && until(url, url + n, 35) == url + n
        && endpoint(url, until(url, url + n, 63) - url)
    {
        vault::copy(slot + FLOW, f, BYTES);
        vault::clear(f, BYTES);
        say!(b"ZUNDER OAUTH CONTINUE\r\n\0");
    }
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
    if q == p + n && at(slot + METHOD) == WEB_POST {
        // An ordinary form redirect to another origin remains inert.
        return page;
    }
    let profile = providers::identify(p, q - p);
    save(f + PROFILE, profile);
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
    if profile == providers::GOOGLE {
        say!(b"ZUNDER OAUTH GOOGLE\r\n\0");
    } else if profile == providers::GITHUB {
        say!(b"ZUNDER OAUTH GITHUB\r\n\0");
    }
    save(f + REQUEST_LEN, n);
    save(f + ENDPOINT_LEN, q - p);
    save(f + EXPIRES, net::time() + 600);
    save(f + STAGE_ID, REVIEW);
    let dst = slot + BODY;
    vault::copy(dst, p, q - p);
    set(dst + (q - p), 10);
    let callback = f + CALLBACK;
    let visible = until(callback, callback + at(f + CALLBACK_LEN), 63) - callback;
    vault::copy(dst + (q - p) + 1, callback, visible);
    say!(b"ZUNDER OAUTH REVIEW\r\n\0");
    Page {
        status: WEB_REVIEW_CODE,
        n: q - p + 1 + visible,
    }
}
pub(super) fn authorize(slot: u64) -> Page {
    let f = slot + FLOW;
    if at(f + EXPIRES) <= net::time() {
        return blocked();
    }
    // Move the approved URL into this job's private redirect workspace.
    // STATE can now replace part of the old request without modifying it.
    let p = f + REDIRECT;
    let size = at(f + REQUEST_LEN);
    let start = at(f + STATE);
    let len = at(f + STATE_LEN);
    if size > net::AUTH_URL || start >= size || len > size - start {
        return blocked();
    }
    vault::copy(p, f + REQUEST, size);
    vault::clear(f + REQUEST, net::AUTH_URL);
    let n = decode(p + start, p + start + len, f + STATE, STATE_LIMIT);
    if n < 16 {
        vault::clear(p, net::AUTH_URL);
        return blocked();
    }
    save(f + STATE_LEN, n);
    // WEB_AUTHORIZE describes the approval action. The wire method of the
    // reviewed request is GET, with provider-specific redirect checks.
    save(slot + METHOD, 0);
    let page = download(p, size, slot + BODY, true);
    vault::clear(p, net::AUTH_URL);
    page
}
// A 302 or 303 can end a provider POST. A method-preserving redirect
// requires an existing GET and can never authorize a cross-origin return.
pub(super) fn finish(slot: u64, mut status: u64) -> Page {
    let f = slot + FLOW;
    let p = f + REDIRECT;
    let k = at(f + CALLBACK_LEN);
    let callback = f + CALLBACK;
    let visible = until(callback, callback + k, 63) - callback;
    let delimiter = if visible == k { 63u64 } else { 38 };
    let mut n: u64;
    let mut automatic = 0u64;
    loop {
        if at(f + EXPIRES) <= net::time() || at(CANCEL) != 0 {
            return blocked();
        }
        let ordinary = status == 302 || status == 303;
        if !ordinary && (at(slot + METHOD) != 0 || !net::redirect_status(status)) {
            return blocked();
        }
        n = net::navigation_location(p);
        if k == 0 || n == 0 || until(p, p + n, 35) != p + n {
            return blocked();
        }
        if k < n && get(p + k) == delimiter && same(p, callback, k) {
            if ordinary {
                break;
            }
            return blocked();
        }
        let path = until(p, p + n, 63) - p;
        if automatic >= 4
            || at(f + HOPS) >= 16
            || !endpoint(p, path)
            || !net::same_origin(slot + URL, at(slot + SIZE), p, n)
        {
            return blocked();
        }
        // Only the path is visible to the document and history. Keep
        // encoded return paths and provider continuation values private.
        save(f + HOPS, at(f + HOPS) + 1);
        automatic = automatic + 1;
        vault::copy(slot + URL, p, path);
        save(slot + SIZE, path);
        // A successful POST has already been wiped by the loader. Mark
        // this step as a GET before parsing any subsequent response.
        save(slot + METHOD, 0);
        save(slot + PAYLOAD, 0);
        say!(b"ZUNDER OAUTH STEP\r\n\0");
        let page = download(p, n, slot + BODY, true);
        vault::clear(p, net::AUTH_URL);
        status = page.status;
        if !net::redirect_status(status) {
            return page;
        }
    }
    if !parameters(f, p + k + 1, p + n, false) {
        return blocked();
    }
    save(slot + CROSS, 1);
    vault::copy(slot + URL, callback, visible);
    save(slot + SIZE, visible);
    // Drop the permit and decoded scratch before yielding. Only this
    // callback GET needs the original encoded URL in REDIRECT.
    vault::clear(f, REDIRECT);
    // The verified 302/303 has ended the provider action. Report the new
    // request's actual method to the HTTP parser, even when the previous
    // action was a confirmed consent POST. No body can be replayed.
    save(slot + METHOD, 0);
    save(slot + PAYLOAD, 0);
    say!(b"ZUNDER OAUTH RETURN\r\n\0");
    // A framework may still have to establish the session and choose
    // a tenant or locale before serving the final document. This phase
    // has no OAuth permit. Only follow bounded app-local GETs without
    // grant parameters. Preserve the cross-site cookie restrictions.
    let mut remaining = 4u64;
    loop {
        let page = download(p, n, slot + BODY, true);
        vault::clear(p, net::AUTH_URL);
        if !net::redirect_status(page.status) || at(CANCEL) != 0 {
            return page;
        }
        if remaining == 0 {
            return blocked();
        }
        // Resolve relative paths against the last application GET, never
        // against the provider URL. Recheck every target before fetching.
        n = net::navigation_location(p);
        // Provider selectors belong only to the registered callback.
        let path = route(p, n, 0);
        if path == 0 || !net::same_origin(slot + URL, at(slot + SIZE), p, n) {
            return blocked();
        }
        remaining = remaining - 1;
        vault::copy(slot + URL, p, path);
        save(slot + SIZE, path);
    }
}
