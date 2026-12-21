//! Pure Ed25519 for LumaOS update manifests (RFC 8032 §5.1).
//!
//! A release key and a signature R must both encode nonidentity points in
//! the prime-order subgroup. Verification uses the exact group equation.
//! Signing uses fixed iteration counts, complete addition and masked selects.
//! This is an experimental implementation without an independent audit.

#[path = "sha512.rs"]
mod hash;

use core::array::from_fn;
use core::hint::black_box;
use core::ops::{Add, Mul, Sub};

pub fn sha512(message: &[u8]) -> [u8; 64] {
    hash::digest(&[message])
}

// A field element is in [0, 2^255), with five 51-bit limbs, low limb first.
// Convert the 19 redundant representatives only when serializing.
const MASK: u64 = (1 << 51) - 1;
#[derive(Clone, Copy)]
struct Field([u64; 5]);

const ZERO: Field = Field([0; 5]);
const ONE: Field = Field([1, 0, 0, 0, 0]);
const D: Field = Field([
    929955233495203,
    466365720129213,
    1662059464998953,
    2033849074728123,
    1442794654840575,
]);
const SQRT_M1: Field = Field([
    1718705420411056,
    234908883556509,
    2233514472574048,
    2117202627021982,
    765476049583133,
]);

fn mask(bit: u64) -> u64 {
    black_box(0u64.wrapping_sub(bit))
}

impl Field {
    fn carry(mut limbs: [u128; 5]) -> Self {
        // 2^255 = 19 in this field. After the first pass only the low limb
        // can exceed 51 bits. The second pass can wrap at most one carry,
        // which the final pass absorbs. All multiplications fit in u128.
        for _ in 0..3 {
            for i in 0..4 {
                limbs[i + 1] += limbs[i] >> 51;
                limbs[i] &= MASK as u128;
            }
            limbs[0] += 19 * (limbs[4] >> 51);
            limbs[4] &= MASK as u128;
        }
        Self(limbs.map(|v| v as u64))
    }

    fn select(self, other: Self, m: u64) -> Self {
        Self(from_fn(|i| (self.0[i] & !m) | (other.0[i] & m)))
    }

    fn encode(self) -> [u8; 32] {
        // x + 19 carries out if and only if x >= 2^255 - 19.
        let mut candidate = self.0;
        let mut carry = 19;
        for limb in &mut candidate {
            let value = *limb + carry;
            *limb = value & MASK;
            carry = value >> 51;
        }
        let limbs = self.select(Self(candidate), mask(carry)).0;
        let mut bytes = [0; 32];
        for i in 0..255 {
            bytes[i / 8] |= (((limbs[i / 51] >> (i % 51)) & 1) as u8) << (i % 8);
        }
        bytes
    }

    fn decode(bytes: [u8; 32]) -> Option<Self> {
        let mut limbs = [0; 5];
        for i in 0..255 {
            limbs[i / 51] |= u64::from((bytes[i / 8] >> (i % 8)) & 1) << (i % 51);
        }
        let value = Self(limbs);
        (value.encode() == bytes).then_some(value)
    }

    fn pow(self, exponent: [u8; 32]) -> Self {
        let mut r = ONE;
        for i in (0..255).rev() {
            r = r * r;
            // Only public constant exponents are used.
            if exponent[i / 8] >> (i % 8) & 1 != 0 {
                r = r * self;
            }
        }
        r
    }

    fn inverse(self) -> Self {
        let mut exponent = [0xff; 32];
        exponent[0] = 0xeb;
        exponent[31] = 0x7f;
        self.pow(exponent) // p - 2
    }

    fn sqrt(self) -> Option<Self> {
        let mut exponent = [0xff; 32];
        exponent[0] = 0xfe;
        exponent[31] = 0x0f;
        let mut x = self.pow(exponent); // (p + 3) / 8
        if (x * x).encode() != self.encode() {
            x = x * SQRT_M1;
        }
        ((x * x).encode() == self.encode()).then_some(x)
    }
}

impl Add for Field {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self::carry(from_fn(|i| (self.0[i] + rhs.0[i]) as u128))
    }
}

impl Sub for Field {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        // Add 2p before subtracting so there is no unsigned underflow.
        let p = [MASK - 18, MASK, MASK, MASK, MASK];
        Self::carry(from_fn(|i| (2 * p[i] + self.0[i] - rhs.0[i]) as u128))
    }
}

impl Mul for Field {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        let mut out = [0u128; 5];
        for i in 0..5 {
            for j in 0..5 {
                let v = u128::from(self.0[i]) * u128::from(rhs.0[j]);
                if i + j >= 5 {
                    out[i + j - 5] += v * 19;
                } else {
                    out[i + j] += v;
                }
            }
        }
        Self::carry(out)
    }
}

// Scalars modulo L, represented as four little-endian 64-bit limbs.
const ORDER: Scalar = Scalar([0x5812_631a_5cf5_d3ed, 0x14de_f9de_a2f7_9cd6, 0, 1 << 60]);

#[derive(Clone, Copy)]
struct Scalar([u64; 4]);

impl Scalar {
    // Both operands are reduced, so their sum fits 256 bits. Subtract L
    // unconditionally, then retain the sum if the subtraction borrowed.
    fn add(self, rhs: Self) -> Self {
        let mut sum = [0u64; 4];
        let mut difference = [0u64; 4];
        let mut carry = 0u128;
        let mut borrow = 0u128;
        for i in 0..4 {
            let s = u128::from(self.0[i]) + u128::from(rhs.0[i]) + carry;
            sum[i] = s as u64;
            carry = s >> 64;
            let d = (1u128 << 64) + u128::from(sum[i]) - u128::from(ORDER.0[i]) - borrow;
            difference[i] = d as u64;
            borrow = 1 ^ (d >> 64);
        }
        let keep = mask(borrow as u64);
        Self(from_fn(|i| (sum[i] & keep) | (difference[i] & !keep)))
    }

    // Horner evaluation for both digest reduction and signing. The factor
    // is reduced. The multiplier can be the full 512-bit digest.
    fn times(self, bytes: &[u8]) -> Self {
        let mut r = Self([0; 4]);
        for byte in bytes.iter().rev() {
            for i in (0..8).rev() {
                let m = mask(u64::from((byte >> i) & 1));
                r = r.add(r).add(Self(self.0.map(|word| word & m)));
            }
        }
        r
    }

    fn reduce(bytes: &[u8]) -> Self {
        Self([1, 0, 0, 0]).times(bytes)
    }

    fn encode(self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for (dst, limb) in out.chunks_exact_mut(8).zip(self.0) {
            dst.copy_from_slice(&limb.to_le_bytes());
        }
        out
    }
}

// Extended homogeneous coordinates, x = X/Z, y = Y/Z and xy = T/Z.
#[derive(Clone, Copy)]
struct Point {
    x: Field,
    y: Field,
    z: Field,
    t: Field,
}

const IDENTITY: Point = Point {
    x: ZERO,
    y: ONE,
    z: ONE,
    t: ZERO,
};

impl Point {
    fn affine(x: Field, y: Field) -> Self {
        Self {
            x,
            y,
            z: ONE,
            t: x * y,
        }
    }

    fn base() -> Self {
        Self::affine(
            Field([
                1738742601995546,
                1146398526822698,
                2070867633025821,
                562264141797630,
                587772402128613,
            ]),
            Field([
                1801439850948184,
                1351079888211148,
                450359962737049,
                900719925474099,
                1801439850948198,
            ]),
        )
    }

    fn add(self, rhs: Self) -> Self {
        // Complete formula, including doubling and the identity.
        let a = (self.y - self.x) * (rhs.y - rhs.x);
        let b = (self.y + self.x) * (rhs.y + rhs.x);
        let c = self.t * (D + D) * rhs.t;
        let d = (self.z + self.z) * rhs.z;
        let (e, f, g, h) = (b - a, d - c, d + c, b + a);
        Self {
            x: e * f,
            y: g * h,
            z: f * g,
            t: e * h,
        }
    }

    fn scale(self, bytes: &[u8; 32]) -> Self {
        let mut point = IDENTITY;
        for i in (0..256).rev() {
            let m = mask(u64::from((bytes[i / 8] >> (i % 8)) & 1));
            let double = point.add(point);
            let sum = double.add(self);
            point = Self {
                x: double.x.select(sum.x, m),
                y: double.y.select(sum.y, m),
                z: double.z.select(sum.z, m),
                t: double.t.select(sum.t, m),
            };
        }
        point
    }

    fn encode(self) -> [u8; 32] {
        let inv = self.z.inverse();
        let mut out = (self.y * inv).encode();
        out[31] |= ((self.x * inv).encode()[0] & 1) << 7;
        out
    }

    fn identity(self) -> bool {
        self.x.encode() == [0; 32] && self.y.encode() == self.z.encode()
    }

    // Public verification inputs alone enter this decoder.
    fn decode(mut bytes: [u8; 32]) -> Option<Self> {
        let sign = bytes[31] >> 7;
        bytes[31] &= 0x7f;
        let y = Field::decode(bytes)?;
        let yy = y * y;
        let mut x = ((yy - ONE) * (D * yy + ONE).inverse()).sqrt()?;
        if sign == 1 && x.encode() == [0; 32] {
            return None;
        }
        if x.encode()[0] & 1 != sign {
            x = ZERO - x;
        }
        let p = Self::affine(x, y);
        if p.identity() || !p.scale(&ORDER.encode()).identity() {
            return None;
        }
        Some(p)
    }
}

fn expand(seed: &[u8; 32]) -> [u8; 64] {
    let mut expanded = sha512(seed);
    expanded[0] &= 248;
    expanded[31] &= 63;
    expanded[31] |= 64;
    expanded
}

/// Derive the public key from a 32-byte Ed25519 seed.
pub fn public_key(seed: &[u8; 32]) -> [u8; 32] {
    let mut expanded = expand(seed);
    let public = Point::base()
        .scale(expanded[..32].try_into().unwrap())
        .encode();
    expanded.fill(0);
    black_box(&expanded);
    public
}

fn challenge(r: &[u8; 32], public: &[u8; 32], message: &[u8]) -> Scalar {
    Scalar::reduce(&hash::digest(&[r, public, message]))
}

/// Deterministic pure Ed25519 signature over the exact message bytes.
pub fn sign(seed: &[u8; 32], message: &[u8]) -> [u8; 64] {
    let mut expanded = expand(seed);
    let secret: &[u8; 32] = expanded[..32].try_into().unwrap();
    let public = Point::base().scale(secret).encode();
    let mut digest = hash::digest(&[&expanded[32..], message]);
    let mut nonce = Scalar::reduce(&digest);
    let r = Point::base().scale(&nonce.encode()).encode();
    let s = nonce.add(challenge(&r, &public, message).times(secret));
    let mut out = [0; 64];
    out[..32].copy_from_slice(&r);
    out[32..].copy_from_slice(&s.encode());
    expanded.fill(0);
    digest.fill(0);
    nonce.0.fill(0);
    black_box((&expanded, &digest, &nonce));
    out
}

/// Strict verification for release manifests. Reject noncanonical S,
/// invalid compressed points, small-order points and non-subgroup inputs.
pub fn verify(public: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    let r_bytes: &[u8; 32] = signature[..32].try_into().unwrap();
    let s: &[u8; 32] = signature[32..].try_into().unwrap();
    if Scalar::reduce(s).encode() != *s {
        return false;
    }
    let Some(a) = Point::decode(*public) else {
        return false;
    };
    let Some(r) = Point::decode(*r_bytes) else {
        return false;
    };
    let k = challenge(r_bytes, public, message);
    let left = Point::base().scale(s);
    let right = r.add(a.scale(&k.encode()));
    left.encode() == right.encode()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex<const N: usize>(s: &str) -> [u8; N] {
        assert_eq!(s.len(), N * 2);
        from_fn(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap())
    }

    #[test]
    fn sha512_known_answers() {
        assert_eq!(
            sha512(b"abc"),
            hex(
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
            )
        );
        let message = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmno\
                        ijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        let expected = hex(
            "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018\
                            501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909",
        );
        for i in 0..=message.len() {
            assert_eq!(hash::digest(&[&message[..i], &message[i..]]), expected);
        }
    }

    fn vector(seed: &str, key: &str, message: &[u8], signature: &str) {
        let seed = hex(seed);
        let key = hex(key);
        let signature = hex(signature);
        assert_eq!(public_key(&seed), key);
        assert_eq!(sign(&seed, message), signature);
        assert!(verify(&key, message, &signature));
        assert!(!verify(&key, b"changed", &signature));
    }

    // Public test fixtures published in RFC 8032 §7.1.
    #[test]
    fn rfc8032() {
        vector(
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            b"",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
             5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        vector(
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            &[0x72],
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
             085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        );
        vector(
            "c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7",
            "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
            &[0xaf, 0x82],
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac\
             18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
        );
    }

    #[test]
    fn strict_encodings_and_subgroup() {
        let mut p = [0xffu8; 32];
        p[31] = 0x7f;
        p[0] = 0xed;
        assert!(Field::decode(p).is_none());
        assert!(Point::decode(p).is_none());
        assert!(Point::decode([0; 32]).is_none());
        let mut neutral = IDENTITY.encode();
        assert!(Point::decode(neutral).is_none());
        neutral[31] |= 0x80;
        assert!(Point::decode(neutral).is_none());
        let order_two = Point::affine(ZERO, ZERO - ONE);
        assert!(Point::decode(order_two.encode()).is_none());
        assert!(Point::decode(Point::base().add(order_two).encode()).is_none());
        let mut signature = [0; 64];
        signature[32..].copy_from_slice(&ORDER.encode());
        assert!(!verify(&Point::base().encode(), b"", &signature));
        assert_eq!(Scalar::reduce(&ORDER.encode()).encode(), [0; 32]);
    }
}
