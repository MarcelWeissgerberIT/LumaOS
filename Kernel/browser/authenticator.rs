//! Zunder platform authenticator. The caller has already checked the
//! active document and obtained approval for this specific invocation.
//! PIN-protected passkeys or UP-only credentials. Ed25519, fmt=none. No
//! signature counter. No credential private material crosses into EL0.
//! https://www.w3.org/TR/webauthn-3/#sctn-authenticator-data
use crate::memory::{byte, put, read, write};
use crate::vault::{clear, copy};
use crate::{net, vault};

// Compile the same field and SHA-512 operations used by TLS with
// independent, fixed scratch pages. Never touch a suspended TLS session.
#[path = "authenticator/ed25519.rs"]
mod ed25519;
#[allow(dead_code)]
#[path = "../net/tls/x25519.rs"]
mod field;
#[allow(dead_code)]
#[path = "../net/tls/wide.rs"]
mod wide;

const WORK: u64 = 0xcd1a_0000;
const SIZE: u64 = 16384;
// First 2 KiB for the ceremony. The signer owns 0x800..0x2000, field
// arithmetic uses 0x2000..0x2b40 and SHA-512 uses 0x3000..0x3400.
const CLIENT: u64 = WORK;
const AUTH: u64 = WORK + 0x300;
const ATTEST: u64 = AUTH - 30;
const SPKI: u64 = WORK + 0x400;
const PUBLIC: u64 = SPKI + 12;
const SIGNATURE: u64 = WORK + 0x440;
const ID: u64 = WORK + 0x480;
const SEED: u64 = WORK + 0x4a0;
const USER: u64 = WORK + 0x4c0;

fn b(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn set(p: u64, v: u64) {
    unsafe {
        put(p, v);
    }
}
fn at(p: u64) -> u64 {
    unsafe { read(p) }
}
fn save(p: u64, v: u64) {
    unsafe {
        write(p, v);
    }
}
fn u32be(p: u64) -> u64 {
    (b(p) << 24) | (b(p + 1) << 16) | (b(p + 2) << 8) | b(p + 3)
}
fn put32(p: u64, v: u64) {
    set(p, v >> 24);
    set(p + 1, v >> 16);
    set(p + 2, v >> 8);
    set(p + 3, v);
}
fn eq(a: u64, c: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if b(a + i) != b(c + i) {
            return false;
        }
        i = i + 1;
    }
    true
}

fn digit(c: u64) -> bool {
    c >= 48 && c <= 57
}

// Restrict RP IDs to exact lower-case DNS hosts, a subset of WebAuthn.
// No suffix matching, public-suffix guesses, IP literals or delegated
// origins. The origin signed in clientDataJSON includes non-default ports.
fn origin(url: u64, n: u64, page: u64) -> u64 {
    if n < 9 || n > 512 || !eq(url, b"https://" as *const _ as u64, 8) {
        return 0;
    }
    let host = url + 8;
    let end = url + n;
    let mut p = host;
    let mut label = 0u64;
    let mut letters = false;
    while p < end && b(p) != 47 && b(p) != 63 && b(p) != 58 {
        let c = b(p);
        if c == 46 {
            if label == 0 || b(p - 1) == 45 {
                return 0;
            }
            label = 0;
            letters = false;
        } else {
            if c >= 97 && c <= 122 {
                letters = true;
            } else if !digit(c) && !(c == 45 && label != 0) {
                return 0;
            }
            label = label + 1;
            if label > 63 {
                return 0;
            }
        }
        p = p + 1;
    }
    let size = p - host;
    if size > 253 || label == 0 || !letters || b(p - 1) == 45 {
        return 0;
    }
    // Avoid non-canonical numeric host interpretations.
    if label > 2 && b(p - label) == 48 && b(p - label + 1) == 120 {
        return 0;
    }
    let rp = at(page + 16);
    if rp != 0 && (rp != size || !eq(page + 192, host, size)) {
        return 0;
    }
    let mut limit = p;
    if p < end && b(p) == 58 {
        p = p + 1;
        if p == end || b(p) == 48 {
            return 0;
        }
        let mut port = 0u64;
        while p < end && digit(b(p)) {
            port = port * 10 + b(p) - 48;
            if port > 65535 {
                return 0;
            }
            p = p + 1;
        }
        if port == 0 {
            return 0;
        }
        if port != 443 {
            limit = p;
        }
    }
    if p < end && b(p) != 47 && b(p) != 63 {
        return 0;
    }
    net::digest(host, size, AUTH);
    limit - url
}

fn append(mut p: u64, mut text: u64) -> u64 {
    while b(text) != 0 {
        set(p, b(text));
        text = text + 1;
        p = p + 1;
    }
    p
}
macro_rules! literal {
    ($p:expr,$text:expr) => {
        append($p, $text as *const _ as u64)
    };
}
fn encode(mut p: u64, src: u64, n: u64) -> u64 {
    let alphabet =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_" as *const _ as u64;
    let mut bits = 0u64;
    let mut value = 0u64;
    let mut i = 0u64;
    while i < n {
        value = (value << 8) | b(src + i);
        i = i + 1;
        bits = bits + 8;
        while bits >= 6 {
            bits = bits - 6;
            set(p, b(alphabet + ((value >> bits) & 63)));
            p = p + 1;
        }
    }
    if bits != 0 {
        set(p, b(alphabet + ((value << (6 - bits)) & 63)));
        p = p + 1;
    }
    p
}

fn client_data(url: u64, len: u64, challenge: u64, n: u64, create: bool) -> u64 {
    let mut p = if create {
        literal!(CLIENT, b"{\"type\":\"webauthn.create\",\"challenge\":\"\0")
    } else {
        literal!(CLIENT, b"{\"type\":\"webauthn.get\",\"challenge\":\"\0")
    };
    p = encode(p, challenge, n);
    p = literal!(p, b"\",\"origin\":\"\0");
    copy(p, url, len);
    literal!(p + len, b"\",\"crossOrigin\":false}\0") - CLIENT
}

fn register() {
    // Sanitized none attestation. Flags = UP | AT. signCount and the
    // anonymized AAGUID are zero from initialization of the workspace.
    set(AUTH + 32, 65);
    set(AUTH + 54, 32);
    copy(AUTH + 55, ID, 32);
    // Canonical CBOR COSE_Key {1:1, 3:-8, -1:6, -2:<Ed25519 public key>}.
    copy(
        AUTH + 87,
        b"\xa4\x01\x01\x03\x27\x20\x06\x21\x58\x20" as *const _ as u64,
        10,
    );
    ed25519::public_key(SEED, PUBLIC);
    copy(AUTH + 97, PUBLIC, 32);
    // RFC 8410 SubjectPublicKeyInfo, followed by the same raw public key.
    copy(
        SPKI,
        b"\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00" as *const _ as u64,
        12,
    );
    copy(
        ATTEST,
        b"\xa3\x63fmt\x64none\x67attStmt\xa0\x68authData\x58\x81" as *const _ as u64,
        30,
    );
}

// Only public data is serialized. With at most 128 challenge bytes and a
// 267-byte origin this stays below 1,536 bytes including the SPKI and CBOR.
fn response(page: u64, n: u64, create: bool) -> u64 {
    clear(page, 4096);
    let mut p = literal!(page, b"{\"id\":\"\0");
    p = encode(p, ID, 32);
    p = literal!(p, b"\",\"rawId\":\"\0");
    p = encode(p, ID, 32);
    p=literal!(p,b"\",\"type\":\"public-key\",\"authenticatorAttachment\":\"platform\",\"clientExtensionResults\":{},\"response\":{\"clientDataJSON\":\"\0");
    p = encode(p, CLIENT, n);
    p = literal!(p, b"\",\"authenticatorData\":\"\0");
    p = encode(p, AUTH, if create { 129 } else { 37 });
    if create {
        p = literal!(p, b"\",\"attestationObject\":\"\0");
        p = encode(p, ATTEST, 159);
        p = literal!(
            p,
            b"\",\"transports\":[\"internal\"],\"publicKeyAlgorithm\":-8,\"publicKey\":\"\0"
        );
        p = encode(p, SPKI, 44);
    } else {
        p = literal!(p, b"\",\"signature\":\"\0");
        p = encode(p, SIGNATURE, 64);
        if at(USER) != 0 {
            p = literal!(p, b"\",\"userHandle\":\"\0");
            p = encode(p, USER + 8, at(USER));
        }
    }
    literal!(p, b"\"}}\0") - page
}

fn run(url: u64, len: u64, page: u64, deadline: u64) -> u64 {
    let op = at(page);
    let challenge = at(page + 8);
    let handle = at(page + 24);
    let id = at(page + 32);
    let flags = at(page + 48);
    let create = op == 1;
    if challenge < 16
        || challenge > 128
        || (id != 0 && id != 32)
        || (create && (handle == 0 || handle > 64))
        || flags > 3
        || (!create && (op != 2 || handle != 0 || flags > 1))
    {
        return 0;
    }
    let size = origin(url, len, page);
    if size == 0 {
        return 0;
    }
    if id == 32 {
        copy(ID, page + 512, 32);
    }
    let old = id == 32 && vault::webauthn_key(AUTH, ID, SEED, false);
    if old && (create || flags != 0) {
        // An existing UP-only key must never acquire a UV flag.
        return 0;
    }
    let verified = if create { flags != 0 } else { !old };
    if verified {
        if !vault::passkeys::authorize(AUTH, url, size, page, ID, SEED, USER, deadline) {
            return 0;
        }
    } else if create
        && ((id != 0 && !vault::passkeys::available(AUTH, ID))
            || !vault::webauthn_key(AUTH, ID, SEED, true))
    {
        return 0;
    }
    if crate::pulse::now() >= deadline {
        return 0;
    }
    let n = client_data(url, size, page + 64, challenge, create);
    if create {
        register();
        if verified {
            set(AUTH + 32, 69);
        }
    } else {
        set(AUTH + 32, if verified { 5 } else { 1 });
        net::digest(CLIENT, n, AUTH + 37);
        ed25519::sign(SEED, PUBLIC, AUTH, 69, SIGNATURE);
    }
    response(page, n, create)
}

// The input page contains seven u64 words followed by challenge, RP ID,
// user handle and credential ID bytes at offsets 64, 192, 448 and 512.
// On create an optional ID is the single excluded credential. On success
// page holds only WebAuthn response JSON. Serialized by the EL1 broker.
pub(super) fn perform(url: u64, len: u64, page: u64, scratch: u64, deadline: u64) -> u64 {
    if scratch != WORK {
        return 0;
    }
    clear(WORK, SIZE);
    let n = run(url, len, page, deadline);
    clear(WORK, SIZE);
    if n == 0 {
        clear(page, 4096);
    }
    n
}
