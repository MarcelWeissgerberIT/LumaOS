//! RFC 8017 signature verification for RSA-2048, RSA-3072 and RSA-4096,
//! exponent 65537. Only public information enters these operations.
use super::*;

pub(super) fn supported(n: u64) -> bool {
    n == 256 || n == 384 || n == 512
}

// Public signature verification only, RFC 8017. up to 128 words of 32 bits.
const R: u64 = WORK + 0x4000;
const N: u64 = R + 1024;
const SIG: u64 = N + 1024;
const ACC: u64 = SIG + 1024;
const EM: u64 = ACC + 1024;
const BUFF: u64 = EM + 512;
fn ge(x: u64, size: u64) -> bool {
    let mut i = size >> 2;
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
fn add(x: u64, y: u64, size: u64) {
    let mut carry = 0u64;
    let mut i = 0u64;
    while i < size * 2 {
        let v = at(x + i) + at(y + i) + carry;
        save(x + i, v & MASK);
        carry = v >> 32;
        i = i + 8;
    }
    if carry != 0 || ge(x, size) {
        let mut borrow = 0u64;
        i = 0;
        while i < size * 2 {
            let v = at(x + i) - at(N + i) - borrow;
            save(x + i, v & MASK);
            borrow = v >> 63;
            i = i + 8;
        }
    }
}
fn product(rhs: u64, size: u64) -> bool {
    clear(ACC, size * 2);
    let mut i = size * 8;
    while i != 0 {
        // Long 4096-bit signatures can span multiple desktop frames in TCG.
        if i & 511 == 0 && crate::browser::cooperate() {
            return false;
        }
        i = i - 1;
        add(ACC, ACC, size);
        if (at(rhs + 8 * (i >> 5)) >> (i & 31)) & 1 != 0 {
            add(ACC, R, size);
        }
    }
    copy(R, ACC, size * 2);
    true
}

fn recover(modulus: u64, size: u64, sig: u64) -> bool {
    if modulus == 0 || !supported(size) {
        return false;
    }
    let mut i = 0u64;
    while i < size >> 2 {
        save(N + 8 * i, u32be(modulus + size - 4 - i * 4));
        save(SIG + 8 * i, u32be(sig + size - 4 - i * 4));
        i = i + 1;
    }
    if ge(SIG, size) {
        return false;
    }
    copy(R, SIG, size * 2);
    i = 0;
    while i < 16 {
        if !product(R, size) {
            return false;
        }
        i = i + 1;
    }
    if !product(SIG, size) {
        return false;
    }
    i = 0;
    while i < size >> 2 {
        put32(EM + size - 4 - i * 4, at(R + i * 8));
        i = i + 1;
    }
    true
}

// EMSA-PKCS1-v1_5. Enforce the full DigestInfo DER, including NULL
// parameters, exact padding length and absence of trailing data.
pub(super) fn issuer(modulus: u64, size: u64, sig: u64, src: u64, n: u64, digest_len: u64) -> bool {
    let prefix = match digest_len {
        32 => {
            b"\x30\x31\x30\x0d\x06\x09\x60\x86\x48\x01\x65\x03\x04\x02\x01\x05\x00\x04\x20"
                as *const _ as u64
        }
        48 => {
            b"\x30\x41\x30\x0d\x06\x09\x60\x86\x48\x01\x65\x03\x04\x02\x02\x05\x00\x04\x30"
                as *const _ as u64
        }
        64 => {
            b"\x30\x51\x30\x0d\x06\x09\x60\x86\x48\x01\x65\x03\x04\x02\x03\x05\x00\x04\x40"
                as *const _ as u64
        }
        _ => return false,
    };
    if !recover(modulus, size, sig) || u16be(EM) != 1 {
        return false;
    }
    let end = size - 19 - digest_len;
    let mut i = 2u64;
    while i < end - 1 {
        if b(EM + i) != 255 {
            return false;
        }
        i = i + 1;
    }
    if b(EM + end - 1) != 0 || !eq(EM + end, prefix, 19) {
        return false;
    }
    if digest_len == 32 {
        sha(src, n, BUFF);
    } else {
        wide::digest(src, n, BUFF, digest_len);
    }
    eq(EM + end + 19, BUFF, digest_len)
}

// TLS 1.3 CertificateVerify selects rsa_pss_rsae_sha256.
pub(super) fn handshake(modulus: u64, size: u64, sig: u64, transcript: u64) -> bool {
    if !recover(modulus, size, sig) {
        return false;
    }
    let masked = size - 33;
    if b(EM + size - 1) != 188 || b(EM) & 128 != 0 {
        return false;
    }
    // EMSA-PSS, SHA-256, MGF1-SHA256 and a 32-byte salt.
    copy(BUFF, EM + masked, 32);
    let mut i = 0u64;
    while i < masked {
        put32(BUFF + 32, i >> 5);
        sha(BUFF, 36, BUFF + 64);
        let mut j = 0u64;
        while j < 32 && i < masked {
            set(EM + i, b(EM + i) ^ b(BUFF + 64 + j));
            i = i + 1;
            j = j + 1;
        }
    }
    set(EM, b(EM) & 127);
    i = 0;
    while i < masked - 33 {
        if b(EM + i) != 0 {
            return false;
        }
        i = i + 1;
    }
    if b(EM + masked - 33) != 1 {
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
    copy(BUFF + 40, EM + masked - 32, 32);
    sha(BUFF, 72, BUFF + 96);
    eq(BUFF + 96, EM + masked, 32)
}
