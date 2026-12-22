//! CPU 0 owns the one network transport. Hand control back to the event loop
//! during DNS, socket waits and long TLS calculations. Each queued operation
//! owns copies of its URL and response, never a pointer into an EL0 process.
use super::*;
use crate::{pulse, pulse_resources, vault};

const DESKTOP: u64 = 0xcd05_0000;
const WORKER: u64 = DESKTOP + 8;
const ACTIVE: u64 = DESKTOP + 16;
const RUNNING: u64 = DESKTOP + 24;
const CANCEL: u64 = DESKTOP + 32;
const DEADLINE: u64 = DESKTOP + 40;
const SERIAL: u64 = DESKTOP + 48;
const FIRST: u64 = 0xcd06_0000;
const STRIDE: u64 = BODY_LIMIT + 8192;
const END: u64 = FIRST + 3 * STRIDE;
const STACK: u64 = 0xcd14_0000;
const TOP: u64 = STACK + 0x40000;

// A zero ticket marks an empty slot. ORDER is a monotonic FIFO sequence.
const ORDER: u64 = 8;
const SIZE: u64 = 16;
const HTTPS: u64 = 24;
const DONE: u64 = 32;
const STATUS: u64 = 40;
const COUNT: u64 = 48;
const KIND: u64 = 56;
const ORIGIN: u64 = 64;
const REMAIN: u64 = 72;
const ENCODING: u64 = 80;
const CONTENT_TYPE: u64 = 112;
const URL: u64 = 128;
pub fn api_type() -> u64 {
    if api_active() {
        at(at(ACTIVE) + CONTENT_TYPE)
    } else {
        0
    }
}
// Four records let one tab replace its current document atomically.
// URLs here were authorized by a real foreground navigation.
const RECORDS: u64 = DESKTOP + 4096;
const RECORD_END: u64 = RECORDS + 4 * 4096;
const FLOW: u64 = 1024;
#[path = "credentials.rs"]
mod credentials;
#[path = "navigation.rs"]
mod navigation;
#[path = "oauth.rs"]
mod oauth;
pub use self::credentials::{auth_finish, auth_prompt};
pub fn api_active() -> bool {
    let slot = at(ACTIVE);
    slot != 0 && at(slot + KIND) == WEB_FETCH_KIND
}
const CROSS: u64 = 104;
pub fn document_get() -> bool {
    let slot = at(ACTIVE);
    slot != 0 && at(slot + KIND) == 0 && at(slot + METHOD) == 0 && at(slot + HTTPS) != 0
}
// Only the OAuth broker can consume a relative Location after a provider
// form. The HTTP parser has already restricted POST to 302 and 303.
pub fn provider_post() -> bool {
    let slot = at(ACTIVE);
    slot != 0
        && at(slot + KIND) == 0
        && at(slot + METHOD) == WEB_POST
        && at(slot + HTTPS) != 0
        && oauth::provider(slot + FLOW)
}
pub fn cross_site() -> bool {
    let slot = at(ACTIVE);
    slot != 0 && at(slot + CROSS) != 0
}
const METHOD: u64 = 88;
const PAYLOAD: u64 = 96;
const POST_BODY: u64 = 4096;
const BODY: u64 = 8192;

fn at(p: u64) -> u64 {
    unsafe { read(p) }
}
fn save(p: u64, v: u64) {
    unsafe { write(p, v) }
}

// Do not consume ESP-AT response bytes in the idle-status poll while
// a request owns the serial port.
pub fn busy() -> bool {
    at(ACTIVE) != 0
}

pub fn ram_bytes() -> u64 {
    (RECORD_END - DESKTOP) + (END - FIRST) + (TOP - STACK) + credentials::BYTES
}

pub fn init() {
    credentials::purge();
    net::clear_cookies();
    vault::clear(DESKTOP, RECORD_END - DESKTOP);
    vault::clear(FIRST, END - FIRST);
    vault::clear(STACK, TOP - STACK);
}

// The two private stacks obey the kernel's soft-float AAPCS64. Save all
// nonvolatile registers and an explicit continuation. No user-provided
// value is used as a PC or SP. Neither context migrates between CPUs.
#[inline(never)]
unsafe fn switch(from: u64, to: u64) {
    asm!(
        "sub sp, sp, #112",
        "stp x19,x20,[sp,#0]", "stp x21,x22,[sp,#16]",
        "stp x23,x24,[sp,#32]", "stp x25,x26,[sp,#48]",
        "stp x27,x28,[sp,#64]", "stp x29,x30,[sp,#80]",
        "adr x9, 2f", "str x9,[sp,#96]",
        "mov x9, sp", "str x9,[x0]", "ldr x9,[x1]", "mov sp,x9",
        "ldp x19,x20,[sp,#0]", "ldp x21,x22,[sp,#16]",
        "ldp x23,x24,[sp,#32]", "ldp x25,x26,[sp,#48]",
        "ldp x27,x28,[sp,#64]", "ldp x29,x30,[sp,#80]",
        "ldr x9,[sp,#96]", "add sp,sp,#112", "br x9", "2:",
        in("x0")from, in("x1")to, clobber_abi("C")
    );
}

// Terminal and boot-time calls use the same transport synchronously.
pub fn cooperate() -> bool {
    if at(RUNNING) == 0 {
        return false;
    }
    if at(CANCEL) == 0 && pulse::now() >= at(DEADLINE) {
        unsafe {
            switch(WORKER, DESKTOP);
        }
    }
    at(CANCEL) != 0
}

extern "C" fn work() -> ! {
    let slot = at(ACTIVE);
    let provider = oauth::provider(slot + FLOW);
    let mut page = if at(slot + METHOD) == WEB_AUTHORIZE {
        oauth::authorize(slot)
    } else if at(slot + METHOD) == WEB_POST {
        let n = net::submit(
            slot + URL,
            slot + SIZE,
            slot + BODY,
            slot + POST_BODY,
            at(slot + PAYLOAD),
            !provider && !api_active(),
        );
        vault::clear(slot + POST_BODY, WEB_POST_LIMIT);
        Page {
            n,
            status: net::status(),
        }
    } else {
        download(
            slot + URL,
            at(slot + SIZE),
            slot + BODY,
            at(slot + HTTPS) != 0,
        )
    };
    let kind = at(slot + KIND);
    // Both paths use the HTTP parser's GET rules. Only ordinary
    // navigation can follow a redirect outside the current origin.
    if !provider && document_get() && net::redirect_status(page.status) {
        page = navigation::follow(slot, page);
    } else if kind == 0
        && at(slot + HTTPS) != 0
        && at(CANCEL) == 0
        && net::redirect_status(page.status)
    {
        if provider {
            page = oauth::finish(slot, page.status);
        } else if at(slot + METHOD) == WEB_POST {
            // A confirmed form submission may begin sign-in. Fetch and
            // subresources never enter this document-only branch.
            page = oauth::review(slot, page);
        }
    }
    net::forget_headers();
    if kind == WEB_FETCH_KIND {
        // Preserve the HTTP error status on a filtered body. An absent
        // response, a redirect or an unusable success rejects the promise.
        let error = net::api_error(page.status);
        let success = net::api_success(page.status);
        let readable = net::mime() == kind && (net::gzip() || page.n <= WEB_FETCH_LIMIT);
        if (!error && !success && page.status != 204) || (success && !readable) {
            page.status = 7;
            page.n = 0;
        } else if page.status == 204 || !readable {
            page.n = 0;
        }
    } else if kind != 0 && page.status == 200 && (net::mime() != kind || page.n == 0) {
        page.status = 7;
        page.n = 0;
    }
    save(slot + COUNT, page.n);
    save(slot + STATUS, page.status);
    let mut encoding = 0u64;
    if page.n != 0 && net::online() && page.status != WEB_REVIEW_CODE {
        if net::gzip() {
            encoding = WEB_GZIP;
        }
        if kind == 0 && page.status == 200 && net::latin1() {
            encoding = encoding | WEB_LATIN1;
        }
    }
    save(slot + ENCODING, encoding);
    save(slot + DONE, 1);
    unsafe {
        switch(WORKER, DESKTOP);
    }
    crate::fail(0x753)
}

fn step(slot: u64) {
    if at(ACTIVE) == 0 {
        save(ACTIVE, slot);
        save(WORKER, TOP - 112);
        save(TOP - 16, work as *const () as u64);
    }
    let previous = pulse_resources::enter(WEB_PROCESS);
    save(DEADLINE, pulse::now() + (pulse::hz() >> 9));
    save(RUNNING, 1);
    unsafe {
        switch(DESKTOP, WORKER);
    }
    save(RUNNING, 0);
    pulse_resources::leave(previous);
    if at(slot + DONE) != 0 {
        save(ACTIVE, 0);
        vault::clear(STACK, TOP - STACK);
    }
}

fn live(d: u64, t: u64) -> bool {
    d != 0 && (at(d + WEB_LIVE) == t || at(d + WEB_LIVE + 8) == t || at(d + WEB_LIVE + 16) == t)
}
fn record(token: u64) -> u64 {
    let mut ptr = RECORDS;
    while ptr < RECORD_END {
        if at(ptr) == token {
            return ptr;
        }
        ptr = ptr + 4096;
    }
    0
}
fn bind(slot: u64) -> u64 {
    let ptr = record(0);
    let token = at(slot + ORDER);
    if ptr == 0 || token == 0 {
        return 0;
    }
    let n = at(slot + SIZE);
    save(ptr, token);
    save(ptr + 8, n);
    vault::copy(ptr + 16, slot + URL, n);
    if at(slot + FLOW) != 0 {
        vault::copy(ptr + FLOW, slot + FLOW, oauth::BYTES);
    }
    token
}
fn prune(d: u64, all: bool) {
    if all {
        credentials::purge();
    }
    let mut ptr = RECORDS;
    while ptr < RECORD_END {
        let t = at(ptr);
        if all || (t != 0 && at(ptr + FLOW) != 0 && at(ptr + FLOW) <= net::time()) {
            vault::clear(ptr + FLOW, oauth::BYTES);
        }
        if t != 0
            && (d == 0
                || (at(d + WEB_DOCS) != t
                    && at(d + WEB_DOCS + 8) != t
                    && at(d + WEB_DOCS + 16) != t))
        {
            credentials::clear(ptr);
            vault::clear(ptr, 4096);
        }
        ptr = ptr + 4096;
    }
    let mut slot = FIRST;
    while slot < END {
        let t = at(slot);
        if t != 0 && (all || !live(d, t)) {
            if at(ACTIVE) == slot {
                // Resume once for transport cleanup (including any pending
                // TX completion). While cancelled cooperate never suspends.
                save(CANCEL, 1);
                step(slot);
                save(CANCEL, 0);
            }
            vault::clear(slot, STRIDE);
            say!(b"ZUNDER CANCEL\r\n\0");
        }
        slot = slot + STRIDE;
    }
}
pub fn cancel() {
    prune(0, true);
    net::clear_cookies();
}
// Closing a window and disconnecting cancel jobs but preserve already
// committed page origins for explicit reactivation on the same document.
pub fn stop(proc: &Program) {
    if proc.page(0) == 0 {
        cancel();
        return;
    }
    let d = proc.page(0);
    prune(d, true);
    net::clear_cookies();
}

pub fn enqueue(proc: &Program, t: u64, n: u64) -> u64 {
    queue(proc, t, n, 0, 0, 0)
}
pub fn post(proc: &Program, t: u64, n: u64) -> u64 {
    let d = proc.page(0);
    let len = at(d + WEB_POST_LEN);
    let proof = at(d + WEB_PROOF);
    if proof == 0 || !net::online() || len > WEB_POST_LIMIT {
        return 7;
    }
    queue(proc, t, n, WEB_POST, proof, 0)
}
pub fn asset(proc: &Program, kind: u64, token: u64, budget: u64) -> u64 {
    let d = proc.page(0);
    if !(kind == 1 || kind == 2 || kind == 3)
        || token == 0
        || budget == 0
        || !net::online()
        || at(d + WEB_KIND) != kind
        || at(d + WEB_PROOF) != token
    {
        return 7;
    }
    queue(proc, at(d + ARG), at(d + LEN), kind, token, budget - 1)
}
pub fn approved(proc: &Program, t: u64, n: u64, op: u64) -> u64 {
    let proof = at(proc.page(0) + WEB_PROOF);
    if proof == 0 || !net::online() || !(op == WEB_AUTHORIZE || op == WEB_FETCH_API) {
        return 7;
    }
    queue(
        proc,
        t,
        n,
        if op == WEB_AUTHORIZE {
            WEB_AUTHORIZE
        } else {
            WEB_FETCH_KIND
        },
        proof,
        0,
    )
}
fn queue(proc: &Program, t: u64, n: u64, kind: u64, token: u64, left: u64) -> u64 {
    let d = proc.page(0);
    let posting = kind == WEB_POST;
    let authorize = kind == WEB_AUTHORIZE;
    // The guest supplies an enum, never a header. A nonzero type is a
    // POST even for a zero-byte body. Only confirmed API requests use it.
    let content_type = if kind == WEB_FETCH_KIND {
        at(d + WEB_FETCH_TYPE)
    } else {
        0u64
    };
    if kind == WEB_FETCH_KIND
        && (content_type > 3
            || at(d + WEB_POST_LEN) > 1024
            || (content_type == 0 && at(d + WEB_POST_LEN) != 0))
    {
        return 7;
    }
    let url = proc.page(if kind == 0 || posting || authorize {
        2
    } else {
        WEB_URL_PAGE
    });
    if t == 0 || at(d + WEB_PENDING) != t || !live(d, t) || !valid(url, n) {
        return 2;
    }
    let secure = starts(url, n, b"https://\0" as *const _ as u64, false);
    if (posting || authorize || kind == WEB_FETCH_KIND) && !secure {
        return 7;
    }
    if !secure && !starts(url, n, b"http://\0" as *const _ as u64, false) {
        return 2;
    }
    prune(d, false);
    if kind != 0 {
        let ptr = record(token);
        if ptr == 0
            || (authorize && !oauth::ready(ptr + FLOW))
            || (!authorize && oauth::ready(ptr + FLOW))
            || !net::same_origin(ptr + 16, at(ptr + 8), url, n)
        {
            return 7;
        }
    }
    let mut free = 0u64;
    let mut slot = FIRST;
    while slot < END {
        if at(slot) == t {
            return 7;
        }
        if at(slot) == 0 {
            free = slot;
        }
        slot = slot + STRIDE;
    }
    if free == 0 {
        return 7;
    }
    save(SERIAL, at(SERIAL) + 1);
    save(free, t);
    save(free + ORDER, at(SERIAL));
    if kind == 0 {
        let prior = at(d + WEB_PROOF);
        let source = record(prior);
        if prior != 0 && (source == 0 || !net::same_origin(source + 16, at(source + 8), url, n)) {
            save(free + CROSS, 1);
        } else if prior != 0 && secure {
            oauth::resume_get(free, source, url, n);
        }
    }
    if posting || content_type != 0 {
        save(free + CONTENT_TYPE, content_type);
        let length = at(d + WEB_POST_LEN);
        vault::copy(free + POST_BODY, proc.page(WEB_POST_PAGE), length);
        save(free + METHOD, WEB_POST);
        save(free + PAYLOAD, length);
    }
    save(free + KIND, if posting || authorize { 0 } else { kind });
    save(free + ORIGIN, token);
    save(free + REMAIN, left);
    save(free + SIZE, n);
    save(free + HTTPS, if secure { 1 } else { 0 });
    vault::copy(free + URL, url, n);
    if authorize || posting {
        let flow = record(token) + FLOW;
        if authorize || oauth::provider(flow) {
            // Move the one-shot permit to this job before yielding the CPU.
            vault::copy(free + FLOW, flow, oauth::BYTES);
            vault::clear(flow, oauth::BYTES);
        }
        if authorize {
            save(free + METHOD, WEB_AUTHORIZE);
            oauth::activate(free);
        }
    }
    say!(b"ZUNDER QUEUED\r\n\0");
    0
}

// Status zero is private to the broker and never sent to the app.
pub fn poll(proc: &Program) -> Page {
    let d = proc.page(0);
    prune(d, false);
    let mut next = at(ACTIVE);
    if next == 0 {
        let mut slot = FIRST;
        while slot < END {
            if at(slot) != 0
                && at(slot + DONE) == 0
                && (next == 0 || at(slot + ORDER) < at(next + ORDER))
            {
                next = slot;
            }
            slot = slot + STRIDE;
        }
    }
    if next != 0 {
        step(next);
    }
    let mut slot = FIRST;
    while slot < END {
        if at(slot) != 0 && at(slot + DONE) != 0 && at(slot) == at(d + WEB_PENDING) {
            let secure =
                at(slot + HTTPS) != 0 && at(slot + STATUS) >= 100 && at(slot + STATUS) <= 599;
            let status = at(slot + STATUS);
            let page = Page {
                n: at(slot + COUNT),
                status: if status == 0 { 4 } else { status },
            };
            let kind = at(slot + KIND);
            save(d + WEB_ENCODING, at(slot + ENCODING));
            save(d + WEB_KIND, kind);
            if kind != 0 {
                save(d + WEB_PROOF, at(slot + ORIGIN));
                save(d + WEB_LEFT, at(slot + REMAIN));
                transfer(proc, slot + BODY, page.n, WEB_BUFFER);
                if kind == WEB_FETCH_KIND {
                    say!(b"ZUNDER FETCH RESPONSE\r\n\0");
                } else if page.status == 200 {
                    if kind == 1 {
                        say!(b"ZUNDER IMAGE RECEIVED\r\n\0");
                    } else if kind == 3 {
                        say!(b"ZUNDER CSS RECEIVED\r\n\0");
                    } else {
                        say!(b"ZUNDER SCRIPT RECEIVED\r\n\0");
                    }
                } else {
                    say!(b"ZUNDER ASSET REFUSED\r\n\0");
                }
                vault::clear(slot, STRIDE);
                return page;
            }
            save(
                d + WEB_PROOF,
                if (page.status == 200 || page.status == WEB_REVIEW_CODE) && net::online() {
                    bind(slot)
                } else {
                    0
                },
            );
            vault::copy(proc.page(2), slot + URL, at(slot + SIZE));
            save(d + LEN, at(slot + SIZE));
            save(d + TLS_OK, if secure { 1 } else { 0 });
            deliver(proc, slot + BODY, page.n);
            vault::clear(slot, STRIDE);
            report(&page, secure);
            return page;
        }
        slot = slot + STRIDE;
    }
    Page { n: 0, status: 0 }
}
