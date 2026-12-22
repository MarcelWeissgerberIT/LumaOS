//! SHA-256, HMAC and single-block HKDF-Expand-Label for TLS 1.3.
//! All internal HMAC keys are exactly 32 bytes long.
use super::*;
const H: u64 = WORK + 0x1000;
const W: u64 = H + 64;
const TAIL: u64 = W + 512;
const INFO: u64 = TAIL + 128;
const PAD: u64 = INFO + 128;
fn rot(v: u64, n: u64) -> u64 {
    (v >> n) | ((v << (32 - n)) & MASK)
}
// Keep the round constants and scalar compressor shared with the account
// KDF. The latter owns its state and schedule, independent of TLS scratch.
pub(crate) fn constants() -> u64 {
    b"\x42\x8a\x2f\x98\x71\x37\x44\x91\xb5\xc0\xfb\xcf\xe9\xb5\xdb\xa5\x39\x56\xc2\x5b\x59\xf1\x11\xf1\x92\x3f\x82\xa4\xab\x1c\x5e\xd5\xd8\x07\xaa\x98\x12\x83\x5b\x01\x24\x31\x85\xbe\x55\x0c\x7d\xc3\x72\xbe\x5d\x74\x80\xde\xb1\xfe\x9b\xdc\x06\xa7\xc1\x9b\xf1\x74\xe4\x9b\x69\xc1\xef\xbe\x47\x86\x0f\xc1\x9d\xc6\x24\x0c\xa1\xcc\x2d\xe9\x2c\x6f\x4a\x74\x84\xaa\x5c\xb0\xa9\xdc\x76\xf9\x88\xda\x98\x3e\x51\x52\xa8\x31\xc6\x6d\xb0\x03\x27\xc8\xbf\x59\x7f\xc7\xc6\xe0\x0b\xf3\xd5\xa7\x91\x47\x06\xca\x63\x51\x14\x29\x29\x67\x27\xb7\x0a\x85\x2e\x1b\x21\x38\x4d\x2c\x6d\xfc\x53\x38\x0d\x13\x65\x0a\x73\x54\x76\x6a\x0a\xbb\x81\xc2\xc9\x2e\x92\x72\x2c\x85\xa2\xbf\xe8\xa1\xa8\x1a\x66\x4b\xc2\x4b\x8b\x70\xc7\x6c\x51\xa3\xd1\x92\xe8\x19\xd6\x99\x06\x24\xf4\x0e\x35\x85\x10\x6a\xa0\x70\x19\xa4\xc1\x16\x1e\x37\x6c\x08\x27\x48\x77\x4c\x34\xb0\xbc\xb5\x39\x1c\x0c\xb3\x4e\xd8\xaa\x4a\x5b\x9c\xca\x4f\x68\x2e\x6f\xf3\x74\x8f\x82\xee\x78\xa5\x63\x6f\x84\xc8\x78\x14\x8c\xc7\x02\x08\x90\xbe\xff\xfa\xa4\x50\x6c\xeb\xbe\xf9\xa3\xf7\xc6\x71\x78\xf2" as *const _ as u64
}

pub(crate) fn block(p: u64, h0: u64, w: u64) {
    let k = constants();
    let mut i = 0u64;
    while i < 16 {
        save(w + i * 8, u32be(p + i * 4));
        i = i + 1;
    }
    while i < 64 {
        let q = w + i * 8;
        let x = at(q - 120);
        let y = at(q - 16);
        let s0 = rot(x, 7) ^ rot(x, 18) ^ (x >> 3);
        let s1 = rot(y, 17) ^ rot(y, 19) ^ (y >> 10);
        save(q, (at(q - 128) + s0 + at(q - 56) + s1) & MASK);
        i = i + 1;
    }
    let mut a = at(h0);
    let mut bb = at(h0 + 8);
    let mut c = at(h0 + 16);
    let mut d = at(h0 + 24);
    let mut e = at(h0 + 32);
    let mut f = at(h0 + 40);
    let mut g = at(h0 + 48);
    let mut h = at(h0 + 56);
    i = 0;
    while i < 64 {
        let t1 = h
            + (rot(e, 6) ^ rot(e, 11) ^ rot(e, 25))
            + (g ^ (e & (f ^ g)))
            + u32be(k + i * 4)
            + at(w + i * 8);
        let t2 = (rot(a, 2) ^ rot(a, 13) ^ rot(a, 22)) + ((a & bb) ^ (a & c) ^ (bb & c));
        h = g;
        g = f;
        f = e;
        e = (d + t1) & MASK;
        d = c;
        c = bb;
        bb = a;
        a = (t1 + t2) & MASK;
        i = i + 1;
    }
    save(h0, (at(h0) + a) & MASK);
    save(h0 + 8, (at(h0 + 8) + bb) & MASK);
    save(h0 + 16, (at(h0 + 16) + c) & MASK);
    save(h0 + 24, (at(h0 + 24) + d) & MASK);
    save(h0 + 32, (at(h0 + 32) + e) & MASK);
    save(h0 + 40, (at(h0 + 40) + f) & MASK);
    save(h0 + 48, (at(h0 + 48) + g) & MASK);
    save(h0 + 56, (at(h0 + 56) + h) & MASK);
}
pub(crate) fn initialize(state: u64) {
    save(state, 0x6a09e667);
    save(state + 8, 0xbb67ae85);
    save(state + 16, 0x3c6ef372);
    save(state + 24, 0xa54ff53a);
    save(state + 32, 0x510e527f);
    save(state + 40, 0x9b05688c);
    save(state + 48, 0x1f83d9ab);
    save(state + 56, 0x5be0cd19);
}

pub(super) fn digest_at(prefix: u64, p: u64, n: u64, out: u64, state: u64) {
    let schedule = state + 64;
    let tail = schedule + 512;
    initialize(state);
    if prefix != 0 {
        block(prefix, state, schedule);
    }
    let mut i = 0u64;
    while i + 64 <= n {
        block(p + i, state, schedule);
        i = i + 64;
    }
    clear(tail, 128);
    copy(tail, p + i, n - i);
    set(tail + n - i, 128);
    let extra = if n - i >= 56 { 64u64 } else { 0 };
    put32(
        tail + 60 + extra,
        (n + if prefix != 0 { 64 } else { 0 }) * 8,
    );
    block(tail, state, schedule);
    if extra > 0 {
        block(tail + 64, state, schedule);
    }
    i = 0;
    while i < 8 {
        put32(out + 4 * i, at(state + i * 8));
        i = i + 1;
    }
}
fn digest(prefix: u64, p: u64, n: u64, out: u64) {
    digest_at(prefix, p, n, out, H)
}
pub(super) fn sha(p: u64, n: u64, out: u64) {
    digest(0, p, n, out);
}
pub(super) fn mac(key: u64, p: u64, n: u64, out: u64) {
    mac_at(key, p, n, out, H, PAD);
}
// The authenticator can run while a TLS connection is suspended.
// Its caller supplies independent scratch for the hash and both pads.
pub(crate) fn mac_at(key: u64, p: u64, n: u64, out: u64, state: u64, pad: u64) {
    let mut i = 0u64;
    while i < 64 {
        let c = if i < 32 { b(key + i) } else { 0u64 };
        set(pad + i, c ^ 0x36);
        set(pad + 64 + i, c ^ 0x5c);
        i = i + 1;
    }
    digest_at(pad, p, n, pad + 128, state);
    digest_at(pad + 64, pad + 128, 32, out, state);
}
pub(super) fn expand(key: u64, label: u64, context: u64, len: u64, out: u64) {
    put16(INFO, len);
    copy(INFO + 3, b"tls13 " as *const _ as u64, 6);
    let mut i = 0u64;
    while i < 32 && b(label + i) != 0 {
        set(INFO + 9 + i, b(label + i));
        i = i + 1;
    }
    set(INFO + 2, i + 6);
    let size = if context == 0 { 0u64 } else { 32 };
    set(INFO + 9 + i, size);
    copy(INFO + 10 + i, context, size);
    set(INFO + 10 + i + size, 1);
    mac(key, INFO, 11 + i + size, INFO + 96);
    copy(out, INFO + 96, len);
}
