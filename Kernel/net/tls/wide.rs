//! SHA-384 and SHA-512 for the bounded RSA certificate signature profile.
//! RFC 6234, sections 5.2 and 6.4. The round constants are the same
//! as update/sha512.rs. The bare-metal build has no array indexing.
use super::*;
const H: u64 = WORK + 0x3000;
const W: u64 = H + 64;
const TAIL: u64 = W + 640;

fn constant(i: u64) -> u64 {
    match i {
        0 => 0x428a2f98d728ae22,
        1 => 0x7137449123ef65cd,
        2 => 0xb5c0fbcfec4d3b2f,
        3 => 0xe9b5dba58189dbbc,
        4 => 0x3956c25bf348b538,
        5 => 0x59f111f1b605d019,
        6 => 0x923f82a4af194f9b,
        7 => 0xab1c5ed5da6d8118,
        8 => 0xd807aa98a3030242,
        9 => 0x12835b0145706fbe,
        10 => 0x243185be4ee4b28c,
        11 => 0x550c7dc3d5ffb4e2,
        12 => 0x72be5d74f27b896f,
        13 => 0x80deb1fe3b1696b1,
        14 => 0x9bdc06a725c71235,
        15 => 0xc19bf174cf692694,
        16 => 0xe49b69c19ef14ad2,
        17 => 0xefbe4786384f25e3,
        18 => 0x0fc19dc68b8cd5b5,
        19 => 0x240ca1cc77ac9c65,
        20 => 0x2de92c6f592b0275,
        21 => 0x4a7484aa6ea6e483,
        22 => 0x5cb0a9dcbd41fbd4,
        23 => 0x76f988da831153b5,
        24 => 0x983e5152ee66dfab,
        25 => 0xa831c66d2db43210,
        26 => 0xb00327c898fb213f,
        27 => 0xbf597fc7beef0ee4,
        28 => 0xc6e00bf33da88fc2,
        29 => 0xd5a79147930aa725,
        30 => 0x06ca6351e003826f,
        31 => 0x142929670a0e6e70,
        32 => 0x27b70a8546d22ffc,
        33 => 0x2e1b21385c26c926,
        34 => 0x4d2c6dfc5ac42aed,
        35 => 0x53380d139d95b3df,
        36 => 0x650a73548baf63de,
        37 => 0x766a0abb3c77b2a8,
        38 => 0x81c2c92e47edaee6,
        39 => 0x92722c851482353b,
        40 => 0xa2bfe8a14cf10364,
        41 => 0xa81a664bbc423001,
        42 => 0xc24b8b70d0f89791,
        43 => 0xc76c51a30654be30,
        44 => 0xd192e819d6ef5218,
        45 => 0xd69906245565a910,
        46 => 0xf40e35855771202a,
        47 => 0x106aa07032bbd1b8,
        48 => 0x19a4c116b8d2d0c8,
        49 => 0x1e376c085141ab53,
        50 => 0x2748774cdf8eeb99,
        51 => 0x34b0bcb5e19b48a8,
        52 => 0x391c0cb3c5c95a63,
        53 => 0x4ed8aa4ae3418acb,
        54 => 0x5b9cca4f7763e373,
        55 => 0x682e6ff3d6b2b8a3,
        56 => 0x748f82ee5defb2fc,
        57 => 0x78a5636f43172f60,
        58 => 0x84c87814a1f0ab72,
        59 => 0x8cc702081a6439ec,
        60 => 0x90befffa23631e28,
        61 => 0xa4506cebde82bde9,
        62 => 0xbef9a3f7b2c67915,
        63 => 0xc67178f2e372532b,
        64 => 0xca273eceea26619c,
        65 => 0xd186b8c721c0c207,
        66 => 0xeada7dd6cde0eb1e,
        67 => 0xf57d4f7fee6ed178,
        68 => 0x06f067aa72176fba,
        69 => 0x0a637dc5a2c898a6,
        70 => 0x113f9804bef90dae,
        71 => 0x1b710b35131c471b,
        72 => 0x28db77f523047d84,
        73 => 0x32caab7b40c72493,
        74 => 0x3c9ebe0a15c9bebc,
        75 => 0x431d67c49c100d4c,
        76 => 0x4cc5d4becb3e42b6,
        77 => 0x597f299cfc657e2a,
        78 => 0x5fcb6fab3ad6faec,
        79 => 0x6c44198c4a475817,
        _ => 0,
    }
}
fn rot(v: u64, n: u64) -> u64 {
    (v >> n) | (v << (64 - n))
}
fn block(p: u64) {
    let mut i = 0u64;
    while i < 16 {
        save(W + 8 * i, (u32be(p + i * 8) << 32) | u32be(p + i * 8 + 4));
        i = i + 1;
    }
    while i < 80 {
        let q = W + i * 8;
        let x = at(q - 120);
        let y = at(q - 16);
        let s0 = rot(x, 1) ^ rot(x, 8) ^ (x >> 7);
        let s1 = rot(y, 19) ^ rot(y, 61) ^ (y >> 6);
        save(q, at(q - 128) + s0 + at(q - 56) + s1);
        i = i + 1;
    }
    let mut a = at(H);
    let mut bb = at(H + 8);
    let mut c = at(H + 16);
    let mut d = at(H + 24);
    let mut e = at(H + 32);
    let mut f = at(H + 40);
    let mut g = at(H + 48);
    let mut h = at(H + 56);
    i = 0;
    while i < 80 {
        let t1 = h
            + (rot(e, 14) ^ rot(e, 18) ^ rot(e, 41))
            + (g ^ (e & (f ^ g)))
            + constant(i)
            + at(W + 8 * i);
        let t2 = (rot(a, 28) ^ rot(a, 34) ^ rot(a, 39)) + ((a & bb) ^ (a & c) ^ (bb & c));
        h = g;
        g = f;
        f = e;
        e = d + t1;
        d = c;
        c = bb;
        bb = a;
        a = t1 + t2;
        i = i + 1;
    }
    save(H, at(H) + a);
    save(H + 8, at(H + 8) + bb);
    save(H + 16, at(H + 16) + c);
    save(H + 24, at(H + 24) + d);
    save(H + 32, at(H + 32) + e);
    save(H + 40, at(H + 40) + f);
    save(H + 48, at(H + 48) + g);
    save(H + 56, at(H + 56) + h);
}
pub(super) fn digest(p: u64, n: u64, out: u64, size: u64) {
    if size == 48 {
        save(H, 0xcbbb9d5dc1059ed8);
        save(H + 8, 0x629a292a367cd507);
        save(H + 16, 0x9159015a3070dd17);
        save(H + 24, 0x152fecd8f70e5939);
        save(H + 32, 0x67332667ffc00b31);
        save(H + 40, 0x8eb44a8768581511);
        save(H + 48, 0xdb0c2e0d64f98fa7);
        save(H + 56, 0x47b5481dbefa4fa4);
    } else {
        save(H, 0x6a09e667f3bcc908);
        save(H + 8, 0xbb67ae8584caa73b);
        save(H + 16, 0x3c6ef372fe94f82b);
        save(H + 24, 0xa54ff53a5f1d36f1);
        save(H + 32, 0x510e527fade682d1);
        save(H + 40, 0x9b05688c2b3e6c1f);
        save(H + 48, 0x1f83d9abfb41bd6b);
        save(H + 56, 0x5be0cd19137e2179);
    }
    let mut i = 0u64;
    while i + 128 <= n {
        block(p + i);
        i = i + 128;
    }
    clear(TAIL, 256);
    copy(TAIL, p + i, n - i);
    set(TAIL + n - i, 128);
    let extra = if n - i >= 112 { 128u64 } else { 0 };
    put32(TAIL + 124 + extra, n * 8);
    block(TAIL);
    if extra > 0 {
        block(TAIL + 128);
    }
    i = 0;
    while i < size {
        put32(out + i, at(H + i) >> 32);
        put32(out + i + 4, at(H + i));
        i = i + 8;
    }
}

// Known-answer checks for the two issuer digest lengths, FIPS 180-4.
pub(super) fn self_test() -> bool {
    let src = b"abc" as *const _ as u64;
    let out = WORK + 0x3600;
    digest(src, 3, out, 48);
    if !eq(out,b"\xcb\x00\x75\x3f\x45\xa3\x5e\x8b\xb5\xa0\x3d\x69\x9a\xc6\x50\x07\x27\x2c\x32\xab\x0e\xde\xd1\x63\x1a\x8b\x60\x5a\x43\xff\x5b\xed\x80\x86\x07\x2b\xa1\xe7\xcc\x23\x58\xba\xec\xa1\x34\xc8\x25\xa7" as *const _ as u64,48) {return false;}
    digest(src, 3, out, 64);
    if !eq(out,b"\xdd\xaf\x35\xa1\x93\x61\x7a\xba\xcc\x41\x73\x49\xae\x20\x41\x31\x12\xe6\xfa\x4e\x89\xa9\x7e\xa2\x0a\x9e\xee\xe6\x4b\x55\xd3\x9a\x21\x92\x99\x2a\x27\x4f\xc1\xa8\x36\xba\x3c\x23\xa3\xfe\xeb\xbd\x45\x4d\x44\x23\x64\x3c\xe8\x0e\x2a\x9a\xc9\x4f\xa5\x4c\xa4\x9f" as *const _ as u64,64) {return false;}
    true
}
