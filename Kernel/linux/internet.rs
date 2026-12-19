//! Genau ein aktiver TCP-Strom im Gast. Das Programm sieht nur die drei
//! Testnetz-Adressen aus /etc/hosts. DNS und SNI werden dem Ziel zugeordnet.
//! Keine Weitergabe von Dateideskriptoren an das Hostsystem.
use super::{abi, error, session};
use crate::{
    memory::{read, write},
    net::{self, wire},
    vault,
};

#[path = "mcp.rs"]
mod mcp;

const OWNER: u64 = 0xce200000;
const DATA: u64 = OWNER + 4096;
const CAP: u64 = 32768;
const MASK: u64 = 0xffffffff;
const MAX: u64 = 0xffffffffffffffff;

fn at(p: u64) -> u64 {
    unsafe { read(p) }
}
fn save(p: u64, v: u64) {
    unsafe { write(p, v) }
}
pub(super) fn allowed() -> bool {
    session::online() && net::online()
}
pub(super) fn reset() {
    mcp::reset();
    disconnect();
}
fn disconnect() {
    wire::close();
    vault::clear(OWNER, 4096 + CAP);
}
pub(super) fn close(obj: u64) {
    if mcp::owns(obj) {
        mcp::reset();
    }
    if obj == at(OWNER) {
        disconnect();
    }
}
pub(super) fn ready(obj: u64) -> u64 {
    // Ein bestehender Socket muss auch nach Geräteausfall den Fehler
    // melden können. Für neue Verbindungen bleibt ein aktives Gerät nötig.
    if !session::online() {
        return 0x18;
    }
    if mcp::owns(obj) {
        return mcp::ready();
    }
    if obj != at(OWNER) {
        return 0;
    }
    let bits = wire::ready();
    if at(obj + 40) & 1 != 0 {
        bits | 0x2001
    } else {
        bits
    }
}
fn connect(t: u64, obj: u64, p: u64, len: u64) -> u64 {
    if at(OWNER) == obj || mcp::owns(obj) {
        return error(106);
    }
    if len < 16 {
        return error(22);
    }
    if !abi::valid(t, p, 16, false) {
        return error(14);
    }
    let ip = abi::load(t, p + 4, 4);
    if ip == mcp::ADDRESS && abi::load(t, p, 2) == 2 && abi::load(t, p + 2, 2) == 0x3d22 {
        return mcp::open(obj);
    }
    if at(OWNER) != 0 {
        return error(11);
    }
    let id = ip >> 24;
    if abi::load(t, p, 2) != 2
        || abi::load(t, p + 2, 2) != 0xbb01
        || ip & 0xffffff != 0x0200c0
        || id < 1
        || id > 3
    {
        return error(13);
    }
    let local = wire::open(id);
    if local == 0 {
        return error(111);
    }
    save(OWNER, obj);
    save(obj + 24, ip);
    save(obj + 32, local);
    0
}

fn address(t: u64, obj: u64, p: u64, size: u64, peer: bool) -> u64 {
    if obj != at(OWNER) && !mcp::owns(obj) {
        return error(107);
    }
    if !abi::valid(t, size, 4, true) {
        return error(14);
    }
    if abi::load(t, size, 4) < 16 {
        return error(22);
    }
    if !abi::valid(t, p, 16, true) {
        return error(14);
    }
    let port = if peer && mcp::owns(obj) {
        mcp::PORT
    } else if peer {
        443
    } else {
        at(obj + 32)
    };
    let ip = if peer || mcp::owns(obj) {
        at(obj + 24)
    } else {
        0x0f02000a
    };
    abi::store(
        t,
        p,
        8,
        2 | ((port >> 8) << 16) | ((port & 255) << 24) | (ip << 32),
    );
    abi::store(t, p + 8, 8, 0);
    abi::store(t, size, 4, 16);
    0
}
fn option(t: u64, obj: u64, level: u64, key: u64, p: u64, size: u64, query: bool) -> u64 {
    if !query {
        if size != 4 || !abi::valid(t, p, 4, false) {
            return error(22);
        }
        let value = abi::load(t, p, 4);
        if level == 6 && key == 1 && value <= 1 {
            // Der synchrone TCP-Sender puffert keine kleinen Segmente per Nagle.
            save(obj + 48, value);
            return 0;
        }
        return error(92);
    }
    if !abi::valid(t, size, 4, true) || !abi::valid(t, p, 4, true) {
        return error(14);
    }
    if abi::load(t, size, 4) < 4 {
        return error(22);
    }
    let v = if level == 1 && key == 4 {
        if obj == at(OWNER) {
            wire::take_error()
        } else {
            0
        }
    } else if level == 1 && key == 3 {
        1
    } else if level == 6 && key == 1 {
        at(obj + 48)
    } else {
        return error(92);
    };
    abi::store(t, p, 4, v);
    abi::store(t, size, 4, 4);
    0
}

fn stream(t: u64, obj: u64, p: u64, n: u64, send: bool, flags: u64) -> u64 {
    if mcp::owns(obj) {
        return mcp::stream(t, obj, p, n, send, flags);
    }
    if obj != at(OWNER) {
        return error(107);
    }
    let allowed = if send { 0xc040u64 } else { 0x42u64 };
    if flags & (MASK - allowed) != 0 {
        return error(95);
    }
    if n == 0 {
        return 0;
    }
    let len = if n > CAP { CAP } else { n };
    if send {
        if at(obj + 40) & 2 != 0 {
            return error(32);
        }
        if !abi::transfer(t, p, DATA, len, false) {
            return error(14);
        }
        let ok = wire::send(DATA, len);
        vault::clear(DATA, len);
        if ok {
            len
        } else {
            let code = wire::take_error();
            error(if code == 0 { 13 } else { code })
        }
    } else {
        if at(obj + 40) & 1 != 0 {
            return 0;
        }
        if !abi::valid(t, p, len, true) {
            return error(14);
        }
        let got = wire::receive(DATA, len, flags & 2 != 0);
        if got == MAX {
            return error(11);
        }
        if got == 0 {
            // Bereits empfangene Bytes zuerst ausliefern, danach den Fehler.
            return error(wire::take_error());
        }
        let ok = abi::transfer(t, p, DATA, got, true);
        vault::clear(DATA, got);
        if ok {
            session::received(at(obj + 24) >> 24);
            got
        } else {
            error(14)
        }
    }
}

fn vectors(t: u64, obj: u64, p: u64, count: u64, send: bool, flags: u64) -> u64 {
    if count > 64 || flags & 2 != 0 {
        return error(22);
    }
    if !abi::valid(t, p, count * 16, false) {
        return error(14);
    }
    let mut i = 0u64;
    let mut done = 0u64;
    while i < count && done < CAP {
        let v = p + i * 16;
        let size = abi::load(t, v + 8, 8);
        let limit = if size > CAP - done { CAP - done } else { size };
        let r = stream(t, obj, abi::load(t, v, 8), limit, send, flags);
        if r > limit {
            return if done == 0 { r } else { done };
        }
        done = done + r;
        if r < size {
            break;
        }
        i = i + 1;
    }
    done
}

pub(super) fn call(nr: u64, ctx: u64, t: u64, obj: u64) -> u64 {
    if !session::online() {
        return error(13);
    }
    let b = at(ctx + 8);
    let c = at(ctx + 16);
    let d = at(ctx + 24);
    let e = at(ctx + 32);
    let f = at(ctx + 40);
    match nr {
        29 => {
            if b != 0x5421 {
                return error(25);
            }
            if !abi::valid(t, c, 4, false) {
                return error(14);
            }
            save(obj + 16, if abi::load(t, c, 4) != 0 { 0x800 } else { 0 });
            0
        }
        203 => connect(t, obj, b, c),
        204 | 205 => address(t, obj, b, c, nr == 205),
        208 | 209 => option(t, obj, b & MASK, c & MASK, d, e, nr == 209),
        210 => {
            if obj != at(OWNER) && !mcp::owns(obj) {
                return error(107);
            }
            if b > 2 {
                return error(22);
            }
            save(obj + 40, at(obj + 40) | (b + 1));
            0
        }
        63 | 64 => stream(t, obj, b, c, nr == 64, 0),
        65 | 66 => vectors(t, obj, b, c, nr == 66, 0),
        206 | 207 => {
            if e != 0 {
                if nr == 206 {
                    return error(106);
                }
                let r = address(t, obj, e, f, true);
                if r != 0 {
                    return r;
                }
            }
            stream(t, obj, b, c, nr == 206, d & MASK)
        }
        211 | 212 => {
            if !abi::valid(t, b, 56, nr == 212) {
                return error(14);
            }
            if abi::load(t, b, 8) != 0 || abi::load(t, b + 40, 8) != 0 {
                return error(95);
            }
            if nr == 212 {
                abi::store(t, b + 48, 4, 0);
            }
            vectors(
                t,
                obj,
                abi::load(t, b + 16, 8),
                abi::load(t, b + 24, 8),
                nr == 211,
                c & MASK,
            )
        }
        _ => error(38),
    }
}
