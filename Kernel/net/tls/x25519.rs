//! Standard X25519 from RFC 7748 for ephemeral TLS key exchange.
//! 17 limbs of 15 bits with fixed loop bounds. No general BigInt API.
use super::*;
const BASE_F: u64 = WORK + 0x2000;
const S: u64 = 144;
const TMP: u64 = BASE_F + 19 * S;
const M: u64 = 32767;

fn reduce(x: u64, out: u64) {
    let mut round = 0u64;
    while round < 4 {
        let mut carry = 0u64;
        let mut i = 0u64;
        while i < 17 {
            let t = at(x + 8 * i) + carry;
            save(x + 8 * i, t & M);
            carry = t >> 15;
            i = i + 1;
        }
        save(x, at(x) + 19 * carry);
        round = round + 1;
    }
    let mut carry = 19u64;
    let mut i = 0u64;
    while i < 17 {
        carry = (at(x + i * 8) + carry) >> 15;
        i = i + 1;
    }
    carry = carry * 19;
    i = 0;
    while i < 17 {
        let v = at(x + i * 8) + carry;
        save(out + i * 8, v & M);
        carry = v >> 15;
        i = i + 1;
    }
}
pub(super) fn mul(out: u64, a: u64, c: u64) {
    let mut i = 0u64;
    while i < 17 {
        let mut s = 0u64;
        let mut j = 0u64;
        while j <= i {
            s = s + at(a + 8 * j) * at(c + 8 * (i - j));
            j = j + 1;
        }
        while j < 17 {
            s = s + 19 * at(a + 8 * j) * at(c + 8 * (17 + i - j));
            j = j + 1;
        }
        save(TMP + i * 8, s);
        i = i + 1;
    }
    reduce(TMP, out);
}
pub(super) fn sum(out: u64, a: u64, c: u64, subtract: bool) {
    let mut i = 0u64;
    while i < 17 {
        let v = at(c + 8 * i);
        let t = if subtract {
            2 * (if i == 0 { M - 18 } else { M }) - v
        } else {
            v
        };
        save(TMP + 8 * i, at(a + 8 * i) + t);
        i = i + 1;
    }
    reduce(TMP, out);
}
fn swap(x: u64, y: u64, bit: u64) {
    let mask = 0u64 - bit;
    let mut i = 0u64;
    while i < 17 {
        let u = at(x + i * 8);
        let v = at(y + i * 8);
        let d = mask & (u ^ v);
        save(x + i * 8, u ^ d);
        save(y + i * 8, v ^ d);
        i = i + 1;
    }
}
pub(super) fn compute(key: u64, point: u64, out: u64) -> bool {
    clear(BASE_F, 20 * S);
    let x = BASE_F;
    let a = x + S;
    let aa = a + S;
    let bb = aa + S;
    let d = bb + S;
    let e = d + S;
    let x2 = e + S;
    let z2 = x2 + S;
    let x3 = z2 + S;
    let z3 = x3 + S;
    let da = z3 + S;
    let cb = da + S;
    let t = cb + S;
    let factor = t + S;
    save(factor, 121665 & M);
    save(factor + 8, 121665 >> 15);
    let mut i = 0u64;
    while i < 17 {
        let pos = 15 * i;
        let p = point + (pos >> 3);
        let mut v = b(p) | (b(p + 1) << 8);
        if p + 2 < point + 32 {
            v = v | (b(p + 2) << 16);
        }
        save(x + 8 * i, (v >> (pos & 7)) & M);
        i = i + 1;
    }
    reduce(x, x);
    save(x2, 1);
    copy(x3, x, S);
    save(z3, 1);
    let mut toggle = 0u64;
    i = 255;
    while i > 0 {
        i = i - 1;
        let bit = if i == 254 {
            1u64
        } else if i < 3 {
            0
        } else {
            (b(key + (i >> 3)) >> (i & 7)) & 1
        };
        swap(x2, x3, toggle ^ bit);
        swap(z2, z3, toggle ^ bit);
        toggle = bit;
        sum(a, x2, z2, false);
        mul(aa, a, a);
        sum(t, x2, z2, true);
        mul(bb, t, t);
        sum(e, aa, bb, true);
        sum(d, x3, z3, true);
        mul(da, d, a);
        sum(d, x3, z3, false);
        mul(cb, d, t);
        sum(a, da, cb, false);
        mul(x3, a, a);
        sum(a, da, cb, true);
        mul(a, a, a);
        mul(z3, x, a);
        mul(x2, aa, bb);
        mul(a, factor, e);
        sum(a, aa, a, false);
        mul(z2, e, a);
    }
    swap(x2, x3, toggle);
    swap(z2, z3, toggle);
    clear(a, S);
    save(a, 1);
    i = 255;
    while i > 0 {
        i = i - 1;
        mul(a, a, a);
        if i != 2 && i != 4 {
            mul(a, a, z2);
        }
    }
    mul(t, x2, a);
    let mut acc = 0u64;
    let mut bits = 0u64;
    let mut n = 0u64;
    let mut nz = 0u64;
    i = 0;
    while i < 17 {
        let v = at(t + 8 * i);
        nz = nz | v;
        acc = acc | (v << bits);
        bits = bits + 15;
        while bits >= 8 {
            set(out + n, acc);
            n = n + 1;
            acc = acc >> 8;
            bits = bits - 8;
        }
        i = i + 1;
    }
    set(out + 31, acc);
    clear(BASE_F, 20 * S);
    nz != 0
}
