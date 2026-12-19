//! Lokale serielle Konsole für einen interaktiven EL0-Prozess auf CPU 0.
//! Terminal, Warteschlange und Deskriptoren sind pro Sitzung privat.
//! Nur dieser Treiber liest UART-Bytes, solange der Prozess interaktiv ist.
use super::{abi, error, events, get, nibble, session, set, vault};
use crate::memory::{read, write};
extern "C" {
    fn uart_try() -> u64;
}

pub(super) const WAIT: u64 = 0x8000000000000000;
const BASE: u64 = 0xcf200000;
const SIZE: u64 = BASE + 48;
const HEAD: u64 = BASE + 56;
const LEN: u64 = BASE + 64;
const LINE: u64 = BASE + 72;
const OBJECTS: u64 = BASE + 2048;
const BUF: u64 = BASE + 4096;
const CAP: u64 = 8192;
const CLOCK: u64 = 1120;
const NONBLOCK: u64 = 0x800;
const CLOEXEC: u64 = 0x80000;
fn r(p: u64) -> u64 {
    unsafe { read(p) }
}
fn w(p: u64, x: u64) {
    unsafe { write(p, x) }
}
fn slot(fd: u64) -> u64 {
    BASE + 256 + fd * 16
}
pub(super) fn object(fd: u64) -> u64 {
    if fd <= 2 || (fd >= 48 && fd < 56) {
        r(slot(fd))
    } else {
        0
    }
}
fn attach(fd: u64, o: u64, clo: bool) -> u64 {
    w(slot(fd), o);
    w(slot(fd) + 8, if clo { 1 } else { 0 });
    w(o + 8, r(o + 8) + 1);
    fd
}
fn vacant(low: u64) -> u64 {
    let mut i = if low < 48 { 48 } else { low };
    while i < 56 && object(i) != 0 {
        i = i + 1;
    }
    i
}
pub(super) fn open(flags: u64) -> u64 {
    if !session::interactive() {
        return error(6);
    }
    if flags & 3 == 3 {
        return error(22);
    }
    let fd = vacant(48);
    if fd >= 56 {
        return error(24);
    }
    let mut o = OBJECTS;
    while o < OBJECTS + 16 * 11 && r(o + 8) != 0 {
        o = o + 16;
    }
    if o >= OBJECTS + 16 * 11 {
        return error(24);
    }
    w(o, flags & (NONBLOCK | 3));
    attach(fd, o, flags & CLOEXEC != 0)
}
pub(super) fn writable(fd: u64) -> bool {
    let o = object(fd);
    (session::interactive() || session::asking()) && o != 0 && r(o) & 3 != 0
}
pub(super) fn reset() {
    vault::clear(BASE, 0x20000);
}
pub(super) fn init() {
    reset();
    // Bei codex exec sind stdin und die beiden Ausgaben getrennte Pipes.
    // Auch nach F_DUPFD_CLOEXEC kein Zugriff auf den interaktiven UART.
    if session::asking() {
        let mut fd = 0u64;
        while fd < 3 {
            let o = OBJECTS + 16 * fd;
            w(o, if fd == 0 { 0 } else { 1 });
            attach(fd, o, false);
            fd = fd + 1;
        }
        return;
    }
    if !session::interactive() {
        return;
    }
    // Linux asm-generic termios, danach zwei Geschwindigkeiten für termios2.
    w(BASE, 0x0000000500000500);
    w(BASE + 8, 0x00008a3b000000bf);
    vault::copy(
        BASE + 17,
        b"\x03\x1c\x7f\x15\x04\x00\x01\x00\x11\x13\x1a\x00\x12\x0f\x17\x16" as *const _ as u64,
        16,
    );
    set(BASE + 36, 0);
    set(BASE + 37, 150);
    set(BASE + 40, 0);
    set(BASE + 41, 150);
    let cols = r(0xcd800020);
    let rows = r(0xcd800028);
    let x = if cols >= 20 && cols <= 512 { cols } else { 100 };
    let y = if rows >= 5 && rows <= 256 { rows } else { 30 };
    w(SIZE, (x << 16) | y);
    let mut fd = 0u64;
    while fd < 3 {
        let o = OBJECTS + 16 * fd;
        w(o, 2);
        attach(fd, o, false);
        fd = fd + 1;
    }
}
fn emit(c: u64) {
    nibble(c >> 4);
    nibble(c & 15);
}
fn crlf() -> bool {
    get(BASE + 4) & 5 == 5
}
// Kein Gastbyte kann eine neue Protokollzeile beginnen.
pub(super) fn send(fd: u64, src: u64, n: u64) {
    if !writable(fd) {
        return;
    }
    let mut i = 0u64;
    while i < n {
        say!(b"TTY \0");
        let mut count = 0u64;
        while i < n && count < 1023 {
            let c = get(src + i);
            if c == 10 && crlf() {
                emit(13);
                count = count + 1;
            }
            emit(c);
            count = count + 1;
            i = i + 1;
        }
        crate::newline();
    }
}
fn canonical() -> bool {
    get(BASE + 12) & 2 != 0
}
fn pos(index: u64) -> u64 {
    BUF + ((r(HEAD) + index) & (CAP - 1))
}
fn flush() {
    w(HEAD, 0);
    w(LEN, 0);
    w(LINE, 0);
    vault::clear(BUF, CAP);
    let mut i = 0u64;
    while i < CAP && unsafe { uart_try() } < 256 {
        i = i + 1;
    }
}
// In Zeilenmodus nur bis zum nächsten Zeilenabschluss lesen. LINE markiert
// auch ein einzelnes VEOF, das ein leeres read zurückgeben soll.
pub(super) fn ready() -> bool {
    if session::asking() {
        return true;
    } // Daten oder sofortiges EOF
    if !session::interactive() {
        return false;
    }
    let canon = canonical();
    let echo = get(BASE + 12) & 8 != 0;
    let flags = r(BASE) & 0xffffffff;
    let mut n = r(LEN);
    let mut i = 0u64;
    while i < 512 && n < CAP && r(LINE) == 0 {
        let mut c = unsafe { uart_try() };
        if c >= 256 {
            break;
        }
        i = i + 1;
        if c == 13 {
            if flags & 128 != 0 {
                continue;
            }
            if flags & 256 != 0 {
                c = 10;
            }
        } else if c == 10 && flags & 64 != 0 {
            c = 13;
        }
        if canon && c != 0 {
            if c == get(BASE + 21) {
                w(LINE, 1);
                break;
            }
            if c == get(BASE + 19) || c == get(BASE + 20) {
                if n > 0 {
                    n = if c == get(BASE + 20) { 0 } else { n - 1 };
                    if echo {
                        say!(b"TTY 082008\r\n\0");
                    }
                }
                continue;
            }
        }
        set(pos(n), c);
        n = n + 1;
        if echo {
            say!(b"TTY \0");
            if c == 10 && crlf() {
                emit(13);
            }
            emit(c);
            crate::newline();
        }
        if canon && (c == 10 || n == CAP) {
            w(LINE, 1);
        }
    }
    w(LEN, n);
    if canon {
        r(LINE) != 0
    } else {
        n != 0
    }
}
fn output(t: u64, p: u64, n: u64, x: u64) -> u64 {
    if abi::store(t, p, n, x) {
        0
    } else {
        error(14)
    }
}
fn ioctl(t: u64, o: u64, cmd: u64, p: u64) -> u64 {
    match cmd {
        0x5401 | 0x802c542a | 0x5402 | 0x5403 | 0x5404 | 0x402c542b | 0x402c542c | 0x402c542d => {
            let out = cmd == 0x5401 || cmd == 0x802c542a;
            let n = if cmd > 0xffff { 44 } else { 36 };
            let old = canonical();
            if !abi::transfer(t, p, BASE, n, out) {
                return error(14);
            }
            if !out {
                if cmd == 0x5404 || cmd == 0x402c542d {
                    flush();
                } else if old && !canonical() {
                    w(LINE, 0);
                } else if !old && canonical() && r(LEN) > 0 {
                    w(LINE, 1);
                }
            }
            0
        }
        0x5409 => 0,
        0x540b => {
            if p > 2 {
                return error(22);
            }
            if p != 1 {
                flush();
            }
            0
        }
        0x540f | 0x5429 => output(t, p, 4, 1),
        0x5410 => {
            if !abi::valid(t, p, 4, false) {
                error(14)
            } else if abi::load(t, p, 4) == 1 {
                0
            } else {
                error(1)
            }
        }
        0x5411 => output(t, p, 4, 0),
        0x5413 => output(t, p, 8, r(SIZE)),
        0x5414 => {
            if !abi::valid(t, p, 8, false) {
                return error(14);
            }
            w(SIZE, abi::load(t, p, 8));
            0
        }
        0x541b => output(t, p, 4, if ready() { r(LEN) } else { 0 }),
        0x5421 => {
            if !abi::valid(t, p, 4, false) {
                return error(14);
            }
            w(
                o,
                (r(o) & 3) | if abi::load(t, p, 4) != 0 { NONBLOCK } else { 0 },
            );
            0
        }
        0x5450 | 0x5451 => error(25),
        _ => error(25),
    }
}
fn timed(ctx: u64, seconds: u64, ns: u64) -> bool {
    let now: u64;
    let hz: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0","mrs {},cntfrq_el0",out(reg) now,out(reg) hz,options(nostack));
    }
    if r(ctx + CLOCK) == 0 {
        let s = if seconds > 86400 { 86400 } else { seconds };
        w(
            ctx + CLOCK,
            now + s * hz + crate::paint::div(ns * hz + 999999999, 1000000000),
        );
    }
    now >= r(ctx + CLOCK)
}
fn receive(ctx: u64, t: u64, o: u64, p: u64, limit: u64) -> u64 {
    if r(o) & 3 == 1 {
        return error(9);
    }
    if limit == 0 {
        return 0;
    }
    let before = r(LEN);
    let available = ready();
    let n = if r(LEN) < limit { r(LEN) } else { limit };
    if r(o) & NONBLOCK != 0 {
        if !available {
            return error(11);
        }
    } else if canonical() {
        if !available {
            return WAIT;
        }
    } else {
        let min = get(BASE + 23);
        let time = get(BASE + 22);
        if (min == 0 && n == 0 && time != 0) || (n < min && n < limit) {
            if time == 0 || (min != 0 && n == 0) {
                return WAIT;
            }
            if before != r(LEN) {
                w(ctx + CLOCK, 0);
            }
            let s = crate::paint::div(time, 10);
            if !timed(ctx, s, (time - 10 * s) * 100000000) {
                return WAIT;
            }
        }
    }
    if !abi::valid(t, p, n, true) {
        return error(14);
    }
    let first = CAP - r(HEAD);
    let a = if n < first { n } else { first };
    if !abi::transfer(t, p, pos(0), a, true) || !abi::transfer(t, p + a, BUF, n - a, true) {
        return error(14);
    }
    w(HEAD, (r(HEAD) + n) & (CAP - 1));
    w(LEN, r(LEN) - n);
    if r(LEN) == 0 {
        w(LINE, 0);
    }
    n
}
fn poll(ctx: u64, t: u64, p: u64, n: u64, ts: u64) -> u64 {
    if n > 128 {
        return error(22);
    }
    if !abi::valid(t, p, n * 8, true) {
        return error(14);
    }
    if r(ctx + 24) != 0 {
        if r(ctx + 32) != 8 {
            return error(22);
        }
        if !abi::valid(t, r(ctx + 24), 8, false) {
            return error(14);
        }
    }
    let mut expired = false;
    if ts != 0 {
        if !abi::valid(t, ts, 16, false) {
            return error(14);
        }
        let s = abi::load(t, ts, 8);
        let ns = abi::load(t, ts + 8, 8);
        if s >> 63 != 0 || ns >= 1000000000 {
            return error(22);
        }
        expired = timed(ctx, s, ns);
    }
    let input = ready();
    let mut i = 0u64;
    let mut total = 0u64;
    while i < n {
        let q = p + i * 8;
        let fd = abi::load(t, q, 4);
        let events = abi::load(t, q + 4, 2);
        let got = if fd >> 31 != 0 {
            0
        } else if object(fd) != 0 {
            let access = r(object(fd)) & 3;
            events
                & ((if access != 0 { 0x104 } else { 0 })
                    | if input && access != 1 { 0x41 } else { 0 })
        } else if fd >= 16 && fd < 48 {
            events::readiness(fd, events)
        } else {
            32
        };
        abi::store(t, q + 6, 2, got);
        if got != 0 {
            total = total + 1;
        }
        i = i + 1;
    }
    if total != 0 || expired {
        total
    } else {
        WAIT
    }
}
pub(super) fn call(nr: u64, ctx: u64, t: u64) -> u64 {
    if !session::interactive() && !session::asking() {
        return error(9);
    }
    let a = r(ctx);
    let b = r(ctx + 8);
    let c = r(ctx + 16);
    if nr == 73 {
        return poll(ctx, t, a, b, c);
    }
    let fd = a & 0xffffffff;
    let o = object(fd);
    if o == 0 {
        return error(9);
    }
    match nr {
        23 | 25 if nr == 23 || b == 0 || b == 1030 => {
            let low = if nr == 23 { 0 } else { c & 0xffffffff };
            if low >= 56 {
                return error(22);
            }
            let next = vacant(low);
            if next >= 56 {
                return error(24);
            }
            attach(next, o, nr == 25 && b == 1030)
        }
        25 => match b {
            1 => r(slot(fd) + 8),
            2 => {
                w(slot(fd) + 8, c & 1);
                0
            }
            3 => r(o),
            4 => {
                w(o, (r(o) & 3) | (c & NONBLOCK));
                0
            }
            _ => error(22),
        },
        29 if session::asking() => error(25),
        29 => ioctl(t, o, b & 0xffffffff, c),
        57 => {
            w(slot(fd), 0);
            w(o + 8, r(o + 8) - 1);
            if r(o + 8) == 0 {
                events::terminal_change(o, true);
            }
            0
        }
        62 => error(29),
        63 if session::asking() => {
            if r(o) & 3 == 0 {
                session::stdin(t, b, c)
            } else {
                error(9)
            }
        }
        63 => {
            let n = receive(ctx, t, o, b, c);
            if n != WAIT {
                events::terminal_change(o, false);
            }
            n
        }
        80 => {
            if !abi::valid(t, b, 128, true) {
                return error(14);
            }
            let mut i = 0u64;
            while i < 128 {
                abi::store(t, b + i, 8, 0);
                i = i + 8;
            }
            abi::store(t, b, 8, 1);
            if session::asking() {
                abi::store(t, b + 8, 8, o - OBJECTS + 1);
                abi::store(t, b + 16, 4, 0x1180);
                abi::store(t, b + 20, 4, 1);
                abi::store(t, b + 56, 4, 4096);
                return 0;
            }
            abi::store(t, b + 8, 8, 3);
            abi::store(t, b + 16, 4, 0x21b6);
            abi::store(t, b + 20, 4, 1);
            abi::store(t, b + 32, 8, 0x500);
            abi::store(t, b + 56, 4, 4096);
            0
        }
        _ => error(38),
    }
}
