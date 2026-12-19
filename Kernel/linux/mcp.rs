//! Ein virtueller Stream im geprüften Codex-Werkzeugprofil. Es gibt keinen
//! Listener, keine DNS-Auflösung und keine TCP-Verbindung zum Entwicklungsrechner.
//! Pro Verbindung wird genau eine HTTP-Anfrage seriell übertragen.
use super::super::{get, nibble, set};
use super::{abi, at, error, save, session, vault};
const BASE: u64 = 0xce400000;
const LEN: u64 = BASE + 8;
const POS: u64 = BASE + 16;
const WRITTEN: u64 = BASE + 24;
const RX: u64 = BASE + 4096;
const MAX: u64 = 65536;
const TX: u64 = RX + MAX;
pub(super) const ADDRESS: u64 = 0x0100007f;
pub(super) const PORT: u64 = 8765;
pub(super) fn reset() {
    vault::clear(BASE, 4096 + 2 * MAX);
}
pub(super) fn owns(obj: u64) -> bool {
    obj != 0 && at(BASE) == obj
}
pub(super) fn open(obj: u64) -> u64 {
    if !session::tools() {
        return error(13);
    }
    if at(BASE) != 0 {
        return error(11);
    }
    reset();
    save(BASE, obj);
    save(obj + 24, ADDRESS);
    save(obj + 32, 49153);
    say!(b"LUMA MCP OPEN\r\n\0");
    0
}
pub(super) fn ready() -> u64 {
    if at(LEN) == 0 {
        4
    } else if at(POS) < at(LEN) {
        5
    } else {
        0x2001
    }
}
pub(super) fn stream(t: u64, obj: u64, p: u64, n: u64, send: bool, flags: u64) -> u64 {
    if !session::tools() || !owns(obj) {
        return error(13);
    }
    let allowed = if send { 0xc040u64 } else { 0x42u64 };
    if flags & (0xffffffff - allowed) != 0 {
        return error(95);
    }
    if n == 0 {
        return 0;
    }
    if !send {
        if at(obj + 40) & 1 != 0 {
            return 0;
        }
        if at(LEN) == 0 {
            return error(11);
        }
        let left = at(LEN) - at(POS);
        let size = if n < left { n } else { left };
        if size != 0 && !abi::transfer(t, p, RX + at(POS), size, true) {
            return error(14);
        }
        if flags & 2 == 0 {
            save(POS, at(POS) + size);
        }
        return size;
    }
    if at(LEN) != 0 || at(obj + 40) & 2 != 0 {
        return error(32);
    }
    let size = if n > 4096 { 4096 } else { n };
    if size > MAX - at(WRITTEN) {
        return error(27);
    }
    if !abi::transfer(t, p, TX, size, false) {
        return error(14);
    }
    say!(b"LUMA MCP DATA \0");
    let mut i = 0u64;
    while i < size {
        let b = get(TX + i);
        nibble(b >> 4);
        nibble(b & 15);
        i = i + 1;
    }
    crate::newline();
    vault::clear(TX, size);
    save(WRITTEN, at(WRITTEN) + size);
    let mut len = 0u64;
    i = 0;
    while i < 4 {
        len = len | (unsafe { crate::uart_get() } << (8 * i));
        i = i + 1;
    }
    if len > MAX {
        return error(71);
    }
    i = 0;
    while i < len {
        set(RX + i, unsafe { crate::uart_get() });
        i = i + 1;
    }
    save(LEN, len);
    size
}
