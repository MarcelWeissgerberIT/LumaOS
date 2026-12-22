//! TLS 1.3 for one HTTP request. A bounded RSA path or one selected pin
//! per destination, X25519, RSA-PSS and TLS_CHACHA20_POLY1305_SHA256.
//! RFC 8446 §§4, 5 and 7. No resumption, 0-RTT or protocol switching.
use super::*;
#[path = "tls/cert.rs"]
mod cert;
#[path = "tls/hash.rs"]
pub(crate) mod hash;
#[path = "tls/rsa.rs"]
mod rsa;
#[path = "tls/wide.rs"]
mod wide;
#[path = "tls/x25519.rs"]
mod x25519;
use hash::{expand, mac, sha};

const TRUST: u64 = 0xc900_0000;
const NAME_OFFSET: u64 = 64;
const CERT: u64 = TRUST + 512;
const SEED: u64 = TRUST + 0x3000;
const WHEN: u64 = SEED + 32;
const WORK: u64 = TRUST + 0x4000;
const SECRET: u64 = WORK;
const ZERO: u64 = WORK + 32;
const EMPTY: u64 = WORK + 64;
const EARLY: u64 = WORK + 96;
const DERIVED: u64 = WORK + 128;
const SHARED: u64 = WORK + 160;
const HS: u64 = WORK + 192;
const MASTER: u64 = WORK + 224;
const TH: u64 = WORK + 256;
const IN_KEY: u64 = WORK + 320;
const OUT_KEY: u64 = WORK + 384;
const FIN_IN: u64 = WORK + 448;
const FIN_OUT: u64 = WORK + 480;
const SCRATCH: u64 = WORK + 512;
const NONCE: u64 = WORK + 576;
const BASE_POINT: u64 = WORK + 608;
const TRANSCRIPT: u64 = WORK + 0x6000;
const RECORD: u64 = WORK + 0x16000;
pub(super) const TX: u64 = BASE + 0x28000;
const TOTAL: u64 = 0x1c000;
// Public destination mappings follow the scratch area cleared on each fetch.
// [0xc9020000, 0xc9038010), 16-byte header and up to eight fixed entries.
const PINS: u64 = WORK + TOTAL;
const SLOT: u64 = 0x3000;
const MAX_PINS: u64 = 8;
const PIN_HEADER: u64 = 0x4c554d41544c5308;
const LIST_HEADER: u64 = 0x4c554d41544c5309;
fn clear(p: u64, n: u64) {
    let mut i = 0u64;
    while i + 8 <= n {
        save(p + i, 0);
        i = i + 8;
    }
    while i < n {
        set(p + i, 0);
        i = i + 1;
    }
}
fn read24(p: u64) -> u64 {
    (b(p) << 16) | u16be(p + 1)
}
fn put24(p: u64, v: u64) {
    set(p, v >> 16);
    put16(p + 1, v);
}
fn same32(p: u64, q: u64) -> bool {
    let mut d = 0u64;
    let mut i = 0u64;
    while i < 32 {
        d = d | (at(p + i) ^ at(q + i));
        i = i + 8;
    }
    d == 0
}
pub(super) fn wipe() {
    clear(WORK, TOTAL);
}
fn pin(i: u64) -> u64 {
    PINS + 16 + i * SLOT
}
fn valid_pin(p: u64) -> bool {
    at(p) == PIN_HEADER
        && at(p + 8) >= 256
        && at(p + 8) <= 8192
        && at(p + 16) >= 1
        && at(p + 16) <= 253
        && at(p + 24) >= 1
        && at(p + 24) <= 65535
}
fn valid_list() -> bool {
    let count = at(PINS + 8);
    if at(PINS) != LIST_HEADER || count == 0 || count > MAX_PINS {
        return false;
    }
    let mut i = 0u64;
    while i < count {
        let p = pin(i);
        if !valid_pin(p) {
            return false;
        }
        let mut j = 0u64;
        while j < i {
            let prev = pin(j);
            if at(prev + 24) == at(p + 24)
                && at(prev + 16) == at(p + 16)
                && eq(prev + NAME_OFFSET, p + NAME_OFFSET, at(p + 16))
            {
                return false;
            }
            j = j + 1;
        }
        i = i + 1;
    }
    true
}
// Alternative to the explicit leaf pin list. Trusted launcher data, not
// network input. Epoch/count and lengths are LE u64, each DER padded to 8.
const ROOTS: u64 = 0xc904_0000;
const ROOT_LIMIT: u64 = 0x20_0000;
fn aligned(n: u64) -> u64 {
    (n + 7) & (LIMIT - 7)
}
fn root_size() -> u64 {
    let count = at(ROOTS + 16);
    if !eq(ROOTS, b"LUMA_CA1" as *const _ as u64, 8)
        || at(ROOTS + 8) < 1577836800
        || at(ROOTS + 8) > 7258118400
        || count == 0
        || count > 256
    {
        return 0;
    }
    let mut i = 0u64;
    let mut p = ROOTS + 24;
    while i < count {
        if p > ROOTS + ROOT_LIMIT - 8 {
            return 0;
        }
        let n = at(p);
        if n < 256 || n > 8192 {
            return 0;
        }
        p = p + 8 + aligned(n);
        if p > ROOTS + ROOT_LIMIT {
            return 0;
        }
        i = i + 1;
    }
    p - ROOTS
}
pub(super) fn public_roots() -> bool {
    at(TRUST) == 1 && at(ROOTS) != 0
}
pub(super) fn start_clock() {
    save(WHEN, ticks());
}
pub(super) fn now() -> u64 {
    at(TRUST + 32) + crate::paint::div(ticks() - at(WHEN), second())
}
// Only report the number of committed pages. No certificate bytes or
// destination identifiers are exposed to the monitor.
pub(super) fn ram_bytes() -> u64 {
    if public_roots() {
        return PINS - TRUST + ((root_size() + 4095) & (LIMIT - 4095));
    }
    let n = at(PINS + 8);
    if at(TRUST) != 1 || n == 0 || n > MAX_PINS {
        return 0;
    }
    PINS - TRUST + 4096 + n * SLOT
}
pub(super) fn init() {
    // Import the previous single-entry format once into the same table.
    if at(TRUST) != 0 {
        if at(PINS) != 0 || !valid_pin(TRUST) {
            save(TRUST, 0);
            return;
        }
        copy(pin(0), TRUST, 512 + at(TRUST + 8));
        save(PINS, LIST_HEADER);
        save(PINS + 8, 1);
        clear(TRUST, SLOT);
    }
    if at(ROOTS) != 0 {
        if at(PINS) != 0 || root_size() == 0 {
            return;
        }
    } else if !valid_list() {
        return;
    }
    say!(b"TLS SEED\r\n\0");
    let mut i = 0u64;
    while i < 32 {
        set(SEED + i, unsafe { crate::uart_get() });
        i = i + 1;
    }
    wipe();
    set(BASE_POINT, 9);
    sha(b"abc" as *const _ as u64, 3, TH);
    digest(b"abc" as *const _ as u64, 3, TH + 32);
    // FIPS 180-4 and RFC 7748 section 6.1.
    let ok=!same32(SEED,ZERO) && same32(TH,TH+32) && wide::self_test()
        &&same32(TH,b"\xba\x78\x16\xbf\x8f\x01\xcf\xea\x41\x41\x40\xde\x5d\xae\x22\x23\xb0\x03\x61\xa3\x96\x17\x7a\x9c\xb4\x10\xff\x61\xf2\x00\x15\xad" as *const _ as u64)
        &&x25519::compute(b"\x77\x07\x6d\x0a\x73\x18\xa5\x7d\x3c\x16\xc1\x72\x51\xb2\x66\x45\xdf\x4c\x2f\x87\xeb\xc0\x99\x2a\xb1\x77\xfb\xa5\x1d\xb9\x2c\x2a" as *const _ as u64,BASE_POINT,TH)
        &&same32(TH,b"\x85\x20\xf0\x09\x89\x30\xa7\x54\x74\x8b\x7d\xdc\xb4\x3e\xf7\x5a\x0d\xbf\x3a\x0d\x26\x38\x1a\xf4\xeb\xa4\xa9\x8e\xaa\x9b\x4e\x6a" as *const _ as u64);
    wipe();
    if ok {
        save(TRUST, 1);
        say!(b"TLS SELFTEST PASS\r\n\0");
    } else {
        clear(SEED, 32);
        say!(b"TLS DISABLED\r\n\0");
    }
}
fn matches_target(p: u64, t: &http::Target) -> bool {
    if t.name_len != at(p + 16) || t.port != at(p + 24) {
        return false;
    }
    let mut i = 0u64;
    while i < t.name_len {
        if fold(b(t.host + i)) != b(p + NAME_OFFSET + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
pub(super) fn authorize(t: &mut http::Target) -> u64 {
    if at(TRUST) != 1 {
        return 0;
    }
    // The browser runs serially. Clear the last selection before each connection.
    clear(TRUST + 8, SLOT - 8);
    if public_roots() {
        if t.name_len == 0 || t.name_len > 253 {
            return 0;
        }
        save(TRUST + 16, t.name_len);
        save(TRUST + 24, t.port);
        save(TRUST + 32, at(ROOTS + 8));
        save(TRUST + 40, t.ip);
        copy(TRUST + NAME_OFFSET, t.host, t.name_len);
        // Nonzero permits the handshake only. Certificate supplies the key.
        return 1;
    }
    if !valid_list() {
        return 0;
    }
    let mut i = 0u64;
    while i < at(PINS + 8) && !matches_target(pin(i), t) {
        i = i + 1;
    }
    if i == at(PINS + 8) {
        return 0;
    }
    let p = pin(i);
    copy(TRUST + 8, p + 8, 512 - 8 + at(p + 8));
    save(TRUST + 40, t.ip);
    let modulus = cert::pinned(now());
    // An explicit launcher pin may supply the route to a reserved .test
    // service on QEMU's loopback gateway. The name, port, leaf and TLS
    // handshake are still checked. Public roots never use this field.
    if modulus != 0
        && at(p + 48) == 0x0a00_0202
        && t.name_len > 5
        && text_eq(t.host + t.name_len - 5, 5, b".test\0" as *const _ as u64)
    {
        t.ip = 0x0a00_0202;
    }
    modulus
}
macro_rules! label_key {
    ($secret:expr,$name:literal,$context:expr,$size:expr,$out:expr) => {
        expand($secret, $name as *const _ as u64, $context, $size, $out)
    };
}
fn install(secret: u64, label: u64, key: u64, finished: u64) {
    expand(secret, label, TH, 32, SCRATCH);
    label_key!(SCRATCH, b"key\0", 0, 32, key);
    label_key!(SCRATCH, b"iv\0", 0, 12, key + 32);
    if finished != 0 {
        label_key!(SCRATCH, b"finished\0", 0, 32, finished);
    }
}
fn protect(key: u64, seq: u64, r: u64, n: u64, decrypt: bool) -> bool {
    copy(NONCE, key + 32, 12);
    let mut i = 0u64;
    while i < 8 {
        set(NONCE + 11 - i, b(NONCE + 11 - i) ^ (seq >> (8 * i)));
        i = i + 1;
    }
    crate::crypto::tls_record(key, NONCE, r, n, decrypt)
}
fn wrap(p: u64, n: u64, kind: u64, seq: u64) -> u64 {
    set(p, 23);
    put16(p + 1, 0x0303);
    put16(p + 3, n + 17);
    set(p + 5 + n, kind);
    if !protect(OUT_KEY, seq, p, n + 1, false) {
        return 0;
    }
    n + 22
}
// The single HTTP request uses sequence number 0 under the application key.
// close_notify follows with 1. Connections are never reused.
pub(super) fn goodbye() -> u64 {
    set(TX + 5, 1);
    set(TX + 6, 0);
    wrap(TX, 2, 21, 1)
}
pub(super) struct Session {
    stage: u64,
    modulus: u64,
    key_size: u64,
    seq: u64,
    buffered: u64,
    total: u64,
    parsed: u64,
    request: u64,
    pub pending: u64,
    pub received: u64,
    pub closed: bool,
}
impl Session {
    pub(super) fn new(request: u64, modulus: u64) -> Self {
        Self {
            stage: 0,
            modulus,
            key_size: 256,
            seq: 0,
            buffered: 0,
            total: 0,
            parsed: 0,
            request,
            pending: 0,
            received: 0,
            closed: false,
        }
    }
    pub(super) fn hello(&mut self, t: &http::Target) -> u64 {
        wipe();
        let p = TX + 5;
        set(TX, 22);
        put16(TX + 1, 0x0301);
        set(p, 1);
        put16(p + 4, 0x0303);
        // Domain-separated HMAC. The seed comes from the anonymous pipe.
        // Refresh it for the next connection before sending.
        mac(SEED, b"client" as *const _ as u64, 6, p + 6);
        mac(SEED, b"secret" as *const _ as u64, 6, SECRET);
        mac(SEED, b"update" as *const _ as u64, 6, SEED);
        set(p + 38, 0);
        put16(p + 39, 2);
        put16(p + 41, 0x1303);
        set(p + 43, 1);
        set(p + 44, 0);
        let mut q = p + 47;
        if at(TRUST + 40) == 0 {
            put16(q, 0);
            put16(q + 2, 5 + t.name_len);
            put16(q + 4, 3 + t.name_len);
            set(q + 6, 0);
            put16(q + 7, t.name_len);
            copy(q + 9, t.host, t.name_len);
            q = q + 9 + t.name_len;
        }
        // supported_versions, supported_groups, signature_algorithms, key_share
        copy(q,b"\x00\x2b\x00\x03\x02\x03\x04\x00\x0a\x00\x04\x00\x02\x00\x1d\x00\x0d\x00\x0a\x00\x08\x08\x04\x04\x01\x05\x01\x06\x01\x00\x33\x00\x26\x00\x24\x00\x1d\x00\x20" as *const _ as u64,39);
        q = q + 39;
        set(BASE_POINT, 9);
        if !x25519::compute(SECRET, BASE_POINT, q) {
            return 0;
        }
        q = q + 32;
        put16(p + 45, q - p - 47);
        put24(p + 1, q - p - 4);
        put16(TX + 3, q - p);
        self.total = q - p;
        self.parsed = self.total;
        copy(TRANSCRIPT, p, self.total);
        q - TX
    }
    fn server_hello(&mut self, p: u64, n: u64) -> bool {
        if n < 40
            || u16be(p) != 0x0303
            || b(p + 34) != 0
            || u16be(p + 35) != 0x1303
            || b(p + 37) != 0
            || u16be(p + 38) != n - 40
        {
            return false;
        }
        let mut q = p + 40;
        let mut point = 0u64;
        let mut version = false;
        while q + 4 <= p + n {
            let tag = u16be(q);
            let len = u16be(q + 2);
            q = q + 4;
            if len > p + n - q {
                return false;
            }
            if tag == 43 && len == 2 && !version && u16be(q) == 0x0304 {
                version = true;
            } else if tag == 51 && len == 36 && point == 0 && u32be(q) == 0x001d0020 {
                point = q + 4;
            } else {
                return false;
            }
            q = q + len;
        }
        if q != p + n || !version || point == 0 || !x25519::compute(SECRET, point, SHARED) {
            return false;
        }
        sha(ZERO, 0, EMPTY);
        mac(ZERO, ZERO, 32, EARLY);
        label_key!(EARLY, b"derived\0", EMPTY, 32, DERIVED);
        mac(DERIVED, SHARED, 32, HS);
        sha(TRANSCRIPT, self.parsed, TH);
        install(HS, b"s hs traffic\0" as *const _ as u64, IN_KEY, FIN_IN);
        install(HS, b"c hs traffic\0" as *const _ as u64, OUT_KEY, FIN_OUT);
        label_key!(HS, b"derived\0", EMPTY, 32, DERIVED);
        mac(DERIVED, ZERO, 32, MASTER);
        clear(SECRET, 32);
        clear(SHARED, 32);
        clear(HS, 32);
        clear(DERIVED, 32);
        true
    }
    fn extensions(&self, p: u64, n: u64) -> bool {
        if n < 2 || u16be(p) != n - 2 {
            return false;
        }
        let mut q = p + 2;
        let mut sni = false;
        let mut groups = false;
        while q + 4 <= p + n {
            let tag = u16be(q);
            let len = u16be(q + 2);
            q = q + 4;
            if len > p + n - q {
                return false;
            }
            if tag == 0 && len == 0 && !sni {
                sni = true;
            } else if tag == 10 && len >= 4 && len & 1 == 0 && u16be(q) == len - 2 && !groups {
                groups = true;
            } else {
                return false;
            }
            q = q + len;
        }
        q == p + n
    }
    fn certificate(&mut self, p: u64, n: u64) -> bool {
        if n < 9 || b(p) != 0 || read24(p + 1) != n - 4 {
            return false;
        }
        let mut q = p + 4;
        let mut count = 0u64;
        while q + 5 <= p + n {
            count = count + 1;
            let size = read24(q);
            if count > 6 || size == 0 || size > 8192 || size > p + n - q - 5 {
                return false;
            }
            if !public_roots() && q == p + 4 && (size != at(TRUST + 8) || !eq(q + 3, CERT, size)) {
                return false;
            }
            q = q + 3 + size;
            if u16be(q) != 0 {
                return false;
            }
            q = q + 2;
        }
        if q != p + n {
            return false;
        }
        if public_roots() {
            self.modulus = cert::path(p + 4, p + n, now(), &mut self.key_size);
            return self.modulus != 0;
        }
        true
    }
    fn finish(&mut self, p: u64) -> bool {
        sha(TRANSCRIPT, self.parsed - 36, TH);
        mac(FIN_IN, TH, 32, SCRATCH);
        if !same32(p, SCRATCH) {
            return false;
        }
        sha(TRANSCRIPT, self.parsed, TH);
        put32(TX + 5, 0x14000020);
        mac(FIN_OUT, TH, 32, TX + 9);
        let first = wrap(TX, 36, 22, 0);
        if first == 0 {
            return false;
        }
        install(MASTER, b"s ap traffic\0" as *const _ as u64, IN_KEY, 0);
        install(MASTER, b"c ap traffic\0" as *const _ as u64, OUT_KEY, 0);
        clear(MASTER, 32);
        clear(FIN_IN, 64);
        self.seq = 0;
        copy(TX + first + 5, REQUEST, self.request);
        let second = wrap(TX + first, self.request, 23, 0);
        if second == 0 {
            return false;
        }
        self.pending = first + second;
        true
    }
    fn handshake(&mut self, p: u64, n: u64) -> bool {
        if n == 0 || n > 65535 - self.total {
            return false;
        }
        copy(TRANSCRIPT + self.total, p, n);
        self.total = self.total + n;
        while self.parsed + 4 <= self.total {
            let msg = TRANSCRIPT + self.parsed;
            let size = read24(msg + 1);
            if size > 65531 {
                return false;
            }
            if self.parsed + 4 + size > self.total {
                break;
            }
            let data = msg + 4;
            let kind = b(msg);
            self.parsed = self.parsed + 4 + size;
            let ok = match self.stage {
                0 => kind == 2 && self.parsed == self.total && self.server_hello(data, size),
                1 => kind == 8 && self.extensions(data, size),
                2 => kind == 11 && self.certificate(data, size),
                3 => {
                    sha(TRANSCRIPT, msg - TRANSCRIPT, TH);
                    kind == 15
                        && size == self.key_size + 4
                        && u16be(data) == 0x0804
                        && u16be(data + 2) == self.key_size
                        && rsa::handshake(self.modulus, self.key_size, data + 4, TH)
                }
                4 => kind == 20 && size == 32 && self.parsed == self.total && self.finish(data),
                _ => false,
            };
            if !ok {
                return false;
            }
            self.stage = self.stage + 1;
        }
        true
    }
    fn record(&mut self, n: u64) -> bool {
        let kind = b(RECORD);
        let p = RECORD + 5;
        if u16be(RECORD + 1) != 0x0303 {
            return false;
        }
        if kind == 20 {
            return self.stage < 5 && n == 1 && b(p) == 1;
        }
        if self.stage == 0 {
            return kind == 22 && n <= 16384 && self.handshake(p, n);
        }
        if kind != 23 || n < 17 || n > 16640 || !protect(IN_KEY, self.seq, RECORD, n - 16, true) {
            return false;
        }
        self.seq = self.seq + 1;
        let mut len = n - 16;
        while len > 0 && b(p + len - 1) == 0 {
            len = len - 1;
        }
        if len == 0 || len > 16385 {
            return false;
        }
        len = len - 1;
        let tag = b(p + len);
        if self.stage < 5 {
            return tag == 22 && self.handshake(p, len);
        }
        if self.pending != 0 {
            return false;
        }
        if tag == 21 && len == 2 && b(p) == 1 && b(p + 1) == 0 {
            self.closed = true;
            return true;
        }
        if tag == 22 {
            // Discard session offers and leave the keys unchanged.
            let mut off = 0u64;
            while off + 4 <= len {
                if b(p + off) != 4 {
                    return false;
                }
                off = off + 4 + read24(p + off + 1);
            }
            return off == len;
        }
        if tag != 23 || len > WINDOW - self.received {
            return false;
        }
        copy(RESPONSE + self.received, p, len);
        self.received = self.received + len;
        true
    }
    pub(super) fn feed(&mut self, mut p: u64, mut n: u64) -> bool {
        while n > 0 {
            if self.closed {
                return false;
            }
            let mut need = 5u64;
            if self.buffered >= 5 {
                need = 5 + u16be(RECORD + 3);
            }
            if need > 16645 || need <= self.buffered {
                return false;
            }
            let take = if n < need - self.buffered {
                n
            } else {
                need - self.buffered
            };
            copy(RECORD + self.buffered, p, take);
            p = p + take;
            n = n - take;
            self.buffered = self.buffered + take;
            if self.buffered >= 5 && self.buffered == 5 + u16be(RECORD + 3) {
                if !self.record(self.buffered - 5) {
                    return false;
                }
                self.buffered = 0;
            }
        }
        true
    }
}

// Reuse SHA-256 for local ELF admission checks and WebAuthn.
pub(super) fn digest(p: u64, n: u64, out: u64) {
    // A browser connection may be suspended during this syscall.
    const EXTERNAL: u64 = ROOTS + ROOT_LIMIT;
    hash::digest_at(0, p, n, out, EXTERNAL);
    clear(EXTERNAL, 704);
}
