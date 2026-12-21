//! XChaCha20-Poly1305 for LumaFS volumes. All addresses point to
//! validated EL1 RAM held exclusively by the caller.
//! A key is 32 bytes, a nonce 24 bytes and a tag 16 bytes.
//! Each encryption with a given key requires a unique nonce.
//! https://www.rfc-editor.org/rfc/rfc8439.html#section-2.8
//! https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-xchacha-03#section-2
use crate::memory::{byte, put, read, write};

#[lang = "bitxor"]
pub trait BitXor<Rhs = Self> {
    type Output;
    fn bitxor(self, rhs: Rhs) -> Self::Output;
}
impl BitXor for u64 {
    type Output = u64;
    fn bitxor(self, rhs: u64) -> u64 {
        self ^ rhs
    }
}
impl BitXor for u32 {
    type Output = u32;
    fn bitxor(self, rhs: u32) -> u32 {
        self ^ rhs
    }
}
impl crate::lang::Add for u32 {
    type Output = u32;
    fn add(self, rhs: u32) -> u32 {
        self + rhs
    }
}
impl crate::lang::Shl<u64> for u32 {
    type Output = u32;
    fn shl(self, rhs: u64) -> u32 {
        self << rhs
    }
}
impl crate::lang::Shr<u64> for u32 {
    type Output = u32;
    fn shr(self, rhs: u64) -> u32 {
        self >> rhs
    }
}
impl crate::lang::BitOr for u32 {
    type Output = u32;
    fn bitor(self, rhs: u32) -> u32 {
        self | rhs
    }
}

const WORD: u64 = 0xffffffff;
const MASK: u64 = (1u64 << 26) - 1;
const S0: u32 = 0x61707865;
const S1: u32 = 0x3320646e;
const S2: u32 = 0x79622d32;
const S3: u32 = 0x6b206574;

#[inline(always)]
fn rotate(x: u32, n: u64) -> u32 {
    (x << n) | (x >> (32 - n))
}
#[inline(always)]
fn pair(a: u32, b: u32) -> u64 {
    a as u64 | ((b as u64) << 32)
}

macro_rules! qr {
    ($a:ident, $b:ident, $c:ident, $d:ident) => {{
        $a = $a + $b;
        $d = rotate($d ^ $a, 16);
        $c = $c + $d;
        $b = rotate($b ^ $c, 12);
        $a = $a + $b;
        $d = rotate($d ^ $a, 8);
        $c = $c + $d;
        $b = rotate($b ^ $c, 7);
    }};
}

// Little-endian AArch64. As elsewhere in the kernel, 32-bit additions
// in each round wrap with -C overflow-checks=off.
fn block(key: u64, lo: u64, hi: u64, out: u64, derive: bool) {
    unsafe {
        let k0 = read(key);
        let k1 = read(key + 8);
        let k2 = read(key + 16);
        let k3 = read(key + 24);
        let mut a = S0;
        let mut b = S1;
        let mut c = S2;
        let mut d = S3;
        let mut e = k0 as u32;
        let mut f = (k0 >> 32) as u32;
        let mut g = k1 as u32;
        let mut h = (k1 >> 32) as u32;
        let mut i = k2 as u32;
        let mut j = (k2 >> 32) as u32;
        let mut k = k3 as u32;
        let mut l = (k3 >> 32) as u32;
        let mut m = lo as u32;
        let mut n = (lo >> 32) as u32;
        let mut o = hi as u32;
        let mut p = (hi >> 32) as u32;
        let mut rounds = 10u64;
        while rounds > 0 {
            qr!(a, e, i, m);
            qr!(b, f, j, n);
            qr!(c, g, k, o);
            qr!(d, h, l, p);
            qr!(a, f, k, p);
            qr!(b, g, l, m);
            qr!(c, h, i, n);
            qr!(d, e, j, o);
            rounds = rounds - 1;
        }
        if derive {
            // HChaCha20 returns the first and last rows unchanged.
            write(out, pair(a, b));
            write(out + 8, pair(c, d));
            write(out + 16, pair(m, n));
            write(out + 24, pair(o, p));
        } else {
            write(out, pair(a + S0, b + S1));
            write(out + 8, pair(c + S2, d + S3));
            write(out + 16, pair(e + k0 as u32, f + (k0 >> 32) as u32));
            write(out + 24, pair(g + k1 as u32, h + (k1 >> 32) as u32));
            write(out + 32, pair(i + k2 as u32, j + (k2 >> 32) as u32));
            write(out + 40, pair(k + k3 as u32, l + (k3 >> 32) as u32));
            write(out + 48, pair(m + lo as u32, n + (lo >> 32) as u32));
            write(out + 56, pair(o + hi as u32, p + (hi >> 32) as u32));
        }
    }
}

fn wipe(addr: u64, bytes: u64) {
    let mut i = 0u64;
    while i < bytes {
        // Explicit memory access even if the value is never read again.
        unsafe {
            write(addr + i, 0);
        }
        i = i + 8;
    }
}

fn stream(key: u64, fixed: u64, hi: u64, data: u64, len: u64) {
    let mut bytes = [0u64; 8];
    let tmp = (&raw mut bytes) as u64;
    let mut counter = 1u64;
    let mut pos = 0u64;
    while pos < len {
        block(key, fixed | counter, hi, tmp, false);
        let remaining = len - pos;
        let size = if remaining > 64 { 64 } else { remaining };
        let mut i = 0u64;
        unsafe {
            while i + 8 <= size {
                write(data + pos + i, read(data + pos + i) ^ read(tmp + i));
                i = i + 8;
            }
            while i < size {
                put(data + pos + i, byte(data + pos + i) ^ byte(tmp + i));
                i = i + 1;
            }
        }
        pos = pos + size;
        counter = counter + 1;
    }
    wipe(tmp, 64);
}

// Poly1305 uses five 26-bit limbs. In AEAD format each block is
// 16 bytes long, including any final block padded with zeros.
#[repr(C)]
struct Mac {
    r0: u64,
    r1: u64,
    r2: u64,
    r3: u64,
    r4: u64,
    h0: u64,
    h1: u64,
    h2: u64,
    h3: u64,
    h4: u64,
}
impl Mac {
    fn new(secret: u64) -> Self {
        let a = unsafe { read(secret) } & 0x0ffffffc0fffffff;
        let b = unsafe { read(secret + 8) } & 0x0ffffffc0ffffffc;
        Self {
            r0: a & MASK,
            r1: (a >> 26) & MASK,
            r2: ((a >> 52) | (b << 12)) & MASK,
            r3: (b >> 14) & MASK,
            r4: b >> 40,
            h0: 0,
            h1: 0,
            h2: 0,
            h3: 0,
            h4: 0,
        }
    }

    #[inline(always)]
    fn absorb(&mut self, lo: u64, hi: u64) {
        let a = self.h0 + (lo & MASK);
        let b = self.h1 + ((lo >> 26) & MASK);
        let c = self.h2 + (((lo >> 52) | (hi << 12)) & MASK);
        let d = self.h3 + ((hi >> 14) & MASK);
        let e = self.h4 + (hi >> 40) + (1u64 << 24);
        let r = self.r0;
        let s = self.r1;
        let t = self.r2;
        let u = self.r3;
        let v = self.r4;
        // 2^130 is congruent to 5 modulo p. The five products for each
        // coefficient fit in a u64 including the carry.
        let w = a * r + 5 * (b * v + c * u + d * t + e * s);
        let x = a * s + b * r + 5 * (c * v + d * u + e * t) + (w >> 26);
        let y = a * t + b * s + c * r + 5 * (d * v + e * u) + (x >> 26);
        let z = a * u + b * t + c * s + d * r + 5 * e * v + (y >> 26);
        let top = a * v + b * u + c * t + d * s + e * r + (z >> 26);
        let low = (w & MASK) + 5 * (top >> 26);
        self.h0 = low & MASK;
        self.h1 = (x & MASK) + (low >> 26);
        self.h2 = y & MASK;
        self.h3 = z & MASK;
        self.h4 = top & MASK;
    }

    fn padded(&mut self, src: u64, len: u64) {
        let mut i = 0u64;
        while len - i >= 16 {
            unsafe {
                self.absorb(read(src + i), read(src + i + 8));
            }
            i = i + 16;
        }
        if i < len {
            let mut a = 0u64;
            let mut b = 0u64;
            let mut shift = 0u64;
            while i < len {
                let v = unsafe { byte(src + i) };
                if shift < 64 {
                    a = a | (v << shift);
                } else {
                    b = b | (v << (shift - 64));
                }
                shift = shift + 8;
                i = i + 1;
            }
            self.absorb(a, b);
        }
    }

    fn finish(&mut self, secret: u64, out: u64) {
        // Normalize the remaining carry and use a mask to select the
        // canonical representation. Avoid data-dependent loops.
        let c = self.h2 + (self.h1 >> 26);
        let d = self.h3 + (c >> 26);
        let e = self.h4 + (d >> 26);
        let a = self.h0 + 5 * (e >> 26);
        let b = (self.h1 & MASK) + (a >> 26);
        let mut h0 = a & MASK;
        let mut h1 = b;
        let mut h2 = c & MASK;
        let mut h3 = d & MASK;
        let mut h4 = e & MASK;
        let g0 = h0 + 5;
        let g1 = h1 + (g0 >> 26);
        let g2 = h2 + (g1 >> 26);
        let g3 = h3 + (g2 >> 26);
        let g4 = h4 + (g3 >> 26);
        let select = 0u64 - (g4 >> 26);
        h0 = h0 ^ ((h0 ^ (g0 & MASK)) & select);
        h1 = h1 ^ ((h1 ^ (g1 & MASK)) & select);
        h2 = h2 ^ ((h2 ^ (g2 & MASK)) & select);
        h3 = h3 ^ ((h3 ^ (g3 & MASK)) & select);
        h4 = h4 ^ ((h4 ^ (g4 & MASK)) & select);
        unsafe {
            let s = read(secret + 16);
            let t = read(secret + 24);
            let w = ((h0 | (h1 << 26)) & WORD) + (s & WORD);
            let x = (((h1 >> 6) | (h2 << 20)) & WORD) + (s >> 32) + (w >> 32);
            let y = (((h2 >> 12) | (h3 << 14)) & WORD) + (t & WORD) + (x >> 32);
            let z = (((h3 >> 18) | (h4 << 8)) & WORD) + (t >> 32) + (y >> 32);
            write(out, (w & WORD) | (x << 32));
            write(out + 8, (y & WORD) | (z << 32));
        }
        wipe(self as *mut Mac as u64, 80);
    }
}

fn aead(
    key: u64,
    fixed: u64,
    hi: u64,
    aad: u64,
    aad_len: u64,
    data: u64,
    len: u64,
    tag: u64,
    decrypt: bool,
) -> bool {
    let mut tmp = [0u64; 8];
    let secret = (&raw mut tmp) as u64;
    block(key, fixed, hi, secret, false);
    if !decrypt {
        stream(key, fixed, hi, data, len);
    }
    let mut mac = Mac::new(secret);
    mac.padded(aad, aad_len);
    mac.padded(data, len);
    mac.absorb(aad_len, len);
    mac.finish(secret, secret + 32);
    let valid;
    unsafe {
        let a = read(secret + 32);
        let b = read(secret + 40);
        if decrypt {
            // Always read both halves and compare the entire tag.
            valid = (a.bitxor(read(tag)) | b.bitxor(read(tag + 8))) == 0;
        } else {
            write(tag, a);
            write(tag + 8, b);
            valid = true;
        }
    }
    wipe(secret, 64);
    if decrypt && valid {
        stream(key, fixed, hi, data, len);
    }
    valid
}

fn valid(addr: u64, len: u64) -> bool {
    len == 0 || (addr != 0 && addr + len > addr)
}
fn overlap(a: u64, n: u64, b: u64, m: u64) -> bool {
    n != 0 && m != 0 && a < b + m && b < a + n
}

fn xchacha(
    key: u64,
    nonce: u64,
    aad: u64,
    aad_len: u64,
    data: u64,
    len: u64,
    tag: u64,
    decrypt: bool,
) -> bool {
    // The nonce can be part of the authenticated header. Write destinations
    // must be disjoint from all other ranges. Block 0 is reserved.
    if len > WORD * 64
        || !valid(key, 32)
        || !valid(nonce, 24)
        || !valid(tag, 16)
        || !valid(aad, aad_len)
        || !valid(data, len)
        || overlap(data, len, key, 32)
        || overlap(data, len, nonce, 24)
        || overlap(data, len, aad, aad_len)
        || overlap(tag, 16, key, 32)
        || overlap(tag, 16, nonce, 24)
        || overlap(tag, 16, aad, aad_len)
        || overlap(tag, 16, data, len)
    {
        return false;
    }
    let mut tmp = [0u64; 4];
    let subkey = (&raw mut tmp) as u64;
    let hi;
    unsafe {
        block(key, read(nonce), read(nonce + 8), subkey, true);
        hi = read(nonce + 16);
    }
    let ok = aead(subkey, 0, hi, aad, aad_len, data, len, tag, decrypt);
    wipe(subkey, 32);
    ok
}

/// Encrypt in place and write a separate 16-byte tag.
pub fn seal(key: u64, nonce: u64, aad: u64, aad_len: u64, data: u64, len: u64, tag: u64) -> bool {
    xchacha(key, nonce, aad, aad_len, data, len, tag, false)
}

/// Decrypt in place. The buffer remains unchanged if verification fails.
pub fn open(key: u64, nonce: u64, aad: u64, aad_len: u64, data: u64, len: u64, tag: u64) -> bool {
    xchacha(key, nonce, aad, aad_len, data, len, tag, true)
}

mod tests;
pub use tests::test;

// RFC 8439 with a 96-bit IETF nonce. Only the TLS record layer calls this.
// Key, nonce, header, payload and tag occupy disjoint EL1 ranges.
pub(crate) fn tls_record(key: u64, nonce: u64, record: u64, n: u64, decrypt: bool) -> bool {
    if n > 16624 || !valid(record, n + 21) || !valid(key, 32) || !valid(nonce, 12) {
        return false;
    }
    let fixed = unsafe { read(nonce) } << 32;
    let hi = unsafe { read(nonce + 4) };
    aead(
        key,
        fixed,
        hi,
        record,
        5,
        record + 5,
        n,
        record + 5 + n,
        decrypt,
    )
}
