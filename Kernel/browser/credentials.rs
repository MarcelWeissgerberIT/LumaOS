//! WebAuthn requests are pinned to a broker-owned HTTPS document and
//! copied at review time. Never use an address draft or a fresh packet
//! from the confirm event. No credential lookup occurs before approval.
use super::*;
const WORK: u64 = 0xcd1a_0000;
const RESPONSE: u64 = WORK + 0x5000;
const PENDING: u64 = WORK + 0x6000;
pub(super) const BYTES: u64 = 7 * 4096;
const UNTIL: u64 = 8;
const DATA: u64 = 16;

fn slot(ptr: u64) -> u64 {
    PENDING + ((ptr - RECORDS) >> 2)
}

pub(super) fn clear(ptr: u64) {
    vault::clear(slot(ptr), 1024);
}

pub(super) fn purge() {
    vault::clear(WORK, BYTES);
}

fn current(proc: &Program) -> u64 {
    let d = proc.page(0);
    let doc = at(d + WEB_PROOF);
    let tab = at(proc.page(8));
    if doc == 0
        || tab >= 3
        || at(d + WEB_DOCS + tab * 8) != doc
        || at(d + WEB_PENDING) != 0
        || !net::online()
        || !lumafs::encrypted()
    {
        return 0;
    }
    let ptr = record(doc);
    if ptr == 0
        || oauth::ready(ptr + FLOW)
        || !starts(
            ptr + 16,
            at(ptr + 8),
            b"https://\0" as *const _ as u64,
            false,
        )
    {
        return 0;
    }
    ptr
}

pub fn auth_prompt(proc: &Program, kind: u64, n: u64) -> bool {
    let ptr = current(proc);
    if ptr == 0 {
        return false;
    }
    clear(ptr);
    let source = proc.page(WEB_POST_PAGE);
    let shown = proc.page(WEB_URL_PAGE);
    if (kind != 1 && kind != 2) || at(source) != kind || n < 9 || n > at(ptr + 8) {
        return false;
    }
    let url = ptr + 16;
    let mut i = 0u64;
    while i < at(ptr + 8) {
        let c = get(url + i);
        if i >= 8 && (c == 47 || c == 63 || c == 35) {
            break;
        }
        if i >= n || get(shown + i) != c {
            return false;
        }
        i = i + 1;
    }
    if i != n {
        return false;
    }
    let p = slot(ptr);
    save(p, at(ptr));
    let timeout = at(source + 40);
    let ms = if timeout == 0 || timeout > 90000 {
        90000u64
    } else {
        timeout
    };
    save(
        p + UNTIL,
        pulse::now() + crate::paint::div(pulse::hz() * ms, 1000),
    );
    vault::copy(p + DATA, source, WEB_AUTH_BYTES);
    true
}

pub fn auth_finish(proc: &Program, approved: bool) -> u64 {
    let page = proc.page(WEB_POST_PAGE);
    vault::clear(page, 4096);
    let ptr = current(proc);
    if ptr == 0 {
        return 0;
    }
    let p = slot(ptr);
    if !approved || at(p) != at(ptr) || pulse::now() >= at(p + UNTIL) {
        clear(ptr);
        return 0;
    }
    vault::copy(RESPONSE, p + DATA, WEB_AUTH_BYTES);
    let deadline = at(p + UNTIL);
    clear(ptr);
    let n = authenticator::perform(ptr + 16, at(ptr + 8), RESPONSE, WORK, deadline);
    if n > 0 && n <= 4096 {
        vault::copy(page, RESPONSE, n);
    }
    vault::clear(RESPONSE, 4096);
    if n <= 4096 {
        n
    } else {
        0
    }
}
