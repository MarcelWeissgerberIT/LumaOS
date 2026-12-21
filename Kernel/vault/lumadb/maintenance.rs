//! CPU 0 schedules one bounded slice between input polls. Descriptors
//! 3..5 can remain in flight across normal reads, writes and flushes.
//! The old bank remains authoritative until the new chain has caught up.
use super::*;

const STATE: u64 = BASE + 0x3000;
const SCANNED: u64 = STATE + 8;
const COPIED: u64 = STATE + 16;
const CUT: u64 = STATE + 24;
const GOAL: u64 = STATE + 32;
const STEP: u64 = STATE + 40;
const PENDING: u64 = STATE + 48;
const BLOCK: u64 = STATE + 56;
const VERIFIED: u64 = STATE + 64;
const SCRUBBED: u64 = STATE + 72;
const TIMING: u64 = STATE + 0x100;
const SLICES: u64 = TIMING;
const PEAK: u64 = TIMING + 8;
const SWITCH: u64 = TIMING + 16;
const DELTA: u64 = TIMING + 24;
const RESUME: u64 = TIMING + 32;
const BACK_LAST: u64 = BASE + 0x2600;
const BACK_FENCE: u64 = BASE + 0x2800;
pub(in crate::vault::lumadb) const FROZEN: u64 = BIG_TABLE + (34 << 20);
const SLICE: u64 = 128;
const PACED: u64 = SLICE >> 2;
const CHECK_SOURCE: u64 = 1;
const COPY: u64 = 2;
const BARRIER: u64 = 3;
const READ: u64 = 4;
const VERIFY: u64 = 5;
const HANDOFF: u64 = 6;

pub fn phase() -> u64 {
    get(STATE)
}
pub(in crate::vault::lumadb) fn background_bytes(view: u64) -> u64 {
    if !busy() {
        return 0;
    }
    // Outstanding read DMA already owns pages beyond the verified prefix.
    let incoming = if get(PENDING) != 0 && get(STEP) == VERIFY {
        get(VERIFIED) + get(BLOCK)
    } else {
        0
    };
    let shadow = if phase() < 3 || get(PENDING) != 0 {
        SLICE * SECTOR
    } else {
        0
    };
    shadow + page_bytes((get(CUT) + 7) >> 3) + bank_bytes(VIEW_SIZE - view, incoming, get(SCRUBBED))
}
pub fn scanned() -> u64 {
    get(SCANNED)
}
pub fn copied() -> u64 {
    get(COPIED)
}
pub fn target() -> u64 {
    get(GOAL)
}
pub(in crate::vault::lumadb) fn busy() -> bool {
    phase() != 0
}

fn save_bit(seq: u64) {
    let at = FROZEN + ((seq - 1) >> 6) * 8;
    set(at, get(at) | (1 << ((seq - 1) & 63)));
}
fn keep(seq: u64) -> bool {
    seq > get(CUT) || get(FROZEN + ((seq - 1) >> 6) * 8) & (1 << ((seq - 1) & 63)) != 0
}

// Capture only the liveness bitmap (at most 257 KiB) and current private
// IDs. The source rows themselves are immutable. Later PUTs and DELETEs
// must be replayed in order even when they invalidate a still-uncopied key.
fn start() {
    clear(TIMING, 32);
    storage::track_io(true);
    let n = count();
    copy(FROZEN, bits(), ((n + 63) >> 6) * 8);
    let mut i = 1u64;
    while i < 256 {
        let seq = get(meta() + APP_INDEX + i * 8);
        if seq != 0 && retain(seq) {
            save_bit(seq);
        }
        i = i + 1;
    }
    i = 1;
    while i <= MAX_BATCH {
        let seq = get(meta() + FLY_INDEX + i * 8);
        if seq != 0 {
            save_bit(seq);
        }
        i = i + 1;
    }
    swap_view();
    vector::start_empty();
    swap_view();
    set(CUT, n);
    set(GOAL, n);
    set(STEP, CHECK_SOURCE);
    set(STATE, 1);
}

pub fn schedule() -> u64 {
    if !expanded() {
        return INVALID;
    }
    if pinned() != 0 {
        return PINNED;
    }
    if busy() {
        return MAINTENANCE;
    }
    start();
    OK
}

pub(super) fn automatic() {
    if !expanded() || busy() || pinned() != 0 {
        return;
    }
    let n = count();
    if n * 4 < capacity() * 3 || live() == n {
        return;
    }
    // Skip private-index inspection on a mostly live bank.
    if n < LIMIT && (n - live()) * 4 < n {
        return;
    }
    let kept = retained();
    if kept < n && (n >= LIMIT || (n - kept) * 4 >= n) {
        start();
    }
}

// A crash can strand an acknowledged tail in the emergency extent.
// Defer taking the cut until the vault is online and app lifetimes are
// readable. Ordinary boots still never schedule work solely on a read.
pub(in crate::vault::lumadb) fn resume_later() {
    set(RESUME, 1);
}

pub fn metric(i: u64) -> u64 {
    if i >= 4 {
        return 0;
    }
    let value = get(TIMING + i * 8);
    if i == 0 || i == 3 {
        return value;
    }
    let hz: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    crate::paint::div(value * 1000000, hz)
}

// A continuous command stream can otherwise advance the source once
// for every DMA step. Schedule the short final suffix between bytes,
// even if the input queue never becomes empty. No wait for completion.
pub fn service_tail() {
    if phase() == 2
        && target() > get(CUT)
        && target() - scanned() <= MAX_BATCH
        && copied() - get(VERIFIED) <= MAX_BATCH
    {
        service();
    }
}

pub(super) fn cancel() {
    // A snapshot pins the current bank immediately. Outstanding DMA is
    // drained by service() before its buffer can be reclaimed.
    if busy() {
        set(STATE, 3);
    }
}

fn submit(dev: u64, op: u64, offset: u64, bytes: u64, ptr: u64, step: u64) -> bool {
    if !storage::background(dev, op, offset, bytes, ptr) {
        return false;
    }
    set(PENDING, 1);
    set(STEP, step);
    true
}

fn write_slice(dev: u64, next: u64) -> bool {
    let mut from = scanned();
    let mut n = copied();
    let first = n + 1;
    let end = target();
    // Shorten the initial copy only. A writer racing publication must
    // still get a full-speed catch-up, including the final durability fence.
    let pace = crate::pulse_opt::pace_copy() && end == get(CUT);
    let normal = chunk(first, SLICE);
    let limit = if pace && normal > PACED {
        PACED
    } else {
        normal
    };
    let stop = from + if pace { PACED * 8 } else { SLICE * 8 };
    while from < end && from < stop && n + 1 - first < limit {
        from = from + 1;
        if keep(from) {
            n = n + 1;
            let p = SHADOW + (n - first) * SECTOR;
            // All encrypted fields are initialized, including padding.
            clear(p, CONTROL_WORD);
            copy(
                p + CONTROL_WORD,
                record(from) + CONTROL_WORD,
                PREVIOUS - CONTROL_WORD,
            );
            set(p + PREVIOUS, 0);
            set(p + SEQ_NO, n);
            if n > 1 {
                copy(p + LINK, ANCHOR + TAG, 16);
            }
            if !seal(p, ENTRY_MAGIC, address(next, n)) {
                return false;
            }
            copy(ANCHOR + TAG, p + TAG, 16);
        }
    }
    set(SCANNED, from);
    set(COPIED, n);
    if pace && from < end && (from == stop || limit < normal) {
        crate::pulse_opt::spared();
    }
    if n >= first {
        return submit(
            dev,
            OUT,
            address(next, first),
            (n + 1 - first) * SECTOR,
            SHADOW,
            COPY,
        );
    }
    if from < end {
        return true;
    }
    set(STATE, 2);
    if n == RESERVE_END {
        set(STEP, BARRIER);
        return true;
    }
    clear(BACK_FENCE, SECTOR);
    submit(dev, OUT, address(next, n + 1), SECTOR, BACK_FENCE, BARRIER)
}

// The work arena is selected only while decoding a completed DMA block.
// Nothing in this function waits for the device or calls the scheduler.
fn verify_slice(next: u64) -> bool {
    let mut seq = get(VERIFIED) + 1;
    let end = seq + get(BLOCK) - 1;
    set(meta() + LOADED, end);
    set(meta() + ALLOCATED, allocation(end));
    if end == copied() {
        copy(BACK_LAST, record(end), SECTOR);
    }
    while seq <= end {
        let p = record(seq);
        if !open(p, ENTRY_MAGIC, address(next, seq))
            || get(p + SEQ_NO) != seq
            || !linked(p, seq - 1)
            || !publish(seq)
        {
            return false;
        }
        seq = seq + 1;
    }
    if end == copied() && !equal(ANCHOR + TAG, record(end) + TAG, 16) {
        return false;
    }
    vector::prepare();
    set(VERIFIED, end);
    set(STEP, READ);
    true
}

fn handoff(dev: u64, next: u64) -> bool {
    let n = copied();
    if n < RESERVE_END && !zeros(BACK_FENCE, SECTOR) {
        return false;
    }
    if scanned() != count() {
        // Only replay the new suffix. A foreground transaction appends
        // all of its entries before we can observe the updated count.
        set(GOAL, count());
        set(STEP, COPY);
        return true;
    }
    // Constant-size publication. No record scan, allocation, hash resize,
    // vector rebuild or bulk clearing in this critical section.
    if !current(dev)
        || (n != 0 && !same_sector(dev, address(next, n), BACK_LAST))
        || !commit(dev, n, BACK_LAST, next, 0)
    {
        return false;
    }
    copy(LAST, BACK_LAST, SECTOR);
    set(DELTA, scanned() - get(CUT));
    swap_view();
    set(RECOVERED, 0);
    set(STATE, 3);
    true
}

fn step(dev: u64) -> bool {
    let next = epoch() + 1;
    match get(STEP) {
        CHECK_SOURCE => {
            if !current(dev) {
                return false;
            }
            set(STEP, COPY);
            true
        }
        COPY => write_slice(dev, next),
        BARRIER => submit(dev, storage::FLUSH, 0, 0, 0, READ),
        READ => {
            let first = get(VERIFIED) + 1;
            if first <= copied() {
                let normal = chunk(
                    first,
                    if copied() + 1 - first > SLICE {
                        SLICE
                    } else {
                        copied() + 1 - first
                    },
                );
                let rows =
                    if crate::pulse_opt::pace_copy() && target() == get(CUT) && normal > PACED {
                        crate::pulse_opt::spared();
                        PACED
                    } else {
                        normal
                    };
                set(BLOCK, rows);
                let dest = BIG + (VIEW_SIZE - get(VIEW)) + (first - 1) * SECTOR;
                return submit(dev, IN, address(next, first), rows * SECTOR, dest, VERIFY);
            }
            if copied() == RESERVE_END {
                set(STEP, HANDOFF);
                return true;
            }
            submit(
                dev,
                IN,
                address(next, copied() + 1),
                SECTOR,
                BACK_FENCE,
                HANDOFF,
            )
        }
        VERIFY => {
            swap_view();
            let ok = verify_slice(next);
            swap_view();
            ok
        }
        HANDOFF => handoff(dev, next),
        _ => false,
    }
}

// Erase the retired copy (or a cancelled partial copy) without making the
// next foreground request wait for a gigabyte of old plaintext to clear.
fn scrub() -> bool {
    let bytes = get(meta() + LOADED) * SECTOR;
    let end = bytes + buckets() * 8 + ((capacity() + 63) >> 6) * 8;
    let at = get(SCRUBBED);
    if at < end {
        let mut size = if end - at < BUFFER_SIZE {
            end - at
        } else {
            BUFFER_SIZE
        };
        if at < bytes {
            if size > bytes - at {
                size = bytes - at;
            }
            clear(record(1) + at, size);
        } else {
            clear(table() + (at - bytes), size);
            ram::scrub_index(table(), at - bytes, size);
        }
        set(SCRUBBED, at + size);
        return false;
    }
    if !vector::reclaim(BUFFER_SIZE) {
        return false;
    }
    ram::reset();
    clear(meta(), INDEX_BYTES);
    true
}

// Return true while useful work or an asynchronous transfer is pending.
// The regular event loops check input again before calling us next.
pub fn service() -> bool {
    if get(RESUME) != 0 && storage::online() {
        set(RESUME, 0);
        automatic();
    }
    if !busy() {
        return false;
    }
    let dev = storage::device();
    if dev == 0 {
        return false;
    }
    if get(PENDING) != 0 {
        let result = storage::poll_background(dev);
        if result == 0 {
            return true;
        }
        if result != 1 {
            storage::abort();
            return false;
        }
        set(PENDING, 0);
    }
    let start = counter();
    let prior = phase();
    if prior == 3 {
        swap_view();
        let done = scrub();
        swap_view();
        if done {
            storage::track_io(false);
            clear(FROZEN, ((get(CUT) + 63) >> 6) * 8);
            clear(BACK_LAST, SECTOR);
            clear(ANCHOR, SECTOR);
            clear(STATE, 128);
            automatic();
        }
    } else if !step(dev) {
        storage::abort();
        return false;
    }
    let elapsed = counter() - start;
    if prior == 2 && phase() == 3 {
        set(SWITCH, elapsed);
    }
    if elapsed > get(PEAK) {
        set(PEAK, elapsed);
    }
    set(SLICES, get(SLICES) + 1);
    busy()
}
