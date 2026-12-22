//! Host-side interoperability harness. Run from Kernel:
//! rustc --edition=2021 -O --test browser/authenticator/test_signer.rs -o build/test_signer
//! build/test_signer
//! The guest build uses wrapping arithmetic and a fixed scratch arena.
//! This adapter uses a bounded thread-local byte array and no guest image.
use std::cell::RefCell;
#[path = "ed25519.rs"]
mod ed25519;
#[allow(dead_code)]
#[path = "../../net/tls/x25519.rs"]
mod field;
#[path = "../../update/ed25519.rs"]
mod reference;
#[allow(dead_code)]
#[path = "../../net/tls/wide.rs"]
mod wide;

const WORK: u64 = 0;
const SEED: u64 = 0;
const PUBLIC: u64 = 32;
const MESSAGE: u64 = 64;
const SIGNATURE: u64 = 192;
thread_local! { static ARENA:RefCell<[u8;16384]> = const { RefCell::new([0;16384]) }; }
fn at(p: u64) -> u64 {
    ARENA.with_borrow(|a| u64::from_le_bytes(a[p as usize..p as usize + 8].try_into().unwrap()))
}
fn save(p: u64, v: u64) {
    ARENA.with_borrow_mut(|a| a[p as usize..p as usize + 8].copy_from_slice(&v.to_le_bytes()));
}
fn b(p: u64) -> u64 {
    if p > u32::MAX as u64 {
        // Read-only byte-string constants from the actual guest code.
        return unsafe { *(p as *const u8) as u64 };
    }
    ARENA.with_borrow(|a| a[p as usize] as u64)
}
fn set(p: u64, v: u64) {
    ARENA.with_borrow_mut(|a| a[p as usize] = v as u8);
}
fn clear(p: u64, n: u64) {
    ARENA.with_borrow_mut(|a| a[p as usize..(p + n) as usize].fill(0));
}
fn copy(p: u64, src: u64, n: u64) {
    for i in 0..n {
        set(p + i, b(src + i));
    }
}
fn eq(p: u64, q: u64, n: u64) -> bool {
    (0..n).all(|i| b(p + i) == b(q + i))
}
fn u32be(p: u64) -> u64 {
    (b(p) << 24) | (b(p + 1) << 16) | (b(p + 2) << 8) | b(p + 3)
}
fn put32(p: u64, v: u64) {
    for i in 0..4 {
        set(p + i, v >> (24 - i * 8));
    }
}

fn guest(seed: &[u8; 32], message: &[u8]) -> ([u8; 32], [u8; 64]) {
    assert!(message.len() <= 69);
    copy(SEED, seed.as_ptr() as u64, 32);
    copy(MESSAGE, message.as_ptr() as u64, message.len() as u64);
    ed25519::sign(SEED, PUBLIC, MESSAGE, message.len() as u64, SIGNATURE);
    (
        std::array::from_fn(|i| b(PUBLIC + i as u64) as u8),
        std::array::from_fn(|i| b(SIGNATURE + i as u64) as u8),
    )
}
fn hex<const N: usize>(s: &str) -> [u8; N] {
    assert_eq!(s.len(), 2 * N);
    std::array::from_fn(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap())
}
#[test]
fn rfc8032_guest() {
    // Public test vectors, RFC 8032 §7.1.
    let seed = hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
    let (key, sig) = guest(&seed, b"");
    assert_eq!(
        key,
        hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
    );
    assert_eq!(
        sig,
        hex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
                       5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
        )
    );
    let seed = hex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb");
    let (key, sig) = guest(&seed, &[0x72]);
    assert_eq!(
        key,
        hex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")
    );
    assert_eq!(
        sig,
        hex(
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
                       085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00"
        )
    );
}
#[test]
fn webauthn_transcript() {
    // The host implementation uses different field and scalar formats.
    for i in 0..4u8 {
        let seed = [i; 32];
        let mut data = [i; 69];
        data[32] = 1;
        data[33..37].fill(0);
        let (key, sig) = guest(&seed, &data);
        assert_eq!(key, reference::public_key(&seed));
        assert_eq!(sig, reference::sign(&seed, &data));
        assert!(reference::verify(&key, &data, &sig));
        data[68] ^= 1;
        assert!(!reference::verify(&key, &data, &sig));
    }
}
