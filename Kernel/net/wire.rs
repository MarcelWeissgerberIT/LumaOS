//! Ein serieller TLS-Datenstrom für das freigeschaltete Gastprogramm.
//! Der Gastprozess führt TLS und die Zertifikatsprüfung selbst aus.
//! RFC 9293, RFC 6066 §3, RFC 8446 §§4.1.2 und 5.1.
use super::*;

const BASE_W: u64 = 0xce210000;
const TARGET: u64 = BASE_W;
const PEER: u64 = BASE_W + 8;
const LOCAL: u64 = BASE_W + 16;
const SEQ: u64 = BASE_W + 24;
const ACKED: u64 = BASE_W + 32;
const MSS: u64 = BASE_W + 40;
// 0 offen, 1 beendet, 2 beendet mit noch nicht abgeholtem ECONNRESET.
const ENDED: u64 = BASE_W + 48;
const HEAD: u64 = BASE_W + 56;
const TAIL: u64 = BASE_W + 64;
const STAGED: u64 = BASE_W + 72;
const HELLO: u64 = BASE_W + 80;
const RECORD: u64 = BASE_W + 4096;
const RX: u64 = BASE_W + 65536;
const CAP: u64 = 1024 * 1024;
const REJECTED: u64 = 0xffffffffffffffff;

fn name(id: u64) -> u64 {
    match id {
        1 => b"api.openai.com\0" as *const _ as u64,
        2 => b"auth.openai.com\0" as *const _ as u64,
        3 => b"chatgpt.com\0" as *const _ as u64,
        _ => 0,
    }
}

// Keine lokalen, reservierten oder für Dokumentation bestimmten DNS-Antworten.
fn public(ip: u64) -> bool {
    let a = ip >> 24;
    let ab = ip >> 16;
    let abc = ip >> 8;
    a > 0
        && a < 224
        && a != 10
        && a != 127
        && ip >> 22 != 0x191
        && ab != 0xa9fe
        && ip >> 20 != 0xac1
        && ab != 0xc0a8
        && abc != 0xc00000
        && abc != 0xc00002
        && abc != 0xc05863
        && ip >> 17 != 0x6309
        && abc != 0xc63364
        && abc != 0xcb0071
}

fn state() -> Client {
    Client {
        peer: at(PEER),
        remote: 443,
        local: at(LOCAL),
        seq: at(SEQ),
        ack: at(ACKED),
        mss: at(MSS),
    }
}
fn commit(c: &Client) {
    save(SEQ, c.seq);
    save(ACKED, c.ack);
}

pub(crate) fn open(id: u64) -> u64 {
    let host = name(id);
    if host == 0 || at(TARGET) != 0 || !online() {
        return 0;
    }
    let mut len = 0u64;
    while b(host + len) != 0 {
        len = len + 1;
    }
    let ip = dns::resolve(host, len);
    if !public(ip) || !link::route(ip) {
        return 0;
    }
    let mut c = Client {
        peer: ip,
        remote: 443,
        local: port(),
        seq: ticks() & MASK,
        ack: 0,
        mss: 536,
    };
    if !c.connect() {
        return 0;
    }
    save(TARGET, id);
    save(PEER, ip);
    save(LOCAL, c.local);
    save(MSS, c.mss);
    commit(&c);
    c.local
}
pub(crate) fn close() {
    if at(TARGET) != 0 {
        if at(ENDED) == 0 && online() {
            state().send(FIN | ACK, 0, 0);
        }
        crate::vault::clear(BASE_W, 65536 + CAP);
        if online() {
            crate::vault::clear(OUT - 12, 8192);
        }
    }
}

// Vollständiger ClientHello in genau einem TLS-Record. Nur ein Hostname,
// keine Vorabdaten. Erst danach wird der Record für TCP freigegeben.
fn hello(start: u64, end: u64) -> bool {
    if end - start < 45
        || b(start) != 1
        || b(start + 1) != 0
        || u16be(start + 2) != end - start - 4
        || u16be(start + 4) != 0x303
        || b(start + 38) > 32
    {
        return false;
    }
    let mut p = start + 39 + b(start + 38);
    if p + 2 > end {
        return false;
    }
    let suites = u16be(p);
    if suites < 2 || suites & 1 != 0 {
        return false;
    }
    p = p + 2 + suites;
    if p + 4 > end || u16be(p) != 0x0100 || u16be(p + 2) != end - p - 4 {
        return false;
    }
    p = p + 4;
    let mut seen = false;
    let mut modern = false;
    while p + 4 <= end {
        let kind = u16be(p);
        let size = u16be(p + 2);
        p = p + 4;
        if size > end - p || kind == 42 || kind == 0xfe0d {
            return false;
        }
        if kind == 0 {
            if seen
                || size < 6
                || u16be(p) != size - 2
                || b(p + 2) != 0
                || u16be(p + 3) != size - 5
                || !text_eq(p + 5, size - 5, name(at(TARGET)))
            {
                return false;
            }
            seen = true;
        }
        if kind == 43 {
            if size < 3 || size & 1 == 0 || b(p) != size - 1 {
                return false;
            }
            let mut j = 1u64;
            while j < size {
                if u16be(p + j) == 0x304 {
                    modern = true;
                }
                j = j + 2;
            }
        }
        p = p + size;
    }
    p == end && seen && modern
}

fn step(c: &mut Client, until: u64, pending: u64) -> bool {
    let mut p = 0u64;
    let n = c.recv(until, &mut p);
    if n == 0 {
        return true;
    }
    let flags = b(p + 13);
    let seq = u32be(p + 4);
    if flags & RST != 0 {
        return seq != c.ack;
    }
    let h = (b(p + 12) >> 4) << 2;
    let skip = (c.ack - seq) & MASK;
    if flags & ACK == 0 || flags & SYN != 0 || skip > n - h {
        return c.send(ACK, 0, 0);
    }
    let delta = (u32be(p + 8) - c.seq) & MASK;
    if delta > pending {
        return true;
    }
    c.seq = (c.seq + delta) & MASK;
    let len = n - h - skip;
    let fin = flags & FIN != 0;
    if len != 0 || fin {
        let mut tail = at(TAIL);
        if tail + len > CAP {
            let head = at(HEAD);
            tail = tail - head;
            if tail + len > CAP {
                return false;
            }
            copy(RX, RX + head, tail);
            save(HEAD, 0);
        }
        copy(RX + tail, p + h + skip, len);
        save(TAIL, tail + len);
        c.ack = (c.ack + len + if fin { 1 } else { 0 }) & MASK;
        if fin {
            save(ENDED, 1);
        }
        return c.send(ACK, 0, 0);
    }
    true
}

fn transmit(size: u64) -> bool {
    let mut c = state();
    let mut pos = 0u64;
    let mut retries = 0u64;
    let limit = ticks() + second() * 6;
    while pos < size && ticks() < limit {
        let left = size - pos;
        let n = if left < c.mss { left } else { c.mss };
        if retries >= 3 || at(ENDED) != 0 || !c.send(PSH | ACK, RECORD + pos, n) {
            return false;
        }
        retries = retries + 1;
        let initial = c.seq;
        let until = ticks() + second();
        while ticks() < until && c.seq == initial && at(ENDED) == 0 {
            if !step(&mut c, until, n) {
                return false;
            }
        }
        if c.seq != initial {
            pos = pos + ((c.seq - initial) & MASK);
            retries = 0;
        }
    }
    commit(&c);
    pos == size
}

fn stage(src: u64, n: u64) -> bool {
    let mut i = 0u64;
    let mut used = at(STAGED);
    while i < n {
        let needed = if used < 5 { 5 } else { 5 + u16be(RECORD + 3) };
        let take = if n - i < needed - used {
            n - i
        } else {
            needed - used
        };
        copy(RECORD + used, src + i, take);
        i = i + take;
        used = used + take;
        if used < 5 {
            break;
        }
        let size = u16be(RECORD + 3);
        let kind = b(RECORD);
        let ver = u16be(RECORD + 1);
        let first = at(HELLO) == 0;
        if size == 0 || size > 16640 {
            return false;
        }
        if first {
            if kind != 22 || size > 16384 || (ver != 0x301 && ver != 0x303) {
                return false;
            }
        } else if ver != 0x303 || !((kind == 20 && size == 1) || (kind == 23 && size >= 17)) {
            return false;
        }
        if used == 5 + size {
            if (first && !hello(RECORD + 5, RECORD + used)) || (kind == 20 && b(RECORD + 5) != 1) {
                return false;
            }
            if !transmit(used) {
                save(ENDED, 2);
                return false;
            }
            save(HELLO, 1);
            used = 0;
        }
    }
    save(STAGED, used);
    true
}

pub(crate) fn send(src: u64, n: u64) -> bool {
    if at(TARGET) == 0 || at(ENDED) != 0 {
        return false;
    }
    if !online() {
        save(ENDED, 2);
        return false;
    }
    if !stage(src, n) {
        if at(ENDED) == 0 {
            // Lokal abgelehnter TLS-Rahmen. Der Aufrufer erhält EACCES.
            save(ENDED, 1);
        }
        state().send(RST | ACK, 0, 0);
        return false;
    }
    true
}
// Alle Duplikate teilen einen ausstehenden Fehler. SO_ERROR oder der
// nächste fehlgeschlagene E/A-Aufruf holt ihn genau einmal ab.
pub(crate) fn take_error() -> u64 {
    if at(ENDED) != 2 {
        return 0;
    }
    save(ENDED, 1);
    104
}
pub(crate) fn ready() -> u64 {
    if at(TARGET) == 0 {
        return 0;
    }
    if at(HEAD) == at(TAIL) && at(ENDED) == 0 {
        let mut c = state();
        let until = ticks() + (second() >> 10);
        if !online() || !step(&mut c, until, 0) {
            save(ENDED, 2);
        }
        commit(&c);
    }
    if at(ENDED) == 2 {
        0x2015 | 8
    } else if at(ENDED) != 0 {
        0x2015
    } else if at(TAIL) != at(HEAD) {
        5
    } else {
        4
    }
}
pub(crate) fn receive(dst: u64, cap: u64, peek: bool) -> u64 {
    if ready() & 1 == 0 {
        return REJECTED;
    }
    let head = at(HEAD);
    let have = at(TAIL) - head;
    let n = if have < cap { have } else { cap };
    copy(dst, RX + head, n);
    if !peek {
        save(HEAD, if n == have { 0 } else { head + n });
        if n == have {
            save(TAIL, 0);
        }
    }
    n
}
