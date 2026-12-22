//! Bounded X.509 server paths, RFC 5280 and RFC 9525. No operating-system
//! certificate API or fetching of issuer certificates. Match the exact DER
//! issuer and subject, with a preselected public root or explicit leaf pin.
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
// UTC seconds since 1970. GeneralizedTime and UTCTime include seconds and Z.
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

// RFC 9525. The reference is the URL host before DNS resolution. A wildcard
// can replace only one complete label and needs a multi-label DNS suffix.
// Retain exact-only matching for explicit pins.
fn matches_dns(entry: &Der, public: bool) -> bool {
    let host = TRUST + NAME_OFFSET;
    let n = at(TRUST + 16);
    let mut i = 0u64;
    let mut j = 0u64;
    if public && entry.len() > 3 && u16be(entry.p) == 0x2a2e {
        while i < n && b(host + i) != 46 {
            i = i + 1;
        }
        if i == 0 || i == n {
            return false;
        }
        let mut k = i + 1;
        while k < n && b(host + k) != 46 {
            k = k + 1;
        }
        if k == n {
            return false;
        }
        j = 1;
    }
    if entry.len() - j != n - i {
        return false;
    }
    while i < n {
        if fold(b(host + i)) != fold(b(entry.p + j)) {
            return false;
        }
        i = i + 1;
        j = j + 1;
    }
    true
}

fn names(outer: &mut Der, public: bool) -> bool {
    let ip = at(TRUST + 40);
    let mut list = outer.take(48);
    let mut found = false;
    while list.tag() != 0 {
        let tag = list.tag();
        let entry = list.take(tag);
        if !entry.ok || entry.len() == 0 || (tag == 135 && entry.len() != 4 && entry.len() != 16) {
            return false;
        }
        if tag == 135 && ip != 0 && entry.len() == 4 && u32be(entry.p) == ip {
            found = true;
        }
        if tag == 130 && ip == 0 && matches_dns(&entry, public) {
            found = true;
        }
    }
    list.done() && outer.done() && found
}

fn basic_constraints(value: &mut Der, ca: bool, below: u64) -> bool {
    let mut basic = value.take(48);
    if ca {
        if !basic.take(1).matches(b"\xff" as *const _ as u64, 1) {
            return false;
        }
        if basic.tag() == 2 {
            let path = basic.take(2);
            if path.len() != 1 || b(path.p) > 127 || b(path.p) < below {
                return false;
            }
        }
    }
    value.done() && basic.done()
}

fn usage(value: &mut Der, ca: bool) -> bool {
    let bits = value.take(3);
    if !value.done()
        || bits.len() < 2
        || bits.len() > 3
        || b(bits.p) > 7
        || (b(bits.end - 1) & ((1 << b(bits.p)) - 1)) != 0
    {
        return false;
    }
    let mask = b(bits.p + 1);
    if ca {
        mask & 4 != 0
    } else {
        mask & 132 == 128
    }
}

fn server_auth(value: &mut Der) -> bool {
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
    value.done() && keys.done() && server
}

fn extensions(tbs: &mut Der, ca: bool, below: u64, public: bool) -> bool {
    let mut ext = tbs.take(163);
    let mut list = ext.take(48);
    let first = list.p;
    let mut identified = false;
    let mut authority = false;
    let mut signing = false;
    let mut count = 0u64;
    while list.tag() == 48 {
        count = count + 1;
        if count > 32 {
            return false;
        }
        let mut prev = Der::new(first, list.p - first);
        let mut item = list.take(48);
        let oid = item.take(6);
        while prev.tag() == 48 {
            if prev.take(48).take(6).matches(oid.p, oid.len()) {
                return false;
            }
        }
        let critical = item.tag() == 1;
        if critical && !item.take(1).matches(b"\xff" as *const _ as u64, 1) {
            return false;
        }
        let mut value = item.take(4);
        if !item.done() || oid.len() == 0 || !value.ok {
            return false;
        }
        // RFC 7633 TLS Feature. We cannot satisfy Must-Staple or verify
        // other per-certificate TLS feature requirements in this profile.
        if oid.matches(b"\x2b\x06\x01\x05\x05\x07\x01\x18" as *const _ as u64, 8) {
            return false;
        }
        let id = if oid.len() == 3 && u16be(oid.p) == 0x551d {
            b(oid.p + 2)
        } else {
            0u64
        };
        match id {
            17 => {
                if ca {
                    if critical {
                        return false;
                    }
                } else {
                    if !names(&mut value, public) {
                        return false;
                    }
                    identified = true;
                }
            }
            15 => {
                if !usage(&mut value, ca) {
                    return false;
                }
                signing = true;
            }
            37 => {
                if !server_auth(&mut value) {
                    return false;
                }
            }
            19 => {
                if (ca && !critical) || !basic_constraints(&mut value, ca, below) {
                    return false;
                }
                authority = true;
            }
            // Never ignore name or policy restrictions, even noncritical.
            30 | 33 | 36 | 54 => return false,
            _ => {
                if critical {
                    return false;
                }
            }
        }
    }
    tbs.done() && ext.done() && list.done() && if ca { authority && signing } else { identified }
}

fn signature_hash(alg: &Der) -> u64 {
    if alg.len() != 13
        || !eq(
            alg.p,
            b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01" as *const _ as u64,
            10,
        )
        || u16be(alg.p + 11) != 0x0500
    {
        return 0;
    }
    match b(alg.p + 10) {
        11 => 32,
        12 => 48,
        13 => 64,
        _ => 0,
    }
}

struct Certificate {
    issuer: Der,
    subject: Der,
    key: u64,
    bytes: u64,
    tbs: u64,
    tbs_len: u64,
    sig: u64,
    sig_n: u64,
    hash: u64,
}
impl Certificate {
    fn new() -> Self {
        Self {
            issuer: Der::new(0, 0),
            subject: Der::new(0, 0),
            key: 0,
            bytes: 0,
            tbs: 0,
            tbs_len: 0,
            sig: 0,
            sig_n: 0,
            hash: 0,
        }
    }

    fn parse(&mut self, src: u64, n: u64, now: u64, ca: bool, below: u64, public: bool) -> bool {
        let mut input = Der::new(src, n);
        let mut cert = input.take(48);
        self.tbs = cert.p;
        let mut tbs = cert.take(48);
        self.tbs_len = cert.p - self.tbs;
        let alg = cert.take(48);
        let sig = cert.take(3);
        if !input.done()
            || !cert.done()
            || sig.len() < 2
            || b(sig.p) != 0
            || !tbs.take(160).matches(b"\x02\x01\x02" as *const _ as u64, 3)
        {
            return false;
        }
        self.sig = sig.p + 1;
        self.sig_n = sig.len() - 1;
        self.hash = signature_hash(&alg);
        let serial = tbs.take(2);
        if serial.len() == 0
            || serial.len() > 20
            || b(serial.p) >= 128
            || (serial.len() > 1 && b(serial.p) == 0 && b(serial.p + 1) < 128)
            || !tbs.take(48).matches(alg.p, alg.len())
        {
            return false;
        }
        self.issuer = tbs.take(48);
        let mut times = tbs.take(48);
        let from = instant(&mut times);
        let to = instant(&mut times);
        if !times.done() || from > now || now > to || to == LIMIT {
            return false;
        }
        self.subject = tbs.take(48);
        let mut spki = tbs.take(48);
        if self.issuer.len() == 0
            || (ca && self.subject.len() == 0)
            || !spki.take(48).matches(
                b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x01\x01\x05\x00" as *const _ as u64,
                13,
            )
        {
            return false;
        }
        let mut bits = spki.take(3);
        if !spki.done() || bits.len() < 1 || b(bits.p) != 0 {
            return false;
        }
        bits.p = bits.p + 1;
        let mut pubkey = bits.take(48);
        let modulus = pubkey.take(2);
        let e = pubkey.take(2);
        if !bits.done()
            || !pubkey.done()
            || modulus.len() < 1
            || !rsa::supported(modulus.len() - 1)
            || b(modulus.p) != 0
            || b(modulus.p + 1) < 128
            || b(modulus.end - 1) & 1 == 0
            || !e.matches(b"\x01\x00\x01" as *const _ as u64, 3)
            || !extensions(&mut tbs, ca, below, public)
        {
            return false;
        }
        self.key = modulus.p + 1;
        self.bytes = modulus.len() - 1;
        true
    }

    fn signed_by(&self, parent: &Self) -> bool {
        self.issuer.matches(parent.subject.p, parent.subject.len())
            && self.sig_n == parent.bytes
            && rsa::issuer(
                parent.key,
                parent.bytes,
                self.sig,
                self.tbs,
                self.tbs_len,
                self.hash,
            )
    }

    fn trusted(&self, now: u64, below: u64) -> bool {
        let mut p = ROOTS + 24;
        let mut i = 0u64;
        while i < at(ROOTS + 16) {
            let n = at(p);
            let mut root = Self::new();
            if root.parse(p + 8, n, now, true, below, true) && self.signed_by(&root) {
                return true;
            }
            p = p + 8 + aligned(n);
            i = i + 1;
        }
        false
    }
    fn chain(&self, p: u64, end: u64, now: u64, depth: u64) -> bool {
        if self.trusted(now, depth) {
            return true;
        }
        if p >= end || depth >= 3 {
            return false;
        }
        let mut next = Certificate::new();
        let n = read24(p);
        next.parse(p + 3, n, now, true, depth, true)
            && self.signed_by(&next)
            && next.chain(p + 5 + n, end, now, depth + 1)
    }
}

// Input framing and empty per-entry extensions checked by Session. Accept
// only an ordered path. Peer-sent roots never become trust anchors.
pub(super) fn path(p: u64, end: u64, now: u64, size: &mut u64) -> u64 {
    let mut leaf = Certificate::new();
    let n = read24(p);
    if !leaf.parse(p + 3, n, now, false, 0, true) || !leaf.chain(p + 5 + n, end, now, 0) {
        return 0;
    }
    *size = leaf.bytes;
    leaf.key
}

pub(super) fn pinned(now: u64) -> u64 {
    let mut leaf = Certificate::new();
    if leaf.parse(CERT, at(TRUST + 8), now, false, 0, false) && leaf.bytes == 256 {
        leaf.key
    } else {
        0
    }
}
