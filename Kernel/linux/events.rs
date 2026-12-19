//! Lokale Linux-Ereignisse eines einzigen, auf CPU 0 serialisierten Prozesses.
//! Der Aufrufer löscht 64 KiB vor und nach jedem Lauf. Keine Host-Deskriptoren
//! und nur explizit freigeschaltete TCP-Verbindungen. Alle Nutzeradressen durchlaufen die ABI.
use super::{abi, error, get, internet, session, set};
use crate::memory::{read, write};

pub(super) const WAIT: u64 = 0x8000000000000000;
const FIRST: u64 = 16;
const END: u64 = 48;
const BASE: u64 = 0xcf100000;
const OBJECTS: u64 = BASE + 4096;
const WATCHES: u64 = BASE + 8192;
const QUEUES: u64 = BASE + 16384;
const CAP: u64 = 1024;
const MAX: u64 = 0xffffffffffffffff;
const INT: u64 = 0xffffffff;

const COUNTER: u64 = 1;
const POLL: u64 = 2;
const STREAM: u64 = 3;
const TCP: u64 = 4;
const NONBLOCK: u64 = 0x800;
const CLOEXEC: u64 = 0x80000;
const ONE_SHOT: u64 = 0x40000000;
const EDGE: u64 = 0x80000000;
const INPUT: u64 = 1;
const OUTPUT: u64 = 4;
const ERR: u64 = 8;
const HUP: u64 = 16;
const RDHUP: u64 = 0x2000;

fn r(p: u64) -> u64 {
    unsafe { read(p) }
}
fn w(p: u64, x: u64) {
    unsafe { write(p, x) }
}

// Pro FD ein Objektzeiger und FD_CLOEXEC. Duplikate teilen sich Objekt,
// Dateistatus, Zähler bzw. Empfangspuffer und bleiben einzeln schließbar.
fn slot(fd: u64) -> u64 {
    BASE + fd * 16
}
fn object(fd: u64) -> u64 {
    if fd < FIRST || fd >= END {
        0
    } else {
        r(slot(fd))
    }
}
fn vacant(low: u64) -> u64 {
    let mut fd = if low < FIRST { FIRST } else { low };
    while fd < END {
        if object(fd) == 0 {
            return fd;
        }
        fd = fd + 1;
    }
    0
}
fn attach(fd: u64, obj: u64, clo: bool) {
    w(slot(fd), obj);
    w(slot(fd) + 8, if clo { 1 } else { 0 });
    w(obj + 8, r(obj + 8) + 1);
}
// Objektfelder in 8-Byte-Schritten: Art, Referenzen, Status, Wert/Länge/
// Poll-Cursor, Semaphor oder Gegenstelle, Ringanfang.
fn create(kind: u64, flags: u64) -> u64 {
    let fd = vacant(FIRST);
    if fd == 0 {
        return 0;
    }
    let mut obj = OBJECTS;
    while obj < OBJECTS + (END - FIRST) * 64 {
        if r(obj) == 0 {
            w(obj, kind);
            w(obj + 8, 0);
            w(obj + 16, flags & NONBLOCK);
            w(obj + 24, 0);
            w(obj + 32, 0);
            w(obj + 40, 0);
            w(obj + 48, 0);
            attach(fd, obj, flags & CLOEXEC != 0);
            return fd;
        }
        obj = obj + 64;
    }
    0
}

fn control(fd: u64, obj: u64, cmd: u64, arg: u64) -> u64 {
    match cmd {
        0 | 1030 => {
            if arg >= END {
                return error(22);
            }
            let next = vacant(arg);
            if next == 0 {
                return error(24);
            }
            attach(next, obj, cmd == 1030);
            next
        }
        1 => r(slot(fd) + 8),
        2 => {
            w(slot(fd) + 8, arg & 1);
            0
        }
        3 => r(obj + 16) | 2,
        4 => {
            if arg & 0xfffdf7fc != 0 {
                return error(22);
            }
            w(obj + 16, arg & NONBLOCK);
            0
        }
        _ => error(22),
    }
}

// Registrierungsschlüssel aus epoll-Objekt, Ziel-FD und Zielobjekt. Der
// Eintrag erlischt erst mit der letzten Referenz auf eines der Objekte.
fn close(fd: u64, obj: u64) -> u64 {
    w(slot(fd), 0);
    let refs = r(obj + 8) - 1;
    w(obj + 8, refs);
    if refs != 0 {
        return 0;
    }
    let mut p = WATCHES;
    while p < WATCHES + 64 * 64 {
        if r(p) == obj || r(p + 16) == obj {
            w(p, 0);
        }
        p = p + 64;
    }
    if r(obj) == TCP {
        internet::close(obj);
    }
    if r(obj) == STREAM {
        let peer = r(obj + 32);
        if peer != 0 {
            w(peer + 32, 0);
        }
    }
    w(obj, 0);
    0
}

fn pair(table: u64, family: u64, kind: u64, protocol: u64, ptr: u64) -> u64 {
    if family != 1 {
        return error(97);
    }
    if protocol != 0 {
        return error(93);
    }
    if kind & 0xfff7f7ff != 1 {
        return error(22);
    }
    if !abi::valid(table, ptr, 8, true) {
        return error(14);
    }
    let a = create(STREAM, kind);
    if a == 0 {
        return error(24);
    }
    let b = create(STREAM, kind);
    if b == 0 {
        close(a, object(a));
        return error(24);
    }
    let left = object(a);
    let right = object(b);
    w(left + 32, right);
    w(right + 32, left);
    if !abi::store(table, ptr, 4, a) || !abi::store(table, ptr + 4, 4, b) {
        close(a, left);
        close(b, right);
        return error(14);
    }
    0
}

pub(super) fn readiness(fd: u64, requested: u64) -> u64 {
    let obj = object(fd);
    if obj == 0 {
        return 32;
    }
    if r(obj) == POLL {
        return 0;
    }
    ready(obj) & (requested | HUP | ERR)
}

fn ready(obj: u64) -> u64 {
    if r(obj) == TCP {
        return internet::ready(obj);
    }
    let n = r(obj + 24);
    let mut bits = if n != 0 { INPUT } else { 0 };
    if r(obj) == COUNTER {
        if n < MAX - 1 {
            bits = bits | OUTPUT;
        }
    } else {
        let peer = r(obj + 32);
        if peer == 0 {
            return INPUT | OUTPUT | HUP | RDHUP;
        }
        if r(peer + 24) < CAP {
            bits = bits | OUTPUT;
        }
    }
    bits
}

// Merken, wenn ein Zustand zwischen zwei epoll-Aufrufen erlischt.
// Nach einem neuen Schreibvorgang darf die Lesekante erneut auslösen.
fn changed(obj: u64, written: bool) {
    let keep = ready(obj) & if written { INT - INPUT } else { INT };
    let mut p = WATCHES;
    while p < WATCHES + 64 * 64 {
        if r(p) != 0 && r(p + 16) == obj {
            w(p + 40, r(p + 40) & keep);
        }
        p = p + 64;
    }
}

fn counter(table: u64, obj: u64, ptr: u64, n: u64, send: bool) -> u64 {
    if n < 8 || (send && n != 8) {
        return error(22);
    }
    if !abi::valid(table, ptr, 8, !send) {
        return error(14);
    }
    let current = r(obj + 24);
    if send {
        let value = abi::load(table, ptr, 8);
        if value == MAX {
            return error(22);
        }
        if value > MAX - 1 - current {
            return error(11);
        }
        w(obj + 24, current + value);
    } else {
        if current == 0 {
            return error(11);
        }
        let value = if r(obj + 32) != 0 { 1 } else { current };
        if !abi::store(table, ptr, 8, value) {
            return error(14);
        }
        w(obj + 24, current - value);
    }
    changed(obj, send);
    8
}

fn stream(table: u64, obj: u64, ptr: u64, n: u64, send: bool) -> u64 {
    if n == 0 {
        return 0;
    }
    let peer = r(obj + 32);
    if send && peer == 0 {
        return error(32);
    }
    let target = if send { peer } else { obj };
    let count = r(target + 24);
    let available = if send { CAP - count } else { count };
    if available == 0 {
        return if peer == 0 { 0 } else { error(11) };
    }
    let len = if n < available { n } else { available };
    if !abi::valid(table, ptr, len, !send) {
        return error(14);
    }
    let ring = QUEUES + ((target - OBJECTS) >> 6) * CAP;
    let head = r(target + 40);
    let start = if send { head + count } else { head };
    let mut i = 0u64;
    while i < len {
        let at = ring + ((start + i) & (CAP - 1));
        if send {
            set(at, abi::load(table, ptr + i, 1));
        } else if !abi::store(table, ptr + i, 1, get(at)) {
            return error(14);
        }
        i = i + 1;
    }
    if send {
        w(target + 24, count + len);
    } else {
        w(target + 40, (head + len) & (CAP - 1));
        w(target + 24, count - len);
    }
    changed(obj, false);
    if peer != 0 {
        changed(peer, send);
    }
    len
}

// Die Konsole hat eigene offene Dateibeschreibungen. Vor erneutem
// Einreihen nach dem Leeren die gelieferte Lesekante zurücksetzen.
pub(super) fn terminal_change(o: u64, closed: bool) {
    let mut p = WATCHES;
    while p < WATCHES + 64 * 64 {
        if r(p) != 0 && r(p + 16) == o {
            if closed {
                w(p, 0);
            } else {
                w(p + 40, r(p + 40) & (INT - INPUT));
            }
        }
        p = p + 64;
    }
}
fn watch(table: u64, poll: u64, op: u64, fd: u64, ptr: u64) -> u64 {
    let tty = super::tty::object(fd);
    let obj = if tty != 0 { tty } else { object(fd) };
    if obj == 0 {
        return error(9);
    }
    if obj == poll || op < 1 || op > 3 {
        return error(22);
    }
    if tty == 0 && r(obj) == POLL {
        return error(1);
    }
    let mut free = 0u64;
    let mut p = WATCHES;
    while p < WATCHES + 64 * 64 {
        if r(p) == poll && r(p + 8) == fd && r(p + 16) == obj {
            break;
        }
        if r(p) == 0 && free == 0 {
            free = p;
        }
        p = p + 64;
    }
    if p == WATCHES + 64 * 64 {
        if op != 1 {
            return error(2);
        }
        if free == 0 {
            return error(28);
        }
        p = free;
    } else if op == 1 {
        return error(17);
    }
    if op == 2 {
        w(p, 0);
        return 0;
    }
    // AArch64: u32 events, 4 Byte Padding, u64 data.
    if !abi::valid(table, ptr, 16, false) {
        return error(14);
    }
    let mask = abi::load(table, ptr, 4);
    if mask & 0x3fffdfe0 != 0 {
        return error(22);
    }
    w(p, poll);
    w(p + 8, fd);
    w(p + 16, obj);
    w(p + 24, mask);
    w(p + 32, abi::load(table, ptr + 8, 8));
    w(p + 40, 0);
    w(p + 48, 0);
    0
}

fn wait(ctx: u64, table: u64, poll: u64, ptr: u64, max: u64) -> u64 {
    if max == 0 || max > 0x07ffffff {
        return error(22);
    }
    if r(ctx + 32) != 0 {
        return error(38);
    }
    let mut i = 0u64;
    let mut n = 0u64;
    let first = r(poll + 24);
    while i < 64 && n < max {
        let idx = (first + i) & 63;
        let p = WATCHES + idx * 64;
        if r(p) == poll && r(p + 48) == 0 {
            let mask = r(p + 24);
            let fd = r(p + 8);
            let obj = r(p + 16);
            let level = if fd < FIRST || fd >= END {
                let input = if r(obj) & 3 != 1 && super::tty::ready() {
                    INPUT
                } else {
                    0
                };
                (input | if r(obj) & 3 != 0 { OUTPUT } else { 0 }) & mask
            } else {
                ready(obj) & (mask | HUP | ERR)
            };
            let mut bits = level;
            if mask & EDGE != 0 {
                bits = level & (INT - r(p + 40));
            }
            if bits != 0 {
                if ptr > MAX - 16 * n || !abi::valid(table, ptr + 16 * n, 16, true) {
                    return if n == 0 { error(14) } else { n };
                }
                let dst = ptr + 16 * n;
                if !abi::store(table, dst, 8, bits) || !abi::store(table, dst + 8, 8, r(p + 32)) {
                    return if n == 0 { error(14) } else { n };
                }
                w(p + 40, level);
                w(p + 48, mask & ONE_SHOT);
                w(poll + 24, (idx + 1) & 63);
                n = n + 1;
            }
        }
        i = i + 1;
    }
    if n == 0 && (r(ctx + 24) & 0x80000000 != 0 || (session::active() && r(ctx + 24) & INT != 0)) {
        WAIT
    } else {
        n
    }
}

pub(super) fn call(nr: u64, ctx: u64, table: u64) -> u64 {
    let a = r(ctx) & INT;
    let b = r(ctx + 8);
    let c = r(ctx + 16);
    if nr == 19 || nr == 20 {
        let flags = if nr == 19 { b & INT } else { a };
        let allowed = if nr == 19 {
            CLOEXEC | NONBLOCK | 1
        } else {
            CLOEXEC
        };
        if flags & (INT - allowed) != 0 {
            return error(22);
        }
        let fd = create(if nr == 19 { COUNTER } else { POLL }, flags);
        if fd == 0 {
            return error(24);
        }
        if nr == 19 {
            let obj = object(fd);
            w(obj + 24, a);
            w(obj + 32, flags & 1);
        }
        return fd;
    }
    if nr == 198 {
        if !internet::allowed() {
            return error(13);
        }
        if a != 2 {
            return error(97);
        }
        if b & 0xfff7f7ff != 1 || (c & INT != 0 && c & INT != 6) {
            return error(93);
        }
        let fd = create(TCP, b);
        return if fd == 0 { error(24) } else { fd };
    }
    if nr == 199 {
        return pair(table, a, b & INT, c & INT, r(ctx + 24));
    }
    let obj = object(a);
    if obj == 0 {
        return error(9);
    }
    let kind = r(obj);
    if kind == TCP && nr != 23 && nr != 25 && nr != 57 {
        let result = internet::call(nr, ctx, table, obj);
        if nr == 63 || nr == 65 || nr == 207 || nr == 212 {
            changed(obj, true);
        }
        return result;
    }
    if (nr == 21 || nr == 22) && kind != POLL {
        return error(22);
    }
    match nr {
        21 => watch(table, obj, b & INT, c & INT, r(ctx + 24)),
        22 => wait(ctx, table, obj, b, c & INT),
        23 => control(a, obj, 0, 0),
        25 => control(a, obj, b & INT, c & INT),
        57 => close(a, obj),
        63 | 64 => {
            if kind == COUNTER {
                counter(table, obj, b, c, nr == 64)
            } else if kind == STREAM {
                stream(table, obj, b, c, nr == 64)
            } else {
                error(22)
            }
        }
        _ => error(38),
    }
}
