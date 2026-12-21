//! LumaDB. CPU 0 serializes writes to a private, bounded log. The hash
//! table stores record numbers and fingerprints. Replay and writes use the same
//! publication path, including tombstones and per-key history links.
use super::*;
#[cfg(db_bench)]
#[path = "lumadb/fixture.rs"]
mod fixture;
#[path = "lumadb/log.rs"]
mod log;
#[path = "lumadb/ram.rs"]
mod ram;
#[path = "lumadb/vector.rs"]
pub(crate) mod vector;
#[cfg(db_bench)]
pub use self::fixture::{fill, speed};

pub const OK: u64 = 0;
pub const OFFLINE: u64 = 1;
pub const DAMAGED: u64 = 2;
pub const IO: u64 = 3;
pub const BAD_KEY: u64 = 4;
pub const BAD_VALUE: u64 = 5;
pub const NOT_FOUND: u64 = 6;
pub const FULL: u64 = 7;
pub const BUSY: u64 = 8;
pub const INVALID: u64 = 9;
pub const PINNED: u64 = 10;
pub const NO_SNAPSHOT: u64 = 11;
pub const STAGED: u64 = 12;
pub const MAINTENANCE: u64 = 13;
pub use self::log::{copied, metric, phase, scanned, schedule, target};

// A console request or desktop event may own the current foreground
// scope. Never charge maintenance transfers to the interrupted client.
pub fn service() -> bool {
    let previous = crate::pulse_resources::enter(0);
    let result = log::service();
    crate::pulse_resources::leave(previous);
    result
}
pub fn service_tail() {
    let previous = crate::pulse_resources::enter(0);
    log::service_tail();
    crate::pulse_resources::leave(previous);
}

const PUT: u64 = 1;
const DELETE: u64 = 2;
const APP: u64 = 3;
const FLY: u64 = 4;
const FLY_INDEX: u64 = 0x100;
const FLY_BATCH: u64 = BASE + 0x6000;
const FLY_COUNT: u64 = BASE + 80;
const FLY_ACTIVE: u64 = BASE + 88;
const APP_INDEX: u64 = 0x800;
const APP_BYTES: u64 = 392;
const PAYLOAD: u64 = KEY_AT + 16;
// Preserve the two original extents. Additional sectors are allocated
// in geometric steps in a sparse region beyond the filesystem.
const SMALL: u64 = 2032;
const LIMIT: u64 = 1 << 21;
// The two original extents add 2032 physical slots beyond the logical
// quota. Reserve these for acknowledged writes while a bank is draining.
const RESERVE_END: u64 = LIMIT + SMALL;
const ALLOCATED: u64 = 16;
const LOADED: u64 = 24;
const BIG: u64 = crate::mmu::DB_WINDOW;
// Keep the spare slots contiguous with the primary record buffer.
const BIG_TABLE: u64 = BIG + (1025 << 20);
const BIG_BITS: u64 = BIG_TABLE + (32 << 20);
const VIEW: u64 = BASE + 112;
const RECORD_BASE: u64 = BASE + 120;
const VIEW_SIZE: u64 = 2 << 30;
const INDEX_A: u64 = BASE + 0xa000;
const INDEX_BYTES: u64 = 0x1000;
// CPU 0 temporarily selects the work index only inside one bounded step.
// No callbacks, disk waits or command handling while the view is swapped.
fn meta() -> u64 {
    INDEX_A + (get(VIEW) >> 19)
}
pub(crate) fn arena() -> u64 {
    BIG + get(VIEW)
}
fn swap_view() {
    set(VIEW, VIEW_SIZE - get(VIEW));
    set(RECORD_BASE, arena());
}
const SEQ_MASK: u64 = (1 << 22) - 1;
const BUCKETS: u64 = 8192;
const BASE: u64 = 0xce80_0000;
const CURRENT: u64 = BASE + 0x400;
const STATUS: u64 = BASE;
const COUNT: u64 = 0;
const LIVE: u64 = 8;
const RECOVERED: u64 = BASE + 24;
const TABLE: u64 = BASE + 0x10000;
const CACHE_DB: u64 = TABLE + BUCKETS * 8;
const END: u64 = CACHE_DB + SMALL * SECTOR;
const MAX_BATCH: u64 = 16;
const ACTIVE: u64 = BASE + 64;
const LENGTH: u64 = BASE + 72;
const BATCH: u64 = BASE + 0x8000;
// Offsets in one plaintext sector. The final padding word is repurposed
// in RAM after verification. Never write a history pointer to disk.
const CONTROL_WORD: u64 = 64;
const KEY_AT: u64 = 80;
const VALUE_AT: u64 = KEY_AT + 32;
const PREVIOUS: u64 = 488;

pub fn mounted() -> bool {
    get(STATUS) == OK
}

// Each bank has an independent checked/read-ahead prefix. Publication
// swaps VIEW, so readers must not toggle it to inspect the other bank.
fn bank_bytes(view: u64, pending: u64, scrubbed: u64) -> u64 {
    let index = INDEX_A + (view >> 19);
    let sectors = get(index + LOADED);
    let rows = if sectors > pending { sectors } else { pending };
    let bytes = rows * SECTOR;
    let retired = if scrubbed > bytes { bytes } else { scrubbed };
    let log_bytes = page_bytes(bytes) - (retired & 0xffff_ffff_ffff_f000);
    INDEX_BYTES + log_bytes + ram::bytes(view) + vector::ram_bytes(view)
}

pub fn ram_bytes() -> u64 {
    if !lumafs::encrypted() || !mounted() {
        return 0;
    }
    let view = get(VIEW);
    // Control, sealed heads, fence, maintenance, page maps, vector scratch.
    let fixed = 6 * 4096 + page_bytes(get(LENGTH) * SECTOR) + page_bytes(get(FLY_COUNT) * SECTOR);
    fixed + bank_bytes(view, 0, 0) + vector::directory_bytes() + log::background_bytes(view)
}
fn physical_max() -> u64 {
    if expanded() {
        RESERVE_END
    } else {
        SMALL
    }
}
pub fn maximum() -> u64 {
    if expanded() {
        LIMIT
    } else {
        SMALL
    }
}
pub fn full() -> bool {
    !log::room(1)
}
pub fn capacity() -> u64 {
    let n = get(meta() + ALLOCATED);
    if n == 0 {
        SMALL
    } else {
        n
    }
}
// Reserve the final hash address range up front on expanded media. The
// guest touches pages on demand. No table rehash on the foreground path.
fn table() -> u64 {
    if expanded() {
        BIG_TABLE + get(VIEW)
    } else {
        TABLE
    }
}
fn buckets() -> u64 {
    if expanded() {
        LIMIT * 2
    } else {
        BUCKETS
    }
}
fn bits() -> u64 {
    if expanded() {
        BIG_BITS + get(VIEW)
    } else {
        CURRENT
    }
}
fn reset_index() {
    vector::invalidate();
    if count() != 0 || get(meta() + LOADED) != 0 {
        clear(table(), buckets() * 8);
        clear(bits(), ((capacity() + 63) >> 6) * 8);
        clear(record(1), get(meta() + LOADED) * SECTOR);
    }
    ram::reset();
    clear(meta(), INDEX_BYTES);
    set(RECOVERED, 0);
}
pub(super) fn wipe() {
    reset_index();
    if expanded() {
        swap_view();
        reset_index();
        clear(log::FROZEN, ((RESERVE_END + 63) >> 6) * 8);
    }
    clear(BASE, END - BASE + SMALL * SECTOR);
    set(RECORD_BASE, if expanded() { BIG } else { CACHE_DB });
    set(STATUS, OFFLINE);
}
pub(super) fn empty() {
    wipe();
    set(STATUS, OK);
}
fn damage() {
    wipe();
    set(STATUS, DAMAGED);
}
pub(super) fn mount(dev: u64) -> bool {
    empty();
    let result = log::replay(dev);
    if result == DAMAGED {
        damage();
    } else if result == OK && count() > LIMIT && snapshot() == 0 {
        log::resume_later();
    }
    result == OK || result == DAMAGED
}
pub fn status() -> u64 {
    if !lumafs::encrypted() {
        OFFLINE
    } else {
        get(STATUS)
    }
}
pub fn count() -> u64 {
    get(meta() + COUNT)
}
pub fn live() -> u64 {
    get(meta() + LIVE)
}
pub fn recovered() -> bool {
    get(RECOVERED) != 0
}
pub(crate) fn worker(cpu: u64) {
    log::worker(cpu);
}
pub fn cores() -> u64 {
    get(log::WORKERS)
}
pub fn replay_us() -> u64 {
    let hz = get(log::HZ);
    if hz == 0 {
        return 0;
    }
    crate::paint::div(get(log::TICKS) * 1000000, hz)
}
fn record(seq: u64) -> u64 {
    get(RECORD_BASE) + (seq - 1) * SECTOR
}
pub fn previous(seq: u64) -> u64 {
    get(record(seq) + PREVIOUS)
}
pub fn key(seq: u64) -> u64 {
    record(seq) + KEY_AT
}
pub fn key_len(seq: u64) -> u64 {
    (get(record(seq) + CONTROL_WORD) >> 8) & 255
}
pub fn value(seq: u64) -> u64 {
    record(seq) + VALUE_AT
}
pub fn value_len(seq: u64) -> u64 {
    (get(record(seq) + CONTROL_WORD) >> 16) & 65535
}
pub fn deleted(seq: u64) -> bool {
    get(record(seq) + CONTROL_WORD) & 255 == DELETE
}
pub fn public(seq: u64) -> bool {
    let op = get(record(seq) + CONTROL_WORD) & 255;
    op == PUT || op == DELETE
}

// Only the kernel supplies file IDs, lifetimes and source fingerprints.
// The lifetime may change between appending a record and the next boot.
// Keep those records verifiable, but never serve them to a reused ID.
pub fn app_read(id: u64, digest: u64, dst: u64) -> u64 {
    if id == 0 || id >= 256 || status() != OK {
        return 3;
    }
    let seq = get(meta() + APP_INDEX + id * 8);
    if seq == 0 || get(record(seq) + 72) != lifetime(id) {
        return 0;
    }
    if value_len(seq) == 0 || !equal(key(seq), digest, 16) {
        return 2;
    }
    copy(dst, record(seq) + PAYLOAD, APP_BYTES);
    1
}

pub fn app_write(id: u64, digest: u64, src: u64) -> bool {
    if id == 0 || id >= 256 || status() != OK {
        return false;
    }
    let p = log::STAGE_DB;
    let n = if src == 0 { 0 } else { APP_BYTES };
    clear(p, SECTOR);
    set(p + CONTROL_WORD, APP | (16 << 8) | (n << 16) | (id << 32));
    set(p + 72, lifetime(id));
    copy(p + KEY_AT, digest, 16);
    if n != 0 {
        copy(p + PAYLOAD, src, n);
    }
    log::append(p, 1) == OK
}

pub fn valid_key(p: u64, n: u64) -> bool {
    if n == 0 || n > 32 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = unsafe { byte(p + i) };
        if !((c >= 48 && c <= 57)
            || (c >= 65 && c <= 90)
            || (c >= 97 && c <= 122)
            || c == 45
            || c == 46
            || c == 95)
        {
            return false;
        }
        i = i + 1;
    }
    true
}
fn valid_value(p: u64, n: u64) -> bool {
    if n == 0 || n > 96 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = unsafe { byte(p + i) };
        if c < 32 || c > 126 {
            return false;
        }
        i = i + 1;
    }
    true
}

fn matches(seq: u64, k: u64, n: u64) -> bool {
    let p = record(seq);
    if (get(p + CONTROL_WORD) >> 8) & 255 != n {
        return false;
    }
    let mut i = 0u64;
    // Both ranges are normal kernel RAM. AArch64 permits unaligned
    // integer loads here. Never read beyond the actual key.
    if n >= 8 {
        while i + 8 < n {
            if get(p + KEY_AT + i) != get(k + i) {
                return false;
            }
            i = i + 8;
        }
        // The last word may overlap the previous one.
        return get(p + KEY_AT + n - 8) == get(k + n - 8);
    }
    while i < n {
        if unsafe { byte(p + KEY_AT + i) != byte(k + i) } {
            return false;
        }
        i = i + 1;
    }
    true
}

// Store 42 low bits of FNV-1a alongside each 22-bit sequence number.
// Most collisions need no record access. A hit still compares every byte.
fn hash(k: u64, n: u64) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut i = 0u64;
    // Consume a whole little-endian word from normal RAM at a time.
    while i + 8 <= n {
        let word = get(k + i);
        h = (h ^ (word & 255)) * 0x100000001b3;
        h = (h ^ ((word >> 8) & 255)) * 0x100000001b3;
        h = (h ^ ((word >> 16) & 255)) * 0x100000001b3;
        h = (h ^ ((word >> 24) & 255)) * 0x100000001b3;
        h = (h ^ ((word >> 32) & 255)) * 0x100000001b3;
        h = (h ^ ((word >> 40) & 255)) * 0x100000001b3;
        h = (h ^ ((word >> 48) & 255)) * 0x100000001b3;
        h = (h ^ (word >> 56)) * 0x100000001b3;
        i = i + 8;
    }
    while i < n {
        h = (h ^ unsafe { byte(k + i) }) * 0x100000001b3;
        i = i + 1;
    }
    h << 22
}
fn bucket(k: u64, n: u64, fingerprint: u64) -> u64 {
    let h = fingerprint >> 22;
    let mut probe = 0u64;
    let base = table();
    let mask = buckets() - 1;
    let limit = count();
    while probe <= limit {
        let slot = base + ((h + probe) & mask) * 8;
        let entry = get(slot);
        if entry == 0 || ((entry >> 22) == h && matches(entry & SEQ_MASK, k, n)) {
            return slot;
        }
        probe = probe + 1;
    }
    0
}
pub fn latest(k: u64, n: u64) -> u64 {
    if status() != OK || n == 0 || n > 32 {
        return 0;
    }
    let at = bucket(k, n, hash(k, n));
    if at == 0 {
        0
    } else {
        get(at) & SEQ_MASK
    }
}

fn publish(seq: u64) -> bool {
    let p = record(seq);
    let control = get(p + CONTROL_WORD);
    let len = (control >> 8) & 255;
    let bytes = (control >> 16) & 65535;
    let op = control & 255;
    let id = control >> 32;
    if op == FLY {
        if id == 0 || id > MAX_BATCH || len != 0 || bytes == 0 || bytes > 384 || get(p + 72) != 0 {
            return false;
        }
        set(meta() + FLY_INDEX + id * 8, seq);
        set(meta() + COUNT, seq);
        return true;
    }
    if op == APP {
        if id == 0 || id >= 256 || len != 16 || (bytes != 0 && bytes != APP_BYTES) {
            return false;
        }
        set(meta() + APP_INDEX + id * 8, seq);
        set(meta() + COUNT, seq);
        return true;
    }
    if !valid_key(p + KEY_AT, len)
        || id != 0
        || get(p + 72) != 0
        || (op == PUT && !valid_value(p + VALUE_AT, bytes))
        || (op == DELETE && bytes != 0)
        || (op != PUT && op != DELETE)
    {
        return false;
    }
    let fingerprint = hash(p + KEY_AT, len);
    let at = bucket(p + KEY_AT, len, fingerprint);
    if at == 0 {
        return false;
    }
    let prior = get(at) & SEQ_MASK;
    let existed = prior != 0 && !deleted(prior);
    if op == DELETE {
        if !existed {
            return false;
        }
        set(meta() + LIVE, live() - 1);
    } else if !existed {
        set(meta() + LIVE, live() + 1);
    }
    if existed {
        mark(prior, false);
    }
    if op == PUT {
        mark(seq, true);
    }
    set(p + PREVIOUS, prior);
    if prior == 0 {
        ram::index(at);
    }
    set(at, fingerprint | seq);
    set(meta() + COUNT, seq);
    true
}

fn retain(seq: u64) -> bool {
    let control = get(record(seq) + CONTROL_WORD);
    if control & 255 == FLY {
        return get(meta() + FLY_INDEX + (control >> 32) * 8) == seq;
    }
    if control & 255 == APP {
        let id = control >> 32;
        return get(meta() + APP_INDEX + id * 8) == seq && get(record(seq) + 72) == lifetime(id);
    }
    visible(seq)
}
// A one-bit-per-record bitmap makes list, search and compaction linear in the
// log length even for colliding keys. Only public puts can set a bit.
fn mark(seq: u64, live: bool) {
    let p = bits() + ((seq - 1) >> 6) * 8;
    // The small bitmap is part of the shared control page.
    if live && p >= BIG {
        ram::index(p);
    }
    let mask = 1u64 << ((seq - 1) & 63);
    set(
        p,
        if live {
            get(p) | mask
        } else {
            get(p) & (mask ^ MAX)
        },
    );
}
pub fn visible(seq: u64) -> bool {
    let p = bits() + ((seq - 1) >> 6) * 8;
    get(p) & (1u64 << ((seq - 1) & 63)) != 0
}
pub fn epoch() -> u64 {
    log::epoch()
}
pub fn snapshot() -> u64 {
    log::pinned()
}
pub fn at(k: u64, n: u64) -> u64 {
    let mut seq = latest(k, n);
    let marker = snapshot();
    if marker == 0 {
        return 0;
    }
    while seq >= marker {
        seq = previous(seq);
    }
    seq
}
pub fn active() -> bool {
    get(ACTIVE) != 0
}
pub fn rollback() {
    clear(BATCH, MAX_BATCH * SECTOR);
    set(ACTIVE, 0);
    set(LENGTH, 0);
}
pub fn begin() -> u64 {
    if status() != OK {
        return status();
    }
    if active() {
        return BUSY;
    }
    set(ACTIVE, 1);
    OK
}
pub fn commit() -> u64 {
    if status() != OK {
        return status();
    }
    if !active() || get(LENGTH) == 0 {
        return INVALID;
    }
    let result = log::append(BATCH, get(LENGTH));
    rollback();
    result
}
pub fn pin(keep: bool) -> u64 {
    if status() != OK {
        return status();
    }
    if active() {
        return BUSY;
    }
    if keep && snapshot() != 0 {
        return PINNED;
    }
    if !keep && snapshot() == 0 {
        return NO_SNAPSHOT;
    }
    log::pin(if keep { count() + 1 } else { 0 })
}
pub fn compact(k: u64, n: u64) -> u64 {
    if status() != OK {
        return status();
    }
    if active() {
        return BUSY;
    }
    if snapshot() != 0 {
        return PINNED;
    }
    // An explicit removal during a bank switch can free space even if
    // every physical slot contains a live key and no tombstone fits.
    let mut drop = 0u64;
    if n != 0 {
        if !valid_key(k, n) {
            return BAD_KEY;
        }
        drop = latest(k, n);
        if drop == 0 || deleted(drop) {
            return NOT_FOUND;
        }
    }
    if log::busy() {
        return MAINTENANCE;
    }
    log::compact(drop)
}
fn staged_key(k: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < get(LENGTH) {
        let p = BATCH + i * SECTOR;
        if (get(p + CONTROL_WORD) >> 8) & 255 == n {
            let mut j = 0u64;
            while j < n && unsafe { byte(k + j) == byte(p + KEY_AT + j) } {
                j = j + 1;
            }
            if j == n {
                return true;
            }
        }
        i = i + 1;
    }
    false
}

fn change(op: u64, k: u64, n: u64, v: u64, len: u64) -> u64 {
    if status() != OK {
        return status();
    }
    if !valid_key(k, n) {
        return BAD_KEY;
    }
    if op == PUT && !valid_value(v, len) {
        return BAD_VALUE;
    }
    if op == DELETE {
        let seq = latest(k, n);
        if seq == 0 || deleted(seq) {
            return NOT_FOUND;
        }
    }
    if count() + get(LENGTH) >= (if expanded() { LIMIT } else { SMALL })
        && (!expanded() || snapshot() != 0)
    {
        return FULL;
    }
    if active() && (get(LENGTH) >= MAX_BATCH || staged_key(k, n)) {
        return INVALID;
    }
    let p = if active() {
        BATCH + get(LENGTH) * SECTOR
    } else {
        log::STAGE_DB
    };
    clear(p, SECTOR);
    set(p + CONTROL_WORD, op | (n << 8) | (len << 16));
    copy(p + KEY_AT, k, n);
    if len != 0 {
        copy(p + VALUE_AT, v, len);
    }
    if active() {
        set(LENGTH, get(LENGTH) + 1);
        return STAGED;
    }
    log::append(p, 1)
}
pub fn put(k: u64, n: u64, v: u64, len: u64) -> u64 {
    change(PUT, k, n, v, len)
}
pub fn delete(k: u64, n: u64) -> u64 {
    change(DELETE, k, n, 0, 0)
}

// Private assistant transactions never alias the console batch.
pub fn fly_present() -> bool {
    status() == OK && !zeros(meta() + FLY_INDEX + 8, MAX_BATCH * 8)
}
pub fn fly_read(slot: u64, dst: u64) -> u64 {
    if status() != OK || slot == 0 || slot > MAX_BATCH {
        return 4096;
    }
    let seq = get(meta() + FLY_INDEX + slot * 8);
    if seq == 0 {
        return 0;
    }
    let n = value_len(seq);
    copy(dst, record(seq) + PAYLOAD, n);
    n
}
pub fn fly_abort() {
    clear(FLY_BATCH, MAX_BATCH * SECTOR);
    set(FLY_COUNT, 0);
    set(FLY_ACTIVE, 0);
}
pub fn fly_begin() -> bool {
    if status() != OK || get(FLY_ACTIVE) != 0 {
        return false;
    }
    set(FLY_ACTIVE, 1);
    true
}
pub fn fly_stage(slot: u64, src: u64, n: u64) -> bool {
    let len = get(FLY_COUNT);
    if status() != OK
        || get(FLY_ACTIVE) == 0
        || len >= MAX_BATCH
        || slot == 0
        || slot > MAX_BATCH
        || n == 0
        || n > 384
    {
        return false;
    }
    let mut i = 0u64;
    while i < len {
        if get(FLY_BATCH + i * SECTOR + CONTROL_WORD) >> 32 == slot {
            return false;
        }
        i = i + 1;
    }
    let p = FLY_BATCH + len * SECTOR;
    clear(p, SECTOR);
    set(p + CONTROL_WORD, FLY | (n << 16) | (slot << 32));
    copy(p + PAYLOAD, src, n);
    set(FLY_COUNT, len + 1);
    true
}
pub fn fly_commit() -> bool {
    let ok = status() == OK
        && get(FLY_ACTIVE) != 0
        && get(FLY_COUNT) > 0
        && log::append(FLY_BATCH, get(FLY_COUNT)) == OK;
    fly_abort();
    ok
}
