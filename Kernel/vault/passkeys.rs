//! CPU 0, EL1 only. Each encrypted LumaFS metadata slot leaves space
//! for one independently sealed passkey page. A normal file transaction
//! (including a 256 -> 512 MiB conversion) never touches these pages.
use super::*;
use crate::{account_kdf, desktop::passkey, net, pulse};

pub(super) const OFFSET: u64 = 0x1f0000;
const MAGIC_V1: u64 = 0x31304b50554d554c;
const PAGE: u64 = 4096;
const TABLE: u64 = 0xcd1b_0000;
const DISK: u64 = TABLE + PAGE;
const PIN: u64 = DISK + PAGE;
const UNLOCK: u64 = PIN + 32;
const TEST: u64 = UNLOCK + 32;
pub(super) const BYTES: u64 = 3 * PAGE;

// Bytes 0..40 are magic, generation (odd = first slot) and nonce.
// The count, attempt state, random salt and all records are confidential.
const COUNT: u64 = TABLE + 40;
const TRIES: u64 = TABLE + 48;
const AFTER: u64 = TABLE + 56;
const SALT: u64 = TABLE + 64;
const RECORD: u64 = TABLE + 128;
const STRIDE: u64 = 224;
const LIMIT: u64 = 16;

pub(super) fn wipe() {
    clear(TABLE, BYTES);
}

fn random32(dst: u64) -> bool {
    credential::fresh(dst) && credential::fresh(dst + 16)
}

fn load(slot: u64, p: u64) -> bool {
    if !storage::io(storage::device(), IN, slot + OFFSET, PAGE, p) {
        return false;
    }
    if zeros(p, PAGE) {
        return true;
    }
    let gen = get(p + 8);
    get(p) == MAGIC_V1
        && gen != 0
        && gen != MAX
        && gen & 1 == (slot == FIRST) as u64
        && crypto::open(KEY, p + 16, p, 40, p + 40, 4040, p + 4080)
}

fn read_table() -> bool {
    if crate::smp::id() != 0
        || !lumafs::encrypted()
        || zeros(KEY, 32)
        || !storage::begin()
        || !load(FIRST, TABLE)
        || !load(SECOND, DISK)
    {
        return false;
    }
    let a = get(TABLE + 8);
    let b = get(DISK + 8);
    if a == 0 && b == 0 {
        return true;
    }
    // Never silently roll back a retry counter on a torn or missing page.
    if a + 1 == b {
        copy(TABLE, DISK, PAGE);
    } else if b + 1 != a {
        return false;
    }
    let count = get(COUNT);
    count != 0 && count <= LIMIT && get(TRIES) <= 7
}

fn publish() -> bool {
    let gen = get(TABLE + 8) + 1;
    let offset = OFFSET + if gen & 1 != 0 { FIRST } else { SECOND };
    let dev = storage::device();
    set(TABLE, MAGIC_V1);
    set(TABLE + 8, gen);
    copy(DISK, TABLE, PAGE);
    gen < MAX
        && nonce(DISK + 16)
        && crypto::seal(KEY, DISK + 16, DISK, 40, DISK + 40, 4040, DISK + 4080)
        && storage::io(dev, OUT, offset, PAGE, DISK)
        && storage::flush(dev)
        && check(dev, offset, DISK, PAGE)
}

// A zero ID pointer selects the single discoverable key for this RP.
// Explicit lists can also select a PIN-protected non-resident key.
fn find(rp: u64, id: u64) -> u64 {
    let mut r = RECORD;
    while r < RECORD + get(COUNT) * STRIDE {
        if equal(r, rp, 32)
            && (if id == 0 {
                get(r + 136) == 1
            } else {
                equal(r + 32, id, 32)
            })
        {
            return r;
        }
        r = r + STRIDE;
    }
    0
}

pub(crate) fn available(rp: u64, id: u64) -> bool {
    let ok = read_table() && find(rp, id) == 0;
    wipe();
    ok
}

fn unlock(url: u64, len: u64, r: u64, deadline: u64) -> bool {
    let setup = get(COUNT) == 0;
    if setup && !random32(SALT) {
        return false;
    }
    let mut retry = false;
    loop {
        if net::time() < get(AFTER) {
            say!(b"PASSKEY LOCKED\r\n\0");
            passkey::locked(url, len);
            return false;
        }
        let n = passkey::prompt(url, len, PIN, setup, retry, deadline);
        if n == 0 {
            say!(b"ZUNDER WEBAUTHN CANCEL\r\n\0");
            return false;
        }
        if !setup {
            // Reserve the attempt durably *before* checking the PIN.
            let prior = get(TRIES);
            let count = if prior < 7 { prior + 1 } else { 7u64 };
            set(TRIES, count);
            if count >= 3 {
                set(AFTER, net::time() + (30u64 << (count - 3)));
            }
            if !publish() {
                return false;
            }
        }
        account_kdf::derive(PIN, n, SALT, UNLOCK);
        clear(PIN, 32);
        if pulse::now() >= deadline {
            return false;
        }
        if setup {
            return true;
        }
        // Verify by opening an existing seed. Never store a PIN verifier
        // or unwrap into a page that could be written back to disk.
        copy(TEST, r + 168, 32);
        if crypto::open(UNLOCK, r + 144, r, 144, TEST, 32, r + 200) {
            set(TRIES, 0);
            set(AFTER, 0);
            return true;
        }
        clear(UNLOCK, 64);
        retry = true;
    }
}

fn run(
    rp: u64,
    url: u64,
    len: u64,
    page: u64,
    id: u64,
    seed: u64,
    user: u64,
    deadline: u64,
) -> bool {
    if !read_table() {
        return false;
    }
    let named = get(page + 32) == 32;
    if get(page) == 1 {
        let resident = get(page + 48) & 2 != 0;
        let count = get(COUNT);
        if count == LIMIT
            || (named && find(rp, id) != 0)
            || (resident && find(rp, 0) != 0)
            || !unlock(url, len, RECORD, deadline)
            || !random32(id)
            || !random32(seed)
        {
            return false;
        }
        // The RP hash, random ID, user handle and discoverability bit
        // are all associated data for this individual wrapped seed.
        let r = RECORD + count * STRIDE;
        copy(r, rp, 32);
        copy(r + 32, id, 32);
        set(r + 64, get(page + 24));
        copy(r + 72, page + 448, get(page + 24));
        set(r + 136, resident as u64);
        copy(r + 168, seed, 32);
        if !nonce(r + 144) || !crypto::seal(UNLOCK, r + 144, r, 144, r + 168, 32, r + 200) {
            return false;
        }
        set(COUNT, count + 1);
    } else {
        let r = find(rp, if named { id } else { 0 });
        if r == 0 || get(r + 64) == 0 || get(r + 64) > 64 || !unlock(url, len, r, deadline) {
            return false;
        }
        copy(seed, TEST, 32);
        copy(id, r + 32, 32);
        copy(user, r + 64, 72);
    }
    pulse::now() < deadline && publish()
}

pub(crate) fn authorize(
    rp: u64,
    url: u64,
    len: u64,
    page: u64,
    id: u64,
    seed: u64,
    user: u64,
    deadline: u64,
) -> bool {
    let ok = run(rp, url, len, page, id, seed, user, deadline);
    wipe();
    passkey::finish();
    ok
}
