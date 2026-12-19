//! Enges Vertrauensprofil. Nur das vom Benutzer vorab gewählte DER-Blatt,
//! exakter SAN, Gültigkeitszeitraum und RSA-2048 mit öffentlichem Exponent 65537.
//! Kein Zertifikatsdownload, keine Kettensuche und kein Namensrückfall auf CN.
use super::*;

struct Der {
    p: u64,
    end: u64,
    ok: bool,
}
impl Der {
    fn new(p: u64, n: u64) -> Self {
        Self {
            p,
            end: p + n,
            ok: true,
        }
    }
    fn len(&self) -> u64 {
        self.end - self.p
    }
    fn done(&self) -> bool {
        self.ok && self.p == self.end
    }
    fn tag(&self) -> u64 {
        if self.ok && self.p < self.end {
            b(self.p)
        } else {
            0
        }
    }
    fn take(&mut self, tag: u64) -> Self {
        if self.len() >= 2 && tag != 0 && self.tag() == tag {
            let mut size = b(self.p + 1);
            self.p = self.p + 2;
            if size == 129 && self.len() > 0 && b(self.p) >= 128 {
                size = b(self.p);
                self.p = self.p + 1;
            } else if size == 130 && self.len() >= 2 && b(self.p) > 0 {
                size = u16be(self.p);
                self.p = self.p + 2;
            } else if size >= 128 {
                self.ok = false;
            }
            if self.ok && size <= self.len() {
                let start = self.p;
                self.p = self.p + size;
                return Self::new(start, size);
            }
        }
        self.ok = false;
        Self {
            p: 0,
            end: 0,
            ok: false,
        }
    }
    fn matches(&self, v: u64, n: u64) -> bool {
        self.ok && self.len() == n && eq(self.p, v, n)
    }
}
// Sekunden ab 1970, UTC. GeneralizedTime und UTCTime mit Sekunden und Z.
fn instant(d: &mut Der) -> u64 {
    let tag = d.tag();
    let item = d.take(tag);
    if !item.ok
        || !((tag == 23 && item.len() == 13) || (tag == 24 && item.len() == 15))
        || b(item.end - 1) != 90
    {
        return LIMIT;
    }
    let mut p = item.p;
    let mut i = 0u64;
    let buf = WORK + 0x3f00;
    while p + 2 < item.end {
        let a = b(p);
        let c = b(p + 1);
        if a < 48 || a > 57 || c < 48 || c > 57 {
            return LIMIT;
        }
        set(buf + i, 10 * (a - 48) + c - 48);
        i = i + 1;
        p = p + 2;
    }
    let y = if tag == 23 {
        b(buf) + if b(buf) < 50 { 2000 } else { 1900 }
    } else {
        100 * b(buf) + b(buf + 1)
    };
    let q = buf + i - 5;
    let month = b(q);
    let day = b(q + 1);
    if y < 1970
        || y > 2199
        || month < 1
        || month > 12
        || day < 1
        || b(q + 2) > 23
        || b(q + 3) > 59
        || b(q + 4) > 59
    {
        return LIMIT;
    }
    let mut yr = 1970u64;
    let mut days = 0u64;
    while yr <= y {
        let leap = yr & 3 == 0 && yr != 2100;
        if yr < y {
            days = days + if leap { 366 } else { 365 };
        } else {
            let mut m = 1u64;
            while m <= month {
                let dur = match m {
                    2 => {
                        if leap {
                            29u64
                        } else {
                            28
                        }
                    }
                    4 | 6 | 9 | 11 => 30,
                    _ => 31,
                };
                if m < month {
                    days = days + dur;
                } else if day > dur {
                    return LIMIT;
                }
                m = m + 1;
            }
        }
        yr = yr + 1;
    }
    ((days + day - 1) * 24 + b(q + 2)) * 3600 + b(q + 3) * 60 + b(q + 4)
}
fn names(outer: &mut Der, t: &http::Target) -> bool {
    let mut list = outer.take(48);
    let mut found = false;
    while list.tag() != 0 {
        let tag = list.tag();
        let entry = list.take(tag);
        if tag == 135 && t.ip != 0 && entry.len() == 4 && u32be(entry.p) == t.ip {
            found = true;
        }
        if tag == 130 && t.ip == 0 && entry.len() == t.name_len {
            let mut i = 0u64;
            while i < t.name_len && fold(b(t.host + i)) == fold(b(entry.p + i)) {
                i = i + 1;
            }
            if i == t.name_len {
                found = true;
            }
        }
    }
    list.done() && outer.done() && found
}
fn extensions(tbs: &mut Der, t: &http::Target) -> bool {
    let mut ext = tbs.take(163);
    let mut list = ext.take(48);
    let mut found = false;
    while list.tag() == 48 {
        let mut item = list.take(48);
        let oid = item.take(6);
        let critical = item.tag() == 1;
        if critical && !item.take(1).matches(b"\xff" as *const _ as u64, 1) {
            return false;
        }
        let mut value = item.take(4);
        if !item.done() || !oid.ok || !value.ok {
            return false;
        }
        if oid.len() == 3 && u16be(oid.p) == 0x551d {
            match b(oid.p + 2) {
                17 => {
                    if found || !names(&mut value, t) {
                        return false;
                    }
                    found = true;
                }
                15 => {
                    let bits = value.take(3);
                    if !value.done() || bits.len() < 2 || b(bits.p + 1) & 128 == 0 {
                        return false;
                    }
                }
                37 => {
                    let mut keys = value.take(48);
                    let mut server = false;
                    while keys.tag() == 6 {
                        if keys
                            .take(6)
                            .matches(b"\x2b\x06\x01\x05\x05\x07\x03\x01" as *const _ as u64, 8)
                        {
                            server = true;
                        }
                    }
                    if !value.done() || !keys.done() || !server {
                        return false;
                    }
                }
                19 => {
                    let basic = value.take(48);
                    if !basic.done() || !value.done() {
                        return false;
                    }
                }
                _ => {
                    if critical {
                        return false;
                    }
                }
            }
        } else if critical {
            return false;
        }
    }
    tbs.done() && ext.done() && list.done() && found
}
pub(super) fn modulus(t: &http::Target, now: u64) -> u64 {
    let mut input = Der::new(CERT, at(TRUST + 8));
    let mut cert = input.take(48);
    let mut tbs = cert.take(48);
    cert.take(48);
    cert.take(3);
    if !input.done()
        || !cert.done()
        || !tbs.take(160).matches(b"\x02\x01\x02" as *const _ as u64, 3)
    {
        return 0;
    }
    tbs.take(2);
    tbs.take(48);
    tbs.take(48);
    let mut times = tbs.take(48);
    let from = instant(&mut times);
    let to = instant(&mut times);
    if !times.done() || from > now || now > to || to == LIMIT {
        return 0;
    }
    tbs.take(48);
    let mut spki = tbs.take(48);
    if !spki.take(48).matches(
        b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01\x01\x05\x00" as *const _ as u64,
        13,
    ) {
        return 0;
    }
    let mut bits = spki.take(3);
    if !spki.done() || bits.len() < 1 || b(bits.p) != 0 {
        return 0;
    }
    bits.p = bits.p + 1;
    let mut pubkey = bits.take(48);
    let n = pubkey.take(2);
    let e = pubkey.take(2);
    if !bits.done()
        || !pubkey.done()
        || n.len() != 257
        || b(n.p) != 0
        || b(n.p + 1) < 128
        || b(n.end - 1) & 1 == 0
        || !e.matches(b"\x01\x00\x01" as *const _ as u64, 3)
        || !extensions(&mut tbs, t)
    {
        return 0;
    }
    n.p + 1
}

// Nur öffentliche Signaturprüfung nach RFC 8017. 64 Wörter zu 32 Bit.
const R: u64 = WORK + 0x4000;
const N: u64 = R + 512;
const SIG: u64 = N + 512;
const ACC: u64 = SIG + 512;
const EM: u64 = ACC + 512;
const BUFF: u64 = EM + 256;
fn ge(x: u64) -> bool {
    let mut i = 64u64;
    while i != 0 {
        i = i - 1;
        let a = at(x + 8 * i);
        let c = at(N + 8 * i);
        if a != c {
            return a > c;
        }
    }
    true
}
fn add(x: u64, y: u64) {
    let mut carry = 0u64;
    let mut i = 0u64;
    while i < 512 {
        let v = at(x + i) + at(y + i) + carry;
        save(x + i, v & MASK);
        carry = v >> 32;
        i = i + 8;
    }
    if carry != 0 || ge(x) {
        let mut borrow = 0u64;
        i = 0;
        while i < 512 {
            let v = at(x + i) - at(N + i) - borrow;
            save(x + i, v & MASK);
            borrow = v >> 63;
            i = i + 8;
        }
    }
}
fn product(rhs: u64) {
    clear(ACC, 512);
    let mut i = 2048u64;
    while i != 0 {
        i = i - 1;
        add(ACC, ACC);
        if (at(rhs + 8 * (i >> 5)) >> (i & 31)) & 1 != 0 {
            add(ACC, R);
        }
    }
    copy(R, ACC, 512);
}
pub(super) fn verify(modulus: u64, sig: u64, transcript: u64) -> bool {
    if modulus == 0 {
        return false;
    }
    let mut i = 0u64;
    while i < 64 {
        save(N + 8 * i, u32be(modulus + 252 - 4 * i));
        save(SIG + 8 * i, u32be(sig + 252 - 4 * i));
        i = i + 1;
    }
    if ge(SIG) {
        return false;
    }
    copy(R, SIG, 512);
    i = 0;
    while i < 16 {
        product(R);
        i = i + 1;
    }
    product(SIG);
    i = 0;
    while i < 64 {
        put32(EM + 252 - i * 4, at(R + i * 8));
        i = i + 1;
    }
    if b(EM + 255) != 188 || b(EM) & 128 != 0 {
        return false;
    }
    // EMSA-PSS, SHA-256, MGF1-SHA256 und 32 Bytes Salt.
    copy(BUFF, EM + 223, 32);
    i = 0;
    while i < 223 {
        put32(BUFF + 32, i >> 5);
        sha(BUFF, 36, BUFF + 64);
        let mut j = 0u64;
        while j < 32 && i < 223 {
            set(EM + i, b(EM + i) ^ b(BUFF + 64 + j));
            i = i + 1;
            j = j + 1;
        }
    }
    set(EM, b(EM) & 127);
    i = 0;
    while i < 190 {
        if b(EM + i) != 0 {
            return false;
        }
        i = i + 1;
    }
    if b(EM + 190) != 1 {
        return false;
    }
    i = 0;
    while i < 64 {
        set(BUFF + i, 32);
        i = i + 1;
    }
    copy(
        BUFF + 64,
        b"TLS 1.3, server CertificateVerify\0" as *const _ as u64,
        34,
    );
    copy(BUFF + 98, transcript, 32);
    sha(BUFF, 130, BUFF + 8);
    clear(BUFF, 8);
    copy(BUFF + 40, EM + 191, 32);
    sha(BUFF, 72, BUFF + 96);
    eq(BUFF + 96, EM + 223, 32)
}
