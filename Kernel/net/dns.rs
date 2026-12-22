//! One IPv4 DNS query over UDP. Compression follows RFC 1035
//! §4.1.4 with at most 32 backreferences and eight alias hops per reply.
use super::*;
const QUERY: u64 = BASE + 0x23000;
const NAME: u64 = QUERY + 1024;
const TEMP: u64 = NAME + 256;

fn query(host: u64, len: u64, id: u64) -> u64 {
    put16(QUERY, id);
    put16(QUERY + 2, 0x100);
    put16(QUERY + 4, 1);
    put32(QUERY + 6, 0);
    put16(QUERY + 10, 0);
    let mut label = QUERY + 12;
    let mut i = 0u64;
    let mut start = 0u64;
    while i <= len {
        if i == len || b(host + i) == 46 {
            let n = i - start;
            set(label, n);
            copy(label + 1, host + start, n);
            label = label + 1 + n;
            start = i + 1;
        }
        i = i + 1;
    }
    set(label, 0);
    put32(label + 1, 0x0001_0001);
    label + 5 - QUERY
}

fn name(msg: u64, end: u64, mut p: u64, dst: u64) -> u64 {
    let mut next = 0u64;
    let mut n = 0u64;
    let mut jumps = 0u64;
    while p < end {
        let c = b(p);
        if c == 0 {
            set(dst + n, 0);
            return if next == 0 { p + 1 } else { next };
        }
        if c >= 192 {
            if p + 1 >= end || jumps >= 32 {
                return 0;
            }
            let ptr = msg + (u16be(p) & 0x3fff);
            if ptr < msg + 12 || ptr >= p {
                return 0;
            }
            if next == 0 {
                next = p + 2;
            }
            jumps = jumps + 1;
            p = ptr;
            continue;
        }
        if c > 63 || p + c >= end {
            return 0;
        }
        if n > 0 {
            set(dst + n, 46);
            n = n + 1;
        }
        if n + c > 253 {
            return 0;
        }
        let mut i = 0u64;
        while i < c {
            let ch = fold(b(p + 1 + i));
            if ch == 46 || ch == 0 {
                return 0;
            }
            set(dst + n + i, ch);
            i = i + 1;
        }
        n = n + c;
        p = p + 1 + c;
    }
    0
}

fn match_name() -> bool {
    let mut i = 0u64;
    while i < 254 && b(TEMP + i) == b(NAME + i) {
        if b(TEMP + i) == 0 {
            return true;
        }
        i = i + 1;
    }
    false
}

fn answer(msg: u64, end: u64, host: u64, len: u64) -> u64 {
    if u16be(msg + 2) & 0xfa0f != 0x8000 || u16be(msg + 4) != 1 {
        return 0;
    }
    let count = u16be(msg + 6);
    if count == 0 || count > 128 {
        return 0;
    }
    let mut i = 0u64;
    while i < len {
        set(NAME + i, fold(b(host + i)));
        i = i + 1;
    }
    set(NAME + len, 0);
    let q = name(msg, end, msg + 12, TEMP);
    if q == 0 || q + 4 > end || !match_name() || u32be(q) != 0x0001_0001 {
        return 0;
    }
    let mut depth = 0u64;
    while depth <= 8 {
        let mut p = q + 4;
        i = 0;
        while i < count {
            let rr = name(msg, end, p, TEMP);
            if rr == 0 || rr + 10 > end {
                return 0;
            }
            let n = u16be(rr + 8);
            let data = rr + 10;
            if data + n > end {
                return 0;
            }
            if u16be(rr + 2) == 1 && match_name() {
                if u16be(rr) == 1 && n == 4 {
                    return u32be(data);
                }
                if u16be(rr) == 5 {
                    if name(msg, end, data, NAME) != data + n {
                        return 0;
                    }
                    break;
                }
            }
            p = data + n;
            i = i + 1;
        }
        if i == count {
            return 0;
        }
        depth = depth + 1;
    }
    0
}

pub(super) fn resolve(host: u64, len: u64) -> u64 {
    if !link::route(DNS) {
        return 0;
    }
    let local = port();
    let id = ticks() & 65535;
    let n = query(host, len, id);
    let mut attempt = 0u64;
    while attempt < 2 && !crate::browser::cooperate() {
        let udp = link::PAYLOAD;
        put16(udp, local);
        put16(udp + 2, 53);
        put16(udp + 4, n + 8);
        copy(udp + 8, QUERY, n);
        if !link::send(DNS, 17, n + 8) {
            return 0;
        }
        let deadline = ticks() + second();
        let mut p = 0u64;
        while ticks() < deadline && !crate::browser::cooperate() {
            let size = link::packet(DNS, 17, deadline, &mut p);
            if size == 0 {
                break;
            }
            if size >= 20
                && u16be(p) == 53
                && u16be(p + 2) == local
                && u16be(p + 4) == size
                && u16be(p + 8) == id
            {
                return answer(p + 8, p + size, host, len);
            }
        }
        attempt = attempt + 1;
    }
    0
}
