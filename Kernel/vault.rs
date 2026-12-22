//! LumaFS 0.6 and 0.7. Encrypted guest drive with two metadata sets.
//! One sector selects the new generation after FLUSH. The authentication
//! tag protects the selection and all metadata.
use crate::desktop::login;
use crate::lumafs::NOTE;
use crate::memory::{byte, put, read, write};
use crate::storage::{CACHE, IN, INDEX, OUT, PREFIX};
use crate::{crypto, lumafs, storage};

pub const SIZE: u64 = 256 << 20;
pub const MAX_FILE: u64 = 120 << 20;
const CONTROL: u64 = 0xc300_c000;
const MODE: u64 = 0x4c55_4d41_5630_3601;
const MAGIC: u64 = 0x3630544c5541564c; // LVAULT06
const LEGACY: u64 = 0xe000_0000;
const SECTOR: u64 = 512;
const HEADER: u64 = 0xd000_0000;
const KEY: u64 = HEADER + 0x1000;
const RANDOM: u64 = KEY + 32;
// CPU 0 consumes the boot entropy pool from the end. Separate from
// the volume key and the TLS seed, shared with the getrandom syscall.
pub(crate) const ENTROPY: u64 = 0xcf02_0000;
pub(crate) const ENTROPY_LEFT: u64 = ENTROPY - 8;
const SEQ: u64 = KEY + 48;
const BUF: u64 = HEADER + 0x20000;
const BUFFER_SIZE: u64 = 0x20000;
const CIPHER: u64 = 0xd020_0000;
const PLAIN: u64 = 0xd040_0000;
// Both formats store payloads in the same sectors. The larger block
// index still fits between the two metadata sets.
const LARGE_MAGIC: u64 = 0x3730544c5541564c; // LVAULT07
const META06: u64 = 0x150000;
const META07: u64 = 0x190000;
// Authenticated optional tail. Old volumes retain their original format
// until a window saves its first snapshot. Never trust a disk length.
const TAIL: u64 = HEADER + 40;
const EXTENDED: u64 = KEY + 56;
const LOOKUP_BYTES: u64 = KEY + 64;
const SNAPSHOT: u64 = crate::script_abi::STATE_BYTES;
const EXTRA: u64 = 256 * SNAPSHOT;
pub fn size() -> u64 {
    if get(CONTROL + 80) == 1 {
        512 << 20
    } else {
        SIZE
    }
}
pub fn max_file() -> u64 {
    if size() == SIZE {
        MAX_FILE
    } else {
        (384 << 20) + 32
    }
}
fn meta_len() -> u64 {
    let base = if get(HEADER) == LARGE_MAGIC {
        META07
    } else {
        META06
    };
    if get(TAIL) == EXTRA {
        base + EXTRA
    } else {
        base
    }
}
fn page_bytes(n: u64) -> u64 {
    (n + 4095) & 0xffff_ffff_ffff_f000
}

// Two authenticated metadata images, header and key pages, the bounded
// crypto/verification buffers and live block pointers. The common storage
// cache and launcher control page are accounted for by their owners.
pub fn ram_bytes() -> u64 {
    if !lumafs::encrypted() {
        return 0;
    }
    passkeys::BYTES + 2 * page_bytes(meta_len()) + 8192 + BUFFER_SIZE + BLOCK + get(LOOKUP_BYTES)
}
const MAP: u64 = PLAIN + PREFIX - NOTE;
const DATA: u64 = 6 << 20;
const BLOCK: u64 = 65536;
fn blocks_count() -> u64 {
    (size() - DATA) >> 16
}
const LOOKUP: u64 = 0xd080_0000;
pub const STAGE: u64 = 0xd180_0000;
const MAX: u64 = 0xffff_ffff_ffff_ffff;
const FIRST: u64 = 0x200000;
const SECOND: u64 = 0x400000;

// Kernel-only metadata follows each format's block index. The former 8 KiB
// gap holds one optional script record per ID, all zero on older volumes.
// Lifetimes and LumaFLY keep their original offsets. No path maps these bytes.
const SCRIPT_RECORD: u64 = 32;
const SCRIPT_BYTES: u64 = 256 * SCRIPT_RECORD;
const LIVES: u64 = 256 * 8;
const FLY_BYTES: u64 = 4096;
const PRIVATE_BYTES: u64 = LIVES + FLY_BYTES;
const PRIVATE06: u64 = PLAIN + 0x146800;
const PRIVATE07: u64 = PLAIN + 0x186800;
fn private_base() -> u64 {
    // On growth the RAM layout uses the destination size before the first
    // transaction swaps the old authenticated header for a new one.
    if size() == SIZE {
        PRIVATE06
    } else {
        PRIVATE07
    }
}
fn private_fits() -> bool {
    MAP + ((SIZE - DATA) >> 16) * 64 <= PRIVATE06 - SCRIPT_BYTES
        && PRIVATE06 + PRIVATE_BYTES <= PLAIN + META06
        && MAP + blocks_count() * 64 <= private_base() - SCRIPT_BYTES
        && PRIVATE07 + PRIVATE_BYTES <= IDENTITY
        && IDENTITY + 32768 <= PLAIN + META07
        && META07 + EXTRA <= passkeys::OFFSET
        && passkeys::OFFSET + 4096 <= SECOND - FIRST
        && SECOND + META07 + EXTRA <= DATA
}

fn get(p: u64) -> u64 {
    unsafe { read(p) }
}
fn set(p: u64, v: u64) {
    unsafe {
        write(p, v);
    }
}
pub fn mode() -> bool {
    get(CONTROL) == MODE
}
pub fn expanded() -> bool {
    mode() && size() != SIZE && get(CONTROL + 96) == 1
}
pub fn device_size() -> u64 {
    if expanded() {
        size() + (2 << 30)
    } else {
        size()
    }
}
pub fn classic() -> bool {
    get(CONTROL) == 0
}
pub fn importing() -> bool {
    get(CONTROL + 56) == 1
}

// Only fixed kernel regions and transfers validated by the caller
// are permitted. Partial final blocks may have arbitrary lengths.
#[inline(never)]
pub fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    if (dst | src) & 7 == 0 {
        while i + 8 <= n {
            set(dst + i, get(src + i));
            i = i + 8;
        }
    }
    while i < n {
        unsafe {
            put(dst + i, byte(src + i));
        }
        i = i + 1;
    }
}
#[inline(never)]
pub fn clear(dst: u64, n: u64) {
    let mut i = 0u64;
    while i + 8 <= n {
        set(dst + i, 0);
        i = i + 8;
    }
    while i < n {
        unsafe {
            put(dst + i, 0);
        }
        i = i + 1;
    }
}
fn equal(a: u64, b: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(a + i) != get(b + i) {
            return false;
        }
        i = i + 8;
    }
    true
}
fn zeros(a: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(a + i) != 0 {
            return false;
        }
        i = i + 8;
    }
    true
}
pub fn wipe() {
    lumadb::wipe();
    passkeys::wipe();
    clear(CONTROL + 8, 48);
    clear(KEY, 64);
    if mode() {
        clear(BUF, BUFFER_SIZE);
        clear(PLAIN, META07 + EXTRA);
        clear(CACHE + NOTE, PREFIX - NOTE);
    }
}

// Each guest boot receives 128 fresh random bits from the host.
// A write interruption never causes a counter value to be reissued.
fn nonce(dst: u64) -> bool {
    let seq = get(SEQ);
    if seq == MAX {
        return false;
    }
    copy(dst, RANDOM, 16);
    set(dst + 16, seq);
    set(SEQ, seq + 1);
    true
}
fn slot() -> u64 {
    if get(HEADER + 8) == 0 {
        FIRST
    } else {
        SECOND
    }
}
fn check(dev: u64, offset: u64, src: u64, len: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        let n = if len - i > BUFFER_SIZE {
            BUFFER_SIZE
        } else {
            len - i
        };
        if !storage::io(dev, IN, offset + i, n, BUF) {
            return false;
        }
        if src == 0 {
            if !zeros(BUF, n) {
                return false;
            }
        } else if !equal(BUF, src + i, n) {
            return false;
        }
        i = i + n;
    }
    true
}
pub fn unchanged(dev: u64) -> bool {
    check(dev, 0, HEADER, SECTOR) && check(dev, slot(), CIPHER, meta_len())
}
fn transfer(dev: u64, op: u64) -> bool {
    let mut i = 0u64;
    while i < meta_len() {
        let n = if meta_len() - i > BUFFER_SIZE {
            BUFFER_SIZE
        } else {
            meta_len() - i
        };
        if !storage::io(dev, op, slot() + i, n, CIPHER + i) {
            return false;
        }
        i = i + n;
    }
    true
}

pub fn commit(dev: u64) -> bool {
    if !blocks::index() {
        return false;
    }
    copy(PLAIN, CACHE + NOTE, PREFIX - NOTE);
    // Retire the pre-LumaDB assistant image lazily, inside a normal
    // filesystem commit. Never resurrect it if the DB goes missing.
    if lumadb::fly_present() {
        clear(private_base() + LIVES, FLY_BYTES);
        set(private_base() + LIVES, 0x32594c46414d554c);
    }
    let next = if get(HEADER) == MAGIC || get(HEADER) == LARGE_MAGIC {
        1 - get(HEADER + 8)
    } else {
        0u64
    };
    clear(HEADER, SECTOR);
    set(HEADER, if size() == SIZE { MAGIC } else { LARGE_MAGIC });
    set(TAIL, get(EXTENDED));
    copy(CIPHER, PLAIN, meta_len());
    set(HEADER + 8, next);
    // Fixed selector. All bytes before the tag form associated data.
    // The old generation remains fully readable until publication.
    nonce(HEADER + 16)
        && crypto::seal(
            KEY,
            HEADER + 16,
            HEADER,
            496,
            CIPHER,
            meta_len(),
            HEADER + 496,
        )
        && transfer(dev, OUT)
        && storage::flush(dev)
        && check(dev, slot(), CIPHER, meta_len())
        && storage::io(dev, OUT, 0, SECTOR, HEADER)
        && storage::flush(dev)
        && check(dev, 0, HEADER, SECTOR)
}

fn legacy(template: u64) -> bool {
    // The 0.5 import reads only the host-provided copy in guest RAM.
    copy(CACHE + INDEX, LEGACY + INDEX, PREFIX - INDEX);
    lumafs::prepare_disk(template, LEGACY + NOTE, false)
        && lumafs::restore()
        && equal(CACHE, LEGACY, PREFIX)
        && zeros(LEGACY + PREFIX, crate::exfat::SIZE - PREFIX)
}
fn initialize(dev: u64, template: u64) -> bool {
    if !check(dev, 0, 0, device_size()) {
        return false;
    }
    clear(PLAIN, META07 + EXTRA);
    clear(CACHE + INDEX, PREFIX - INDEX);
    let import = importing();
    if import {
        let valid = legacy(template);
        clear(LEGACY, crate::exfat::SIZE);
        if !valid {
            return false;
        }
    } else if !lumafs::prepare_disk(template, PLAIN, true) {
        return false;
    }
    if login::active() || login::terminal_setup() {
        save_account();
    }
    if !commit(dev) {
        return false;
    }
    if import {
        say!(b"VAULT IMPORT PASS\r\n\0");
    }
    if size() == SIZE {
        say!(b"STORAGE NEW LumaFS06 encrypted=on disk=256MiB\r\n\0");
    } else {
        say!(b"STORAGE NEW LumaFS07 encrypted=on disk=512MiB\r\n\0");
    }
    true
}
pub fn mount(dev: u64, template: u64) -> bool {
    copy(KEY, CONTROL + 8, 48);
    clear(CONTROL + 8, 48);
    set(SEQ, 1);
    set(EXTENDED, 0);
    if !private_fits()
        || zeros(KEY, 32)
        || zeros(RANDOM, 16)
        || get(CONTROL + 56) > 1
        || !storage::io(dev, IN, 0, SECTOR, HEADER)
    {
        return false;
    }
    let blank = zeros(HEADER, SECTOR);
    if login::terminal_setup() && !blank {
        return false;
    }
    if login::active() {
        if blank as u64 != login::creating() as u64 {
            return false;
        }
        // The graphical launcher sent salt + fresh randomness instead of
        // a key. Only the guest handles keyboard input and derives KEY.
        login::begin(KEY);
        clear(KEY, 32);
    }
    if blank {
        if login::active() {
            login::create(KEY);
        }
        if !initialize(dev, template) {
            return false;
        }
        lumadb::empty();
        if login::active() {
            login::accepted();
        }
        return true;
    }
    // Only an explicitly enlarged working image may use an older header
    // on a large device. Keep the original until the operation succeeds.
    let growing = get(CONTROL + 88) == 1 && size() != SIZE;
    let expected = if size() == SIZE || growing {
        MAGIC
    } else {
        LARGE_MAGIC
    };
    if importing()
        || get(HEADER) != expected
        || get(HEADER + 8) > 1
        || (get(TAIL) != 0 && get(TAIL) != EXTRA)
        || !transfer(dev, IN)
    {
        return false;
    }
    loop {
        if login::active() {
            login::attempt(KEY, false);
        }
        copy(PLAIN, CIPHER, meta_len());
        if crypto::open(
            KEY,
            HEADER + 16,
            HEADER,
            496,
            PLAIN,
            meta_len(),
            HEADER + 496,
        ) {
            break;
        }
        if !login::active() {
            return false;
        }
        clear(KEY, 32);
        login::denied();
    }
    set(EXTENDED, get(TAIL));
    if growing {
        if get(EXTENDED) == EXTRA {
            copy(PLAIN + META07, PLAIN + META06, EXTRA);
        }
        // The extra block entries occupy the old private region. Relocate
        // the authenticated bytes before zeroing all newly allocated space.
        let keep = MAP + ((SIZE - DATA) >> 16) * 64;
        copy(
            PRIVATE07 - SCRIPT_BYTES,
            PRIVATE06 - SCRIPT_BYTES,
            SCRIPT_BYTES + PRIVATE_BYTES,
        );
        clear(keep, PRIVATE07 - SCRIPT_BYTES - keep);
        clear(
            PRIVATE07 + PRIVATE_BYTES,
            PLAIN + META07 - PRIVATE07 - PRIVATE_BYTES,
        );
    }
    // Accidental reuse of a session value must never trigger fresh
    // encryption with the counter state from the previous boot.
    if equal(RANDOM, HEADER + 16, 16) {
        return false;
    }
    // Validate AEAD before parsing any lengths, names or references.
    copy(CACHE + INDEX, PLAIN + INDEX - NOTE, PREFIX - INDEX);
    if !lumafs::prepare_disk(template, PLAIN, false)
        || !lumafs::restore()
        || !equal(CACHE + NOTE, PLAIN, PREFIX - NOTE)
        || !blocks::index()
    {
        return false;
    }
    // LumaDB has a separate commit point. Invalid log contents disable
    // only the database. A transport failure still stops the whole device.
    if !lumadb::mount(dev) {
        return false;
    }
    // The launcher stages an upgrade in a private copy. Authorize its
    // publication only after both the filesystem and the log verified.
    if expanded() && (growing || get(CONTROL + 104) == 1) {
        if !lumadb::mounted() || (growing && !commit(dev)) {
            return false;
        }
    }
    if login::active() {
        let record = script_slot(0);
        if zeros(record, SCRIPT_RECORD) {
            // First graphical sign-in to a pre-account volume. The existing
            // passphrase was already verified by the authenticated mount.
            login::choose_name();
            if !unchanged(dev) {
                return false;
            }
            save_account();
            if !commit(dev) {
                return false;
            }
        } else if get(record) != ACCOUNT || !login::load_name(record + 8) {
            return false;
        }
        login::accepted();
    }
    if size() == SIZE {
        say!(b"STORAGE OPEN LumaFS06 encrypted=on disk=256MiB\r\n\0");
    } else {
        say!(b"STORAGE OPEN LumaFS07 encrypted=on disk=512MiB\r\n\0");
    }
    true
}

#[path = "vault/credential.rs"]
mod credential;
#[path = "vault/passkeys.rs"]
pub(crate) mod passkeys;
pub(crate) use self::credential::webauthn_key;

#[path = "vault/blocks.rs"]
mod blocks;
#[path = "vault/lumadb.rs"]
pub(crate) mod lumadb;
pub use self::blocks::{available, blocks_for, erase, load, patch, store};

pub fn lifetime(id: u64) -> u64 {
    if id == 0 || id >= 256 || !lumafs::encrypted() {
        return 0;
    }
    get(private_base() + id * 8)
}

// Called only inside the removal transaction. Reusing the same name and
// ID must never rebind an old assistant task to a different directory.
pub fn retire(id: u64) -> bool {
    if id == 0 || id >= 256 || !lumafs::encrypted() {
        return false;
    }
    let slot = private_base() + id * 8;
    let current = get(slot);
    if current == MAX {
        return false;
    }
    clear(script_slot(id), SCRIPT_RECORD);
    if get(EXTENDED) == EXTRA {
        clear(snapshot(id), SNAPSHOT);
    }
    set(slot, current + 1);
    true
}

// Zero is the absence of a saved state. A nonzero payload is an opaque
// tagged scalar, never a pointer. Bind it to the node lifetime and the
// first 16 bytes of the SHA-256 digest of the saved Markdown document.
// File IDs start at 1. Slot zero moves with the encrypted records during
// upgrades and is never part of a user file or an assistant record.
const ACCOUNT: u64 = 0x3152455355414d4c;
fn save_account() {
    let record = script_slot(0);
    set(record, ACCOUNT);
    copy(record + 8, login::name(), 24);
}

pub fn session_matches(candidate: u64) -> bool {
    if !lumafs::encrypted() || !storage::online() || zeros(KEY, 32) {
        return false;
    }
    let mut diff = 0u64;
    let mut offset = 0u64;
    while offset < 32 {
        diff = diff | (get(KEY + offset) ^ get(candidate + offset));
        offset = offset + 8;
    }
    diff == 0
}

fn script_slot(id: u64) -> u64 {
    private_base() - SCRIPT_BYTES + id * SCRIPT_RECORD
}
pub fn load_script(id: u64, digest: u64) -> u64 {
    if id == 0 || id >= 256 || !lumafs::encrypted() {
        return 0;
    }
    let slot = script_slot(id);
    if get(slot + 8) != lifetime(id) || !equal(slot + 16, digest, 16) {
        return 0;
    }
    get(slot)
}
fn snapshot(id: u64) -> u64 {
    let base = if size() == SIZE { META06 } else { META07 };
    PLAIN + base + id * SNAPSHOT
}
pub fn load_snapshot(id: u64, dst: u64) -> bool {
    if get(EXTENDED) != EXTRA || id == 0 || id >= 256 || !lumafs::encrypted() {
        return false;
    }
    copy(dst, snapshot(id), SNAPSHOT);
    true
}
// Only called inside a file creation or app state transaction.
pub fn stage_script(id: u64, digest: u64, payload: u64, values: u64) {
    if id == 0 || id >= 256 {
        return;
    }
    let slot = script_slot(id);
    if values != 0 && get(EXTENDED) == 0 {
        clear(snapshot(0), EXTRA);
        set(EXTENDED, EXTRA);
    }
    if values != 0 {
        copy(snapshot(id), values, SNAPSHOT);
    } else if get(EXTENDED) != 0 {
        clear(snapshot(id), SNAPSHOT);
    }
    if payload == 0 {
        clear(slot, SCRIPT_RECORD);
    } else {
        set(slot, payload);
        set(slot + 8, lifetime(id));
        copy(slot + 16, digest, 16);
    }
}
pub fn store_script(id: u64, digest: u64, payload: u64, values: u64) -> bool {
    if id == 0 || id >= 256 || !lumafs::encrypted() || !storage::begin() {
        return false;
    }
    if (payload == 0 && get(script_slot(id)) == 0)
        || (payload != 0
            && load_script(id, digest) == payload
            && (values == 0 || (get(EXTENDED) == EXTRA && equal(snapshot(id), values, SNAPSHOT))))
    {
        return true;
    }
    stage_script(id, digest, payload, values);
    storage::commit(false)
}

// The caller supplies one complete kernel-owned page. Empty volumes return
// an all-zero page. The assistant owns the record format and validation.
pub fn load_fly(dst: u64) -> bool {
    if dst == 0 || dst > MAX - FLY_BYTES || !lumafs::encrypted() {
        return false;
    }
    copy(dst, private_base() + LIVES, FLY_BYTES);
    true
}

// LVAULT07 reserves 32 KiB after the block index for CLI identity.
// No LumaFS path refers to this part of the authenticated metadata.
const IDENTITY: u64 = PLAIN + 0x188000;
const AUTH_MAGIC: u64 = 0x31485455414d554c;
pub fn load_identity(dst: u64, cap: u64) -> u64 {
    if get(HEADER) != LARGE_MAGIC || MAP + blocks_count() * 64 > IDENTITY {
        return MAX;
    }
    if get(IDENTITY) == 0 {
        return 0;
    }
    let n = get(IDENTITY + 8);
    if get(IDENTITY) != AUTH_MAGIC || n == 0 || n > 32752 || n > cap {
        return MAX;
    }
    copy(dst, IDENTITY + 16, n);
    n
}
pub fn store_identity(p: u64, n: u64) -> bool {
    if get(HEADER) != LARGE_MAGIC || MAP + blocks_count() * 64 > IDENTITY || n > 32752 {
        return false;
    }
    if !storage::begin() {
        return false;
    }
    clear(IDENTITY, 32768);
    if n != 0 {
        set(IDENTITY, AUTH_MAGIC);
        set(IDENTITY + 8, n);
        copy(IDENTITY + 16, p, n);
    }
    storage::commit(false)
}
