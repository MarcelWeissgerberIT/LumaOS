//! Ein einmaliger Auftrag aus dem Startprotokoll. Nur der geprüfte ARM64-
//! Build darf die Identität lesen. Keine Freigaben an --run-app vererben.
use super::*;
const BASE: u64 = 0xcd800000;
const MODE: u64 = BASE + 8;
const AUTH: u64 = BASE + 4096;
const KEY: u64 = BASE + 0x10000;
const PROJECT: u64 = BASE + 0x100000;
const CA: u64 = BASE + 0x400000;
const ENABLED: u64 = BASE + 64;
const LEN: u64 = BASE + 72;
const OFFSET: u64 = BASE + 80;
const DIGEST: u64 = BASE + 96;
const CAP: u64 = 32752;
const SAVED: u64 = BASE + 0x20000;
const OLD_LEN: u64 = BASE + 136;
fn r(p: u64) -> u64 {
    unsafe { read(p) }
}
fn w(p: u64, x: u64) {
    unsafe { write(p, x) }
}
pub(super) fn active() -> bool {
    r(ENABLED) == 1
}
pub(super) fn interactive() -> bool {
    active() && (r(MODE) == 1 || r(MODE) == 5)
}
pub(super) fn online() -> bool {
    active() && r(BASE + 16) == 1
}
pub(super) fn epoch() -> u64 {
    if active() {
        r(BASE + 24)
    } else {
        0
    }
}
pub(super) fn login() -> bool {
    active() && r(MODE) == 2
}
fn length(p: u64) -> u64 {
    let mut n = 0u64;
    while get(p + n) != 0 {
        n = n + 1;
    }
    n
}
pub(super) fn environment(top: u64, va: u64, list: u64) -> u64 {
    if !active() {
        return list;
    }
    let mut s=b"TERM=xterm-256color\0LANG=C.UTF-8\0COLORTERM=truecolor\0PWD=/project\0RUST_MIN_STACK=4194304\0SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt\0CODEX_HOME=/home/luma/.codex\0\0" as *const _ as u64;
    let mut at = 0u64;
    let mut p = list;
    while get(s) != 0 {
        let n = length(s) + 1;
        vault::copy(top - 1600 + at, s, n);
        w(p, va - 1600 + at);
        p = p + 8;
        s = s + n;
        at = at + n;
    }
    p
}
fn approved(src: u64, n: u64, args: u64, len: u64) -> bool {
    let command = match r(MODE) {
        1 => b"codex --no-daemon\0" as *const _ as u64,
        2 => b"codex login --with-api-key\0" as *const _ as u64,
        3 => b"codex login status\0" as *const _ as u64,
        4 => b"codex logout\0" as *const _ as u64,
        5 => b"codex login --device-auth\0" as *const _ as u64,
        _ => return false,
    };
    if len != length(command) || !equal(args, command, len) || n != 309405088 {
        return false;
    }
    crate::net::digest(src, n, DIGEST);
    equal(DIGEST,b"\xee\x3d\x5d\xc0\xb4\xaa\x3d\xd3\xad\x75\x8d\x58\x0b\x91\xda\xc0\xe8\x8a\x46\x4d\x24\xe4\x9c\x4e\x50\x6d\x96\x59\x69\xbb\xf6\xac" as *const _ as u64,32)
}
fn seed() -> bool {
    let count = r(BASE + 48);
    let bytes = r(BASE + 56);
    if count > 32 || (count != 0 && r(MODE) != 1) || bytes > 524288 {
        return false;
    }
    let mut i = 0u64;
    while i < count {
        let f = PROJECT + i * 65616;
        if r(f) < 10
            || r(f) > 63
            || r(f + 8) > 65536
            || !equal(f + 16, b"/project/" as *const _ as u64, 9)
            || !home::seed(f + 16, r(f), f + 80, r(f + 8))
        {
            return false;
        }
        i = i + 1;
    }
    if online() {
        let hosts =
            b"192.0.2.1 api.openai.com\n192.0.2.2 auth.openai.com\n192.0.2.3 chatgpt.com\n\0"
                as *const _ as u64;
        if (!interactive() && r(MODE) != 5)
            || bytes == 0
            || !home::seed(b"/etc/hosts" as *const _ as u64, 10, hosts, length(hosts))
            || !home::seed(
                b"/etc/ssl/certs/ca-certificates.crt" as *const _ as u64,
                34,
                CA,
                bytes,
            )
        {
            return false;
        }
    }
    if r(MODE) == 5 && !online() {
        return false;
    }
    let n = vault::load_identity(SAVED, CAP);
    w(OLD_LEN, n);
    if n > CAP {
        return false;
    }
    if n != 0
        && !login()
        && r(MODE) != 5
        && !home::seed(
            b"/home/luma/.codex/auth.json" as *const _ as u64,
            27,
            SAVED,
            n,
        )
    {
        return false;
    }
    if login() {
        say!(b"CODEX KEY\r\n\0");
        let lo = unsafe { crate::uart_get() };
        let size = lo + (unsafe { crate::uart_get() } << 8);
        if size < 8 || size > 1024 {
            return false;
        }
        i = 0;
        while i < size {
            let c = unsafe { crate::uart_get() };
            if c < 33 || c > 126 {
                return false;
            }
            set(KEY + i, c);
            i = i + 1;
        }
        set(KEY + size, 10);
        w(LEN, size + 1);
        w(OFFSET, 0);
    }
    true
}
pub(super) fn stdin(t: u64, p: u64, n: u64) -> u64 {
    if !login() {
        return 0;
    }
    let at = r(OFFSET);
    let left = r(LEN) - at;
    let amount = if n < left { n } else { left };
    if !abi::transfer(t, p, KEY + at, amount, true) {
        return error(14);
    }
    vault::clear(KEY + at, amount);
    w(OFFSET, at + amount);
    amount
}
pub(super) fn prepare(src: u64, n: u64, args: u64, len: u64) -> bool {
    w(ENABLED, 0);
    if r(BASE) == 0x4c554d41434c4931 {
        if !approved(src, n, args, len) {
            return false;
        }
        w(ENABLED, 1);
    }
    home::init();
    internet::reset();
    tty::init();
    if active() {
        if !seed() {
            return false;
        }
        say!(b"CODEX READY\r\n\0");
    }
    true
}
pub(super) fn finish(mut status: u64) -> u64 {
    if active() {
        if status == 0 && (login() || r(MODE) == 5 || r(MODE) == 4 || interactive()) {
            let n = home::auth(AUTH, CAP);
            if n > CAP
                || (n == 0 && (login() || r(MODE) == 5))
                || (r(MODE) == 4 && n != 0)
                || ((n != r(OLD_LEN) || !equal(SAVED, AUTH, n)) && !vault::store_identity(AUTH, n))
            {
                status = STORAGE;
            }
        }
        // Anmeldedaten und selbst die gekürzte Schlüsselausgabe nie protokollieren.
        if !interactive() {
            unsafe { write(USED, 0) }
        }
    }
    internet::reset();
    tty::reset();
    home::reset();
    if r(BASE) == 0x4c554d41434c4931 {
        vault::clear(BASE, 0x480000);
    }
    status
}
