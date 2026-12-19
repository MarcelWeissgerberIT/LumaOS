//! Testvektoren RFC 8439 §2.8.2 und draft-irtf-cfrg-xchacha-03 §A.3.1.
use super::*;
use crate::{
    ensure,
    memory::{Frames, SYSTEM},
};

fn same(data: u64, expected: u64, len: u64) -> bool {
    let mut i = 0u64;
    let mut diff = 0u64;
    while i < len {
        diff = diff | unsafe { byte(data + i) ^ byte(expected + i) };
        i = i + 1;
    }
    diff == 0
}

fn altered(key: u64, nonce: u64, aad: u64, data: u64, tag: u64, at: u64) {
    // Der Test muss auch sicherstellen, dass im Fehlerfall nicht ein Byte
    // Klartext im Eingabepuffer landet. Verglichen wird nach der Rückänderung.
    unsafe {
        put(at, byte(at) ^ 1);
    }
    ensure(!open(key, nonce, aad, 12, data, 114, tag), 0xc05);
    unsafe {
        put(at, byte(at) ^ 1);
    }
}

pub fn test(frames: &mut Frames) {
    let frame = frames.need(SYSTEM);
    // Absichtlich versetzte Adressen innerhalb des privaten Testframes.
    let key = frame + 1;
    let nonce = frame + 33;
    let aad = frame + 57;
    let data = frame + 69;
    let tag = data + 114;
    let plain = b"\x4c\x61\x64\x69\x65\x73\x20\x61\x6e\x64\x20\x47\x65\x6e\x74\x6c\
                \x65\x6d\x65\x6e\x20\x6f\x66\x20\x74\x68\x65\x20\x63\x6c\x61\x73\
                \x73\x20\x6f\x66\x20\x27\x39\x39\x3a\x20\x49\x66\x20\x49\x20\x63\
                \x6f\x75\x6c\x64\x20\x6f\x66\x66\x65\x72\x20\x79\x6f\x75\x20\x6f\
                \x6e\x6c\x79\x20\x6f\x6e\x65\x20\x74\x69\x70\x20\x66\x6f\x72\x20\
                \x74\x68\x65\x20\x66\x75\x74\x75\x72\x65\x2c\x20\x73\x75\x6e\x73\
                \x63\x72\x65\x65\x6e\x20\x77\x6f\x75\x6c\x64\x20\x62\x65\x20\x69\
                \x74\x2e" as *const _ as u64;
    let standard = b"\xd3\x1a\x8d\x34\x64\x8e\x60\xdb\x7b\x86\xaf\xbc\x53\xef\x7e\xc2\
                   \xa4\xad\xed\x51\x29\x6e\x08\xfe\xa9\xe2\xb5\xa7\x36\xee\x62\xd6\
                   \x3d\xbe\xa4\x5e\x8c\xa9\x67\x12\x82\xfa\xfb\x69\xda\x92\x72\x8b\
                   \x1a\x71\xde\x0a\x9e\x06\x0b\x29\x05\xd6\xa5\xb6\x7e\xcd\x3b\x36\
                   \x92\xdd\xbd\x7f\x2d\x77\x8b\x8c\x98\x03\xae\xe3\x28\x09\x1b\x58\
                   \xfa\xb3\x24\xe4\xfa\xd6\x75\x94\x55\x85\x80\x8b\x48\x31\xd7\xbc\
                   \x3f\xf4\xde\xf0\x8e\x4b\x7a\x9d\xe5\x76\xd2\x65\x86\xce\xc6\x4b\
                   \x61\x16\
                   \x1a\xe1\x0b\x59\x4f\x09\xe2\x6a\x7e\x90\x2e\xcb\xd0\x60\x06\x91"
        as *const _ as u64;
    let extended = b"\xbd\x6d\x17\x9d\x3e\x83\xd4\x3b\x95\x76\x57\x94\x93\xc0\xe9\x39\
                   \x57\x2a\x17\x00\x25\x2b\xfa\xcc\xbe\xd2\x90\x2c\x21\x39\x6c\xbb\
                   \x73\x1c\x7f\x1b\x0b\x4a\xa6\x44\x0b\xf3\xa8\x2f\x4e\xda\x7e\x39\
                   \xae\x64\xc6\x70\x8c\x54\xc2\x16\xcb\x96\xb7\x2e\x12\x13\xb4\x52\
                   \x2f\x8c\x9b\xa4\x0d\xb5\xd9\x45\xb1\x1b\x69\xb9\x82\xc1\xbb\x9e\
                   \x3f\x3f\xac\x2b\xc3\x69\x48\x8f\x76\xb2\x38\x35\x65\xd3\xff\xf9\
                   \x21\xf9\x66\x4c\x97\x63\x7d\xa9\x76\x88\x12\xf6\x15\xc6\x8b\x13\
                   \xb5\x2e\
                   \xc0\x87\x59\x24\xc1\xc7\x98\x79\x47\xde\xaf\xd8\x78\x0a\xcf\x49"
        as *const _ as u64;
    let mut i = 0u64;
    unsafe {
        while i < 114 {
            if i < 32 {
                put(key + i, 0x80 + i);
            }
            if i < 24 {
                put(nonce + i, 0x40 + i);
            }
            if i < 12 {
                put(aad + i, if i < 4 { 0x50 + i } else { 0xbc + i });
            }
            put(data + i, byte(plain + i));
            i = i + 1;
        }
    }
    let iv = unsafe { read(nonce) };
    ensure(
        aead(key, 7u64 << 32, iv, aad, 12, data, 114, tag, false) && same(data, standard, 130),
        0xc01,
    );
    ensure(
        aead(key, 7u64 << 32, iv, aad, 12, data, 114, tag, true) && same(data, plain, 114),
        0xc02,
    );
    ensure(
        seal(key, nonce, aad, 12, data, 114, tag) && same(data, extended, 130),
        0xc03,
    );
    altered(key, nonce, aad, data, tag, key);
    altered(key, nonce, aad, data, tag, nonce);
    altered(key, nonce, aad, data, tag, nonce + 23);
    altered(key, nonce, aad, data, tag, aad);
    altered(key, nonce, aad, data, tag, data + 113);
    altered(key, nonce, aad, data, tag, tag + 15);
    ensure(
        same(data, extended, 130)
            && open(key, nonce, aad, 12, data, 114, tag)
            && same(data, plain, 114),
        0xc06,
    );
    ensure(
        !seal(key, nonce, aad, 12, data, 114, tag - 1)
            && !open(key, nonce, aad, 12, data, WORD * 64 + 1, tag),
        0xc07,
    );
    unsafe {
        put(nonce + 23, 127);
    }
    ensure(
        seal(key, nonce, 0, 0, 0, 0, tag) && open(key, nonce, 0, 0, 0, 0, tag),
        0xc08,
    );
    frames.put(SYSTEM, frame);
    say!(b"CRYPTO PASS RFC8439 XChaCha20-Poly1305 seal open reject\r\n\0");
}
