//! Disk protocol: a batch of data sectors followed by two independently
//! sealed high-water marks. Keep the last good head until the other copy
//! has been flushed and read back. Replay never writes to the device.
use super::*;

const HEAD_A: u64 = 0x1000;
const HEAD_B: u64 = 0x2000;
const START: u64 = 0x3000;
const ENTRY_MAGIC: u64 = 0x313043455242444c; // LDBREC01
const HEAD_MAGIC: u64 = 0x313052444842444c; // LDBHDR01
const SEQ_NO: u64 = 40;
const LINK: u64 = 48;
const TAG: u64 = 496;
const FIRST_HEAD: u64 = BASE + 32;
const RAW_A: u64 = BASE + 0x1000;
const RAW_B: u64 = RAW_A + SECTOR;
const LAST: u64 = RAW_B + SECTOR;
const A: u64 = LAST + SECTOR;
const B: u64 = A + SECTOR;
const CHECK: u64 = B + SECTOR;
const NEW_HEAD: u64 = CHECK + SECTOR;
pub(super) const STAGE_DB: u64 = NEW_HEAD + SECTOR;

fn seal(p: u64, magic: u64, offset: u64) -> bool {
    set(p, magic);
    set(p + 8, offset);
    nonce(p + 16) && crypto::seal(KEY, p + 16, p, 16, p + SEQ_NO, TAG - SEQ_NO, p + TAG)
}
fn open(p: u64, magic: u64, offset: u64) -> bool {
    get(p) == magic
        && get(p + 8) == offset
        && crypto::open(KEY, p + 16, p, 16, p + SEQ_NO, TAG - SEQ_NO, p + TAG)
}
// Heads from 0.1 used zero for serial, epoch and snapshot. Its serial
// equals the physical record count. New generations increment serial even
// for metadata-only changes. Epoch counts successful bank swaps.
const OTHER: u64 = 0x102000;
const SERIAL: u64 = BASE + 40;
const EPOCH: u64 = BASE + 48;
const PIN: u64 = BASE + 56;
const SHADOW: u64 = END;
const WIDTH: u64 = SMALL * SECTOR;
const GIB: u64 = 1 << 30;
const BULK: u64 = 4096;
const ANCHOR: u64 = BASE + 0x2000;
const FENCE: u64 = BASE + 0x2200;
const INVALID: u64 = MAX;

pub(super) fn pinned() -> u64 {
    get(PIN)
}
pub(super) fn epoch() -> u64 {
    get(EPOCH)
}
fn bank(epoch: u64) -> u64 {
    if epoch & 1 == 0 {
        START
    } else {
        OTHER
    }
}
// The first 2032 sectors of both banks never move. Extra sectors
// are charged to the corresponding sparse extent, never to file blocks.
fn address(generation: u64, seq: u64) -> u64 {
    if seq <= SMALL {
        bank(generation) + (seq - 1) * SECTOR
    } else {
        (512 << 20) + (generation & 1) * GIB + (seq - SMALL - 1) * SECTOR
    }
}
fn offset(seq: u64) -> u64 {
    address(epoch(), seq)
}
fn allocation(n: u64) -> u64 {
    if n <= SMALL {
        return SMALL;
    }
    let mut cap = 4096u64;
    while cap < n {
        cap = cap << 1;
    }
    cap
}
// Do not let a single request straddle the filesystem metadata gap.
fn chunk(seq: u64, remaining: u64) -> u64 {
    let n = if remaining > (BUFFER_SIZE >> 9) {
        BUFFER_SIZE >> 9
    } else {
        remaining
    };
    if seq <= SMALL && n > SMALL + 1 - seq {
        SMALL + 1 - seq
    } else {
        n
    }
}

fn decode_head(p: u64, raw: u64, offset: u64) -> u64 {
    copy(p, raw, SECTOR);
    if !open(p, HEAD_MAGIC, offset) {
        return 0;
    }
    let n = get(p + SEQ_NO);
    let serial = get(p + 64);
    let extent = get(p + 88);
    if n > maximum() || get(p + 80) > n + 1 || !zeros(p + 96, TAG - 96) {
        return INVALID;
    }
    if (extent == 0 && n > SMALL)
        || (extent != 0 && (!expanded() || serial == 0 || extent != allocation(n)))
    {
        return INVALID;
    }
    if serial == 0 {
        if n == 0 || get(p + 72) != 0 || get(p + 80) != 0 {
            return INVALID;
        }
        return n;
    }
    let minimum = if extent == 0 {
        (n + MAX_BATCH - 1) >> 4
    } else {
        (n + BULK - 1) >> 12
    };
    if get(p + 72) > serial || serial < minimum {
        return INVALID;
    }
    serial
}
fn linked(p: u64, seq: u64) -> bool {
    if seq == 0 {
        zeros(p + LINK, 16)
    } else {
        equal(p + LINK, record(seq) + TAG, 16)
    }
}

// Statistics describe the most recent successful replay. Time only
// record verification and ordered index construction, excluding disk I/O.
pub(super) const WORKERS: u64 = BASE + 0x100;
pub(super) const TICKS: u64 = BASE + 0x108;
pub(super) const HZ: u64 = BASE + 0x110;
const JOBS: u64 = BASE + 0x200;
const STRIDE: u64 = 128;

pub(super) fn counter() -> u64 {
    let ticks: u64;
    unsafe {
        asm!("dsb ish", "isb", "mrs {}, cntpct_el0", "isb",
             out(reg) ticks, options(nostack, preserves_flags));
    }
    ticks
}

#[cfg(db_serial)]
fn workers(_n: u64) -> u64 {
    1
}
#[cfg(not(db_serial))]
fn workers(n: u64) -> u64 {
    if n < 32 {
        1
    } else {
        4
    }
}

// Each worker verifies one contiguous range (begin, end]. Opening a
// sector writes only its own bytes 40..496. The preceding authentication
// tag at 496..512 stays immutable even across a range boundary.
pub(super) fn worker(cpu: u64) {
    if cpu >= 4 {
        return;
    }
    let job = JOBS + cpu * STRIDE;
    let begin = get(job);
    let end = get(job + 8);
    if begin > end || end > capacity() {
        return;
    }
    let mut seq = begin + 1;
    while seq <= end {
        let p = record(seq);
        if !open(p, ENTRY_MAGIC, offset(seq)) || get(p + SEQ_NO) != seq || !linked(p, seq - 1) {
            return;
        }
        seq = seq + 1;
    }
    set(job + 16, 1);
}

fn rebuild(chosen: u64, n: u64) -> bool {
    let count = workers(n);
    let start = counter();
    let mut cpu = 0u64;
    while cpu < count {
        let job = JOBS + cpu * STRIDE;
        set(job, (n * cpu) >> 2);
        set(job + 8, if count == 1 { n } else { (n * (cpu + 1)) >> 2 });
        set(job + 16, 0);
        cpu = cpu + 1;
    }
    if count == 4 {
        crate::smp::replay();
    } else {
        worker(0);
    }
    cpu = 0;
    while cpu < count {
        if get(JOBS + cpu * STRIDE + 16) != 1 {
            return false;
        }
        cpu = cpu + 1;
    }
    if !linked(chosen, n) {
        return false;
    }

    // Only CPU 0 mutates indexes, preserving history and deletion order.
    let mut seq = 1u64;
    while seq <= n {
        if !publish(seq) {
            return false;
        }
        seq = seq + 1;
    }
    vector::prepare();
    let elapsed = counter() - start;
    let hz: u64;
    unsafe {
        asm!("mrs {}, cntfrq_el0", out(reg) hz, options(nostack, preserves_flags));
    }
    set(WORKERS, count);
    set(TICKS, elapsed);
    set(HZ, hz);
    true
}

// Keep only the committed prefix and a bounded read-ahead window in
// memory. Before reusing any destination compare it to its raw copy.
fn load_to(dev: u64, target: u64) -> bool {
    let mut i = get(LOADED);
    while i < target {
        let n = chunk(i + 1, target - i);
        set(LOADED, i + n);
        if !storage::io(dev, IN, offset(i + 1), n * SECTOR, record(i + 1)) {
            return false;
        }
        i = i + n;
    }
    true
}
fn transfer_rows(dev: u64, generation: u64, seq: u64, p: u64, len: u64, writing: bool) -> bool {
    let mut i = 0u64;
    while i < len {
        let n = chunk(seq + i, len - i);
        let at = address(generation, seq + i);
        let src = p + i * SECTOR;
        if writing {
            if !storage::io(dev, OUT, at, n * SECTOR, src) {
                return false;
            }
        } else if !check(dev, at, src, n * SECTOR) {
            return false;
        }
        i = i + n;
    }
    true
}

pub(super) fn replay(dev: u64) -> u64 {
    if START + WIDTH > OTHER
        || OTHER + WIDTH > FIRST
        || SHADOW + WIDTH > 0xceb0_0000
        || !storage::io(dev, IN, HEAD_A, SECTOR, RAW_A)
        || !storage::io(dev, IN, HEAD_B, SECTOR, RAW_B)
    {
        return IO;
    }
    let a = decode_head(A, RAW_A, HEAD_A);
    let b = decode_head(B, RAW_B, HEAD_B);
    if a == INVALID || b == INVALID || (a == 0 && b == 0 && !zeros(RAW_B, SECTOR)) {
        return DAMAGED;
    }
    if a != 0 && b != 0 {
        if a == b && !equal(A + SEQ_NO, B + SEQ_NO, 56) {
            return DAMAGED;
        }
        if a > b + 1 || b > a + 1 {
            return DAMAGED;
        }
    }
    let chosen = if a >= b { A } else { B };
    let serial = if a >= b { a } else { b };
    if serial == 0 {
        clear(chosen, SECTOR);
    }
    let n = get(chosen + SEQ_NO);
    set(SERIAL, serial);
    set(EPOCH, get(chosen + 72));
    set(PIN, get(chosen + 80));
    set(FIRST_HEAD, if a > b { HEAD_B } else { HEAD_A });
    if a != b {
        set(RECOVERED, 1);
    }
    load_prefix(dev, n, chosen, true)
}

fn load_prefix(dev: u64, n: u64, chosen: u64, boot: bool) -> u64 {
    // A staged upgrade still contains a legacy log. Check its entire
    // unused tail before authorizing replacement of the original image.
    let legacy = !expanded() || (boot && (get(CONTROL + 104) == 1 || get(CONTROL + 88) == 1));
    if legacy && n > SMALL {
        return DAMAGED;
    }
    set(ALLOCATED, allocation(n));
    clear(table(), buckets() * 8);
    clear(bits(), ((capacity() + 63) >> 6) * 8);
    let read = if legacy {
        SMALL
    } else if n + MAX_BATCH > maximum() {
        maximum()
    } else {
        n + MAX_BATCH
    };
    if !load_to(dev, read) {
        return IO;
    }
    if boot {
        if equal(RANDOM, RAW_A + 16, 16) || equal(RANDOM, RAW_B + 16, 16) {
            return IO;
        }
        let mut i = 1u64;
        while i <= get(LOADED) {
            if equal(RANDOM, record(i) + 16, 16) {
                return IO;
            }
            i = i + 1;
        }
    }
    // The first publication may be a snapshot of an empty database.
    // A torn first head with its untouched zero peer is uncommitted.
    if get(SERIAL) == 0 && !zeros(RAW_A, SECTOR) {
        set(RECOVERED, 1);
    }
    if n > 0 {
        copy(LAST, record(n), SECTOR);
    }
    if !rebuild(chosen, n) {
        return DAMAGED;
    }
    // On extended media a zero sector fences the committed prefix
    // from old inactive-bank contents. Only the first pending sector
    // matters. Original 1.0 media retain the strict unused-bank check.
    if !legacy {
        if n < maximum() && !zeros(record(n + 1), SECTOR) {
            set(RECOVERED, 1);
        }
    } else {
        let mut seq = n + 1;
        while seq <= SMALL && seq <= n + MAX_BATCH {
            if !zeros(record(seq), SECTOR) {
                set(RECOVERED, 1);
            }
            seq = seq + 1;
        }
        if seq <= SMALL && !zeros(record(seq), (SMALL + 1 - seq) * SECTOR) {
            return DAMAGED;
        }
    }
    OK
}

fn same_sector(dev: u64, at: u64, p: u64) -> bool {
    storage::io(dev, IN, at, SECTOR, CHECK) && equal(CHECK, p, SECTOR)
}
fn persist(dev: u64, at: u64, p: u64, len: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        let n = if len - i > BUFFER_SIZE {
            BUFFER_SIZE
        } else {
            len - i
        };
        if !storage::io(dev, OUT, at + i, n, p + i) {
            return false;
        }
        i = i + n;
    }
    storage::flush(dev) && check(dev, at, p, len)
}
fn current(dev: u64) -> bool {
    if get(SERIAL) >= MAX - 1 {
        return false;
    }
    if size() != SIZE && get(HEADER) == MAGIC && (!storage::begin() || !storage::commit(false)) {
        return false;
    }
    same_sector(dev, 0, HEADER)
        && same_sector(dev, HEAD_A, RAW_A)
        && same_sector(dev, HEAD_B, RAW_B)
        && (count() == 0 || same_sector(dev, offset(count()), LAST))
}

fn head(dev: u64, at: u64) -> bool {
    if !seal(NEW_HEAD, HEAD_MAGIC, at) || !persist(dev, at, NEW_HEAD, SECTOR) {
        return false;
    }
    copy(if at == HEAD_A { RAW_A } else { RAW_B }, NEW_HEAD, SECTOR);
    true
}
fn commit(dev: u64, n: u64, last: u64, epoch: u64, pin: u64) -> bool {
    let first = if get(FIRST_HEAD) == HEAD_B {
        HEAD_B
    } else {
        HEAD_A
    };
    let second = if first == HEAD_A { HEAD_B } else { HEAD_A };
    let mut pass = 0u64;
    while pass < 2 {
        clear(NEW_HEAD, SECTOR);
        set(NEW_HEAD + SEQ_NO, n);
        if n > 0 {
            copy(NEW_HEAD + LINK, last + TAG, 16);
        }
        set(NEW_HEAD + 64, get(SERIAL) + 1);
        set(NEW_HEAD + 72, epoch);
        set(NEW_HEAD + 80, pin);
        if expanded() {
            set(NEW_HEAD + 88, allocation(n));
        }
        if !head(dev, if pass == 0 { first } else { second }) {
            return false;
        }
        pass = pass + 1;
    }
    set(SERIAL, get(SERIAL) + 1);
    set(PIN, pin);
    set(EPOCH, epoch);
    set(FIRST_HEAD, second);
    true
}
fn failed() -> u64 {
    storage::abort();
    IO
}

pub(super) fn pin(marker: u64) -> u64 {
    let dev = storage::device();
    if !current(dev) || !commit(dev, count(), LAST, epoch(), marker) {
        return failed();
    }
    OK
}
// Rehash only when the power-of-two bucket count actually changes.
// Tombstones remain indexed until compaction so history is traversable.
fn grow(required: u64) {
    let next = allocation(required);
    if next <= capacity() {
        return;
    }
    let old = buckets();
    let old_table = table();
    let used = ((capacity() + 63) >> 6) * 8;
    set(ALLOCATED, next);
    clear(bits() + used, ((next + 63) >> 6) * 8 - used);
    if old != buckets() {
        // Move only the latest entry per key, including tombstones.
        // No key rereads or record scan on a resize.
        set(SIDE, 1 - get(SIDE));
        let base = table();
        let mask = buckets() - 1;
        clear(base, (mask + 1) * 8);
        let mut i = 0u64;
        while i < old {
            let entry = get(old_table + i * 8);
            if entry != 0 {
                let mut at = (entry >> 22) & mask;
                while get(base + at * 8) != 0 {
                    at = (at + 1) & mask;
                }
                set(base + at * 8, entry);
            }
            i = i + 1;
        }
        clear(old_table, old * 8);
    }
}

// Compute a reclaimable count without scanning the entire log.
// Private records and reset markers count against capacity as well.
fn retained() -> u64 {
    let mut n = live();
    let mut i = 1u64;
    while i < 256 {
        let seq = get(APP_INDEX + i * 8);
        if seq != 0 && retain(seq) {
            n = n + 1;
        }
        i = i + 1;
    }
    i = 1;
    while i <= MAX_BATCH {
        if get(FLY_INDEX + i * 8) != 0 {
            n = n + 1;
        }
        i = i + 1;
    }
    n
}

fn make_room(len: u64) -> u64 {
    if count() + len <= capacity() {
        return OK;
    }
    if !expanded() {
        return FULL;
    }
    let needed = count() + len;
    if pinned() == 0 {
        let kept = retained();
        if kept + len > maximum() {
            return FULL;
        }
        // Amortize bank switches. At the hard limit recover any space
        // that is sufficient to admit this batch.
        if (kept < count() && (count() - kept) * 4 >= count()) || needed > maximum() {
            let code = compact(0);
            if code != OK {
                return code;
            }
        }
    }
    if count() + len > maximum() {
        return FULL;
    }
    grow(count() + len);
    OK
}

// Never infer liveness from old bytes beyond the published prefix.
// An explicit zero terminator avoids reporting a stale sector as a
// crash on the next boot. On fresh sparse extents no write is needed.
fn fence(dev: u64, generation: u64, n: u64, force: bool) -> bool {
    if n == maximum() || (!force && zeros(record(n + 1), SECTOR)) {
        return true;
    }
    clear(FENCE, SECTOR);
    persist(dev, address(generation, n + 1), FENCE, SECTOR)
}
pub(super) fn append(entries: u64, len: u64) -> u64 {
    if len == 0 || len > BULK || (!expanded() && len > MAX_BATCH) {
        return FULL;
    }
    let code = make_room(len);
    if code != OK {
        return code;
    }
    let dev = storage::device();
    let start = count() + 1;
    let n = count() + len;
    let need = if n == maximum() { n } else { n + 1 };
    if !current(dev) {
        return failed();
    }
    if need > get(LOADED) {
        let ahead = if need + 255 > maximum() {
            maximum()
        } else {
            need + 255
        };
        if !load_to(dev, ahead) {
            return failed();
        }
    }
    if !transfer_rows(dev, epoch(), start, record(start), len, false) {
        return failed();
    }
    let mut i = 0u64;
    let mut last = LAST;
    while i < len {
        let p = entries + i * SECTOR;
        set(p + SEQ_NO, start + i);
        if start + i > 1 {
            copy(p + LINK, last + TAG, 16);
        }
        if !seal(p, ENTRY_MAGIC, offset(start + i)) {
            return failed();
        }
        last = p;
        i = i + 1;
    }
    // One barrier per batch, including writes across the extent boundary.
    if !transfer_rows(dev, epoch(), start, entries, len, true)
        || !storage::flush(dev)
        || !transfer_rows(dev, epoch(), start, entries, len, false)
    {
        return failed();
    }
    if expanded() && n < maximum() && !zeros(record(n + 1), SECTOR) {
        if !fence(dev, epoch(), n, false) {
            return failed();
        }
        clear(record(n + 1), SECTOR);
    }
    if !commit(dev, n, last, epoch(), pinned()) {
        return failed();
    }
    copy(LAST, last, SECTOR);
    copy(record(start), entries, len * SECTOR);
    i = 0;
    while i < len {
        if !open(record(start + i), ENTRY_MAGIC, offset(start + i)) || !publish(start + i) {
            damage();
            return DAMAGED;
        }
        i = i + 1;
    }
    vector::prepare();
    OK
}

// Stream into the other bank. One 128 KiB buffer suffices for any
// capacity. Flush and authenticate the whole bank before either head moves.
pub(super) fn compact(drop: u64) -> u64 {
    let dev = storage::device();
    if !current(dev) {
        return failed();
    }
    let next = epoch() + 1;
    let mut seq = 1u64;
    let mut n = 0u64;
    let mut buffered = 0u64;
    while seq <= count() {
        if seq != drop && retain(seq) {
            let p = SHADOW + buffered * SECTOR;
            clear(p, SECTOR);
            copy(
                p + CONTROL_WORD,
                record(seq) + CONTROL_WORD,
                PREVIOUS - CONTROL_WORD,
            );
            set(p + SEQ_NO, n + 1);
            if n > 0 {
                copy(p + LINK, ANCHOR + TAG, 16);
            }
            if !seal(p, ENTRY_MAGIC, address(next, n + 1)) {
                return failed();
            }
            copy(ANCHOR + TAG, p + TAG, 16);
            n = n + 1;
            buffered = buffered + 1;
            if buffered == (BUFFER_SIZE >> 9) {
                if !transfer_rows(dev, next, n + 1 - buffered, SHADOW, buffered, true) {
                    return failed();
                }
                buffered = 0;
            }
        }
        seq = seq + 1;
    }
    if buffered != 0 && !transfer_rows(dev, next, n + 1 - buffered, SHADOW, buffered, true) {
        return failed();
    }
    if n == maximum() {
        if !storage::flush(dev) {
            return failed();
        }
    } else if expanded() {
        if !fence(dev, next, n, true) {
            return failed();
        }
    } else if n < SMALL {
        let bytes = (SMALL - n) * SECTOR;
        clear(SHADOW, bytes);
        if !persist(dev, address(next, n + 1), SHADOW, bytes) {
            return failed();
        }
    }
    // Rebuild once from the durable copy. This verifies the entire chain
    // against the final tag held in RAM while the old heads remain valid.
    // CPU 0 excludes readers and preserves pending transactions here.
    clear(ANCHOR + LINK, 16);
    if n > 0 {
        copy(ANCHOR + LINK, ANCHOR + TAG, 16);
    }
    reset_index();
    set(EPOCH, next);
    if load_prefix(dev, n, ANCHOR, false) != OK
        || get(RECOVERED) != 0
        // A large copy may take seconds. Recheck the volume, unchanged
        // old heads and the new encrypted tail before switching banks.
        || !current(dev)
        || !commit(dev, n, ANCHOR, next, 0)
    {
        return failed();
    }
    OK
}
