//! For the temporary test copy created by check_vectors.py only. The test
//! format loaded through QEMU supports only the two verified corpus revisions.
use super::{aead, open, seal};
use crate::ensure;
use crate::memory::{byte, put, read, Frames, SYSTEM};

fn copy(dst: u64, src: u64, len: u64) {
    let mut i = 0u64;
    while i < len {
        unsafe {
            put(dst + i, byte(src + i));
        }
        i = i + 1;
    }
}

fn same(a: u64, b: u64, len: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        if unsafe { byte(a + i) != byte(b + i) } {
            return false;
        }
        i = i + 1;
    }
    true
}

pub fn verify(frames: &mut Frames) {
    let arena = frames.need(SYSTEM);
    let mut pos = 0xf2000000u64;
    let count = unsafe { read(pos) };
    ensure(count == 622, 0xcca);
    pos = pos + 8;
    let mut i = 0u64;
    let mut positive = 0u64;
    while i < count {
        unsafe {
            let tc = read(pos);
            let iv = read(pos + 8);
            let len = read(pos + 16);
            let ad = read(pos + 24);
            let pass = read(pos + 32) == 1;
            let key = pos + 40;
            let nonce = key + 32;
            let aad = nonce + iv;
            let msg = aad + ad;
            let ct = msg + len;
            let tag = ct + len;
            ensure((iv == 12 || iv == 24) && len <= 513 && ad <= 513, 0xccb);
            let data = arena + (i & 15);
            let auth = data + len;
            let fixed = read(nonce) << 32;
            let hi = read(nonce + 4);
            copy(data, ct, len + 16);
            let opened = if iv == 24 {
                open(key, nonce, aad, ad, data, len, auth)
            } else {
                aead(key, fixed, hi, aad, ad, data, len, auth, true)
            };
            if (opened && !pass)
                || (!opened && pass)
                || !same(data, if pass { msg } else { ct }, len)
            {
                crate::hex(tc);
                crate::fail(0xccc);
            }
            if pass {
                let sealed = if iv == 24 {
                    seal(key, nonce, aad, ad, data, len, auth)
                } else {
                    aead(key, fixed, hi, aad, ad, data, len, auth, false)
                };
                if !sealed || !same(data, ct, len + 16) {
                    crate::hex(tc);
                    crate::fail(0xccd);
                }
                positive = positive + 1;
            }
            pos = tag + 16;
        }
        i = i + 1;
    }
    ensure(positive == 502, 0xcce);
    frames.put(SYSTEM, arena);
    say!(b"WYCHEPROOF PASS valid=502 rejected=120\r\n\0");
}
