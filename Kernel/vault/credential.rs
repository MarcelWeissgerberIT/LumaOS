//! Non-discoverable WebAuthn credentials. A relying party stores the 32-byte
//! handle. No private signing keys, account list or new records on disk.
//! RFC 5869 extract and single-block expand, with independent labels for
//! the handle authenticator and the Ed25519 seed. EL1, CPU 0 only.
use super::*;
use crate::net::sha256::mac_at;

// The next page belongs to the broker. Keep all intermediate hashes
// outside the suspended TLS worker's stack and scratch buffers.
const STATE: u64 = 0xcd1a_4000;
const PAD: u64 = STATE + 704;
const ROOT: u64 = STATE + 864;
const INFO: u64 = ROOT + 32;
const TAG: u64 = INFO + 64;

#[inline(never)]
pub(super) fn fresh(id: u64) -> bool {
    let n = get(ENTROPY_LEFT);
    if n < 16 || n > 65536 {
        return false;
    }
    let p = ENTROPY + n - 16;
    copy(id, p, 16);
    clear(p, 16);
    set(ENTROPY_LEFT, n - 16);
    !zeros(id, 16)
}

pub(crate) fn webauthn_key(rp_hash: u64, id: u64, seed: u64, create: bool) -> bool {
    clear(seed, 32);
    if crate::smp::id() != 0 || !lumafs::encrypted() || zeros(KEY, 32) || (create && !fresh(id)) {
        return false;
    }
    let salt = b"LumaOS WebAuthn credential v1   " as *const _ as u64;
    mac_at(salt, KEY, 32, ROOT, STATE, PAD);
    // Fixed-width info = label (4), RP ID hash (32), random handle (16),
    // then the HKDF block index 0x01.
    copy(INFO, b"auth" as *const _ as u64, 4);
    copy(INFO + 4, rp_hash, 32);
    copy(INFO + 36, id, 16);
    unsafe { put(INFO + 52, 1) }
    mac_at(ROOT, INFO, 53, TAG, STATE, PAD);
    if create {
        copy(id + 16, TAG, 16);
    }
    let diff = (get(id + 16) ^ get(TAG)) | (get(id + 24) ^ get(TAG + 8));
    if diff == 0 {
        copy(INFO, b"sign" as *const _ as u64, 4);
        mac_at(ROOT, INFO, 53, seed, STATE, PAD);
    }
    clear(STATE, 4096);
    diff == 0
}
