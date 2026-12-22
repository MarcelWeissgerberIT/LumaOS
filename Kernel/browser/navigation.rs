//! Ordinary desktop HTTPS document GETs only. Redirects belong to one
//! cancellable job, so history, origin proof and TLS state are committed
//! together after the final response.
use super::*;

const LIMIT: u64 = 5;
const ENTRY: u64 = URL_LIMIT + 8;

fn stop(p: u64, mut i: u64, n: u64, slash: bool) -> u64 {
    while i < n && get(p + i) != 63 && get(p + i) != 35 && (!slash || get(p + i) != 47) {
        i = i + 1;
    }
    i
}

// Remove literal dot segments without decoding percent escapes or changing
// the query. A path is never allowed to backtrack into the authority.
fn normalize(p: u64, n: u64) -> u64 {
    let root = stop(p, 8, n, true);
    let end = stop(p, root, n, false);
    let mut i = root;
    let mut out = root;
    while i < end {
        let next = stop(p, i + 1, end, true);
        let size = next - i;
        if (size == 2 || (size == 3 && get(p + i + 2) == 46)) && get(p + i + 1) == 46 {
            if size == 3 {
                while out > root {
                    out = out - 1;
                    if get(p + out) == 47 {
                        break;
                    }
                }
            }
            if next == end {
                set(p + out, 47);
                out = out + 1;
            }
        } else {
            vault::copy(p + out, p + i, size);
            out = out + size;
        }
        i = next;
    }
    vault::copy(p + out, p + end, n - end);
    out + n - end
}

fn visited(mut cursor: u64, end: u64, url: u64, size: u64) -> bool {
    while cursor < end {
        if at(cursor) == size {
            let mut j = 0u64;
            while j < size && get(cursor + 8 + j) == get(url + j) {
                j = j + 1;
            }
            if j == size {
                return true;
            }
        }
        cursor = cursor + ENTRY;
    }
    false
}

fn blocked() -> Page {
    say!(b"ZUNDER REDIRECT BLOCKED\r\n\0");
    Page { status: 13, n: 0 }
}

pub(super) fn follow(slot: u64, mut page: Page) -> Page {
    // A GET has no outgoing payload. Use its private 4096-byte POST page
    // for five exact 520-byte checks. The empty body of each 3xx reply
    // holds the next candidate until the following request overwrites it.
    let first = slot + POST_BODY;
    let url = slot + URL;
    let p = slot + BODY;
    let mut cursor = first;
    while at(CANCEL) == 0 && net::redirect_status(page.status) {
        let n = net::navigation_location(p);
        if n == 0 {
            return blocked();
        }
        let current = at(slot + SIZE);
        let cross = !net::same_origin(url, current, p, n);
        if cross && stop(p, 8, n, false) < n {
            // A cross-origin URL carrying an opaque query could start an
            // authorization. Only the pre-existing OAuth broker can approve
            // that transition. It must see the original, unmodified URL.
            if page.status == 302 || page.status == 303 {
                return oauth::review(slot, page);
            }
            return blocked();
        }
        if cursor >= first + LIMIT * ENTRY
            || !valid(p, n)
            || !starts(p, n, b"https://\0" as *const _ as u64, false)
            || !net::same_origin(p, n, p, n)
        {
            return blocked();
        }
        let len = normalize(p, n);
        save(cursor, current);
        vault::copy(cursor + 8, url, current);
        cursor = cursor + ENTRY;
        if visited(first, cursor, p, len) {
            return blocked();
        }
        if cross {
            save(slot + CROSS, 1);
        }
        vault::copy(url, p, len);
        save(slot + SIZE, len);
        say!(b"ZUNDER HTTPS REDIRECT\r\n\0");
        page = download(url, len, p, true);
    }
    page
}
