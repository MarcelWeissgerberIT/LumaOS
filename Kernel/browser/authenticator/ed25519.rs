//! RFC 8032 §5.1.5–6, signing only. The group operations and scalar
//! schedule follow update/ed25519.rs, with the TLS field implementation
//! and dedicated EL1 pages in place of arrays. All loops on secret data
//! use fixed bounds. Only the standard Edwards base point is multiplied.
//! This experimental software authenticator has no independent audit.
use super::field::{mul, sum};
use super::{at, b, clear, copy, save, set, wide, WORK};

// Bytes 0x800..0x1000 for the signing transcript and scalars. Each
// caller owns the scratch exclusively and wipes all pages on return.
const EXPANDED: u64 = WORK + 0x800;
const INPUT: u64 = WORK + 0x840;
const HASH: u64 = WORK + 0x900;
const NONCE: u64 = WORK + 0x940;
const CHALLENGE: u64 = WORK + 0x960;
const DIFF: u64 = WORK + 0x980;
const SUM: u64 = WORK + 0x9a0;
const ONE: u64 = WORK + 0x9c0;

// Add two reduced scalars modulo the subgroup order. rhs_mask selects
// either rhs or zero without a lookup or branch on the multiplier.
fn scalar_add(dst: u64, lhs: u64, rhs: u64, rhs_mask: u64) {
    let order = b"\xed\xd3\xf5\x5c\x1a\x63\x12\x58\xd6\x9c\xf7\xa2\xde\xf9\xde\x14\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x10" as *const _ as u64;
    let mut carry = 0u64;
    let mut borrow = 0u64;
    let mut i = 0u64;
    while i < 32 {
        let s = b(lhs + i) + (b(rhs + i) & rhs_mask) + carry;
        carry = s >> 8;
        let d = 256 + (s & 255) - b(order + i) - borrow;
        borrow = (d >> 8) ^ 1;
        set(SUM + i, s);
        set(DIFF + i, d);
        i = i + 1;
    }
    let mask = 0u64 - borrow;
    i = 0;
    while i < 32 {
        let d = at(DIFF + i);
        save(dst + i, d ^ (mask & (d ^ at(SUM + i))));
        i = i + 8;
    }
}
fn bit(p: u64, i: u64) -> u64 {
    (b(p + (i >> 3)) >> (i & 7)) & 1
}
fn times(out: u64, factor: u64, p: u64, mut bits: u64) {
    clear(out, 32);
    while bits > 0 {
        bits = bits - 1;
        scalar_add(out, out, out, 255);
        scalar_add(out, out, factor, 0u64 - bit(p, bits));
    }
}

// 17 little-endian 15-bit limbs stored in 64-bit words. Extended
// coordinates X, Y, Z, T. The fixed point scratch ends before 0x2000.
const L: u64 = 144;
const POINT: u64 = WORK + 0x1000;
const BASE: u64 = POINT + 4 * L;
const OTHER: u64 = BASE + 4 * L;
const D2: u64 = OTHER + 4 * L;
const A: u64 = D2 + L;
const B: u64 = A + L;
const C: u64 = B + L;
const D: u64 = C + L;
const E: u64 = D + L;
const F: u64 = E + L;
const G: u64 = F + L;
const H: u64 = G + L;
fn load_constant(out: u64, p: u64) {
    let mut i = 0u64;
    while i < 17 {
        let pos = 15 * i;
        let q = p + (pos >> 3);
        let mut x = b(q) | (b(q + 1) << 8);
        if q + 2 < p + 32 {
            x = x | (b(q + 2) << 16);
        }
        save(out + 8 * i, (x >> (pos & 7)) & 32767);
        i = i + 1;
    }
}
fn initialize() {
    clear(POINT, 12 * L);
    save(POINT + L, 1);
    save(POINT + 2 * L, 1);
    load_constant(BASE, b"\x1a\xd5\x25\x8f\x60\x2d\x56\xc9\xb2\xa7\x25\x95\x60\xc7\x2c\x69\x5c\xdc\xd6\xfd\x31\xe2\xa4\xc0\xfe\x53\x6e\xcd\xd3\x36\x69\x21" as *const _ as u64);
    load_constant(BASE + L, b"\x58\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66\x66" as *const _ as u64);
    save(BASE + 2 * L, 1);
    mul(BASE + 3 * L, BASE, BASE + L);
    load_constant(D2, b"\xa3\x78\x59\x13\xca\x4d\xeb\x75\xab\xd8\x41\x41\x4d\x0a\x70\x00\x98\xe8\x79\x77\x79\x40\xc7\x8c\x73\xfe\x6f\x2b\xee\x6c\x03\x52" as *const _ as u64);
    sum(D2, D2, D2, false);
}

// The complete addition formula also handles doubling. All input
// coordinates are consumed before writing the first output coordinate.
fn add(out: u64, p: u64, q: u64) {
    sum(A, p + L, p, true);
    sum(E, q + L, q, true);
    mul(A, A, E);
    sum(B, p + L, p, false);
    sum(E, q + L, q, false);
    mul(B, B, E);
    mul(C, p + 3 * L, q + 3 * L);
    mul(C, C, D2);
    mul(D, p + 2 * L, q + 2 * L);
    sum(D, D, D, false);
    sum(E, B, A, true);
    sum(F, D, C, true);
    sum(G, D, C, false);
    sum(H, B, A, false);
    mul(out, E, F);
    mul(out + L, G, H);
    mul(out + 2 * L, F, G);
    mul(out + 3 * L, E, H);
}
fn encode(out: u64) {
    // Normalize via Z^(p-2), as in the RFC 7748 field implementation.
    clear(A, L);
    save(A, 1);
    let mut i = 255u64;
    while i > 0 {
        i = i - 1;
        mul(A, A, A);
        if i != 2 && i != 4 {
            mul(A, A, POINT + 2 * L);
        }
    }
    mul(B, A, POINT);
    mul(C, A, POINT + L);
    let mut acc = 0u64;
    let mut bits = 0u64;
    let mut n = 0u64;
    while i < 17 {
        acc = acc | (at(C + 8 * i) << bits);
        bits = bits + 15;
        while bits >= 8 {
            set(out + n, acc);
            acc = acc >> 8;
            bits = bits - 8;
            n = n + 1;
        }
        i = i + 1;
    }
    set(out + 31, acc | ((at(B) & 1) << 7));
}
fn scale(out: u64, p: u64) {
    initialize();
    let mut i = 256u64;
    while i > 0 {
        i = i - 1;
        add(POINT, POINT, POINT);
        add(OTHER, POINT, BASE);
        let mask = 0u64 - bit(p, i);
        let mut j = 0u64;
        while j < 4 * L {
            let v = at(POINT + j);
            save(POINT + j, v ^ (mask & (v ^ at(OTHER + j))));
            j = j + 8;
        }
    }
    encode(out);
}
pub(super) fn public_key(seed: u64, public: u64) {
    wide::digest(seed, 32, EXPANDED, 64);
    set(EXPANDED, b(EXPANDED) & 248);
    set(EXPANDED + 31, (b(EXPANDED + 31) & 63) | 64);
    scale(public, EXPANDED);
}

// INPUT holds at most 64 + 69 bytes. A WebAuthn assertion always signs
// the 37-byte authenticator data followed by SHA-256(clientDataJSON).
pub(super) fn sign(seed: u64, public: u64, message: u64, n: u64, out: u64) {
    public_key(seed, public);
    clear(ONE, 32);
    save(ONE, 1);
    copy(INPUT, EXPANDED + 32, 32);
    copy(INPUT + 32, message, n);
    wide::digest(INPUT, 32 + n, HASH, 64);
    times(NONCE, ONE, HASH, 512);
    scale(out, NONCE);
    copy(INPUT, out, 32);
    copy(INPUT + 32, public, 32);
    copy(INPUT + 64, message, n);
    wide::digest(INPUT, 64 + n, HASH, 64);
    times(CHALLENGE, ONE, HASH, 512);
    times(out + 32, CHALLENGE, EXPANDED, 256);
    scalar_add(out + 32, out + 32, NONCE, 255);
}
