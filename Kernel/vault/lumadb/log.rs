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
const WIDTH: u64 = CAPACITY * SECTOR;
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
fn offset(seq: u64) -> u64 {
    bank(epoch()) + (seq - 1) * SECTOR
}

fn decode_head(p: u64, raw: u64, offset: u64) -> u64 {
    copy(p, raw, SECTOR);
    if !open(p, HEAD_MAGIC, offset) {
        return 0;
    }
    let n = get(p + SEQ_NO);
    let serial = get(p + 64);
    if n > CAPACITY || get(p + 80) > n + 1 || !zeros(p + 88, TAG - 88) {
        return INVALID;
    }
    if serial == 0 {
        if n == 0 || get(p + 72) != 0 || get(p + 80) != 0 {
            return INVALID;
        }
        return n;
    }
    if get(p + 72) > serial || serial < ((n + MAX_BATCH - 1) >> 4) {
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

fn read_bank(dev: u64) -> bool {
    let mut i = 0u64;
    while i < WIDTH {
        let left = WIDTH - i;
        let n = if left > BUFFER_SIZE {
            BUFFER_SIZE
        } else {
            left
        };
        if !storage::io(dev, IN, bank(epoch()) + i, n, CACHE_DB + i) {
            return false;
        }
        i = i + n;
    }
    true
}

pub(super) fn replay(dev: u64, boot: bool) -> u64 {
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
        if a == b && !equal(A + SEQ_NO, B + SEQ_NO, 48) {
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
    if !read_bank(dev) {
        return IO;
    }
    if boot {
        if equal(RANDOM, RAW_A + 16, 16) || equal(RANDOM, RAW_B + 16, 16) {
            return IO;
        }
        let mut i = 1u64;
        while i <= CAPACITY {
            if equal(RANDOM, record(i) + 16, 16) {
                return IO;
            }
            i = i + 1;
        }
    }
    // The first publication may be a snapshot of an empty database.
    // A torn first head with its untouched zero peer is uncommitted.
    if serial == 0 && !zeros(RAW_A, SECTOR) {
        set(RECOVERED, 1);
    }
    if n > 0 {
        copy(LAST, record(n), SECTOR);
    }
    let mut seq = 1u64;
    while seq <= n {
        let p = record(seq);
        if !open(p, ENTRY_MAGIC, offset(seq))
            || get(p + SEQ_NO) != seq
            || !linked(p, seq - 1)
            || !publish(seq)
        {
            return DAMAGED;
        }
        seq = seq + 1;
    }
    if !linked(chosen, n) {
        return DAMAGED;
    }
    // A previous transaction may have stopped after writing any subset
    // of its sectors. Discard only a bounded, unpublished suffix.
    let mut tail = 0u64;
    while seq <= CAPACITY && tail < MAX_BATCH {
        if !zeros(record(seq), SECTOR) {
            set(RECOVERED, 1);
        }
        tail = tail + 1;
        seq = seq + 1;
    }
    if seq <= CAPACITY && !zeros(record(seq), (CAPACITY + 1 - seq) * SECTOR) {
        return DAMAGED;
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
pub(super) fn append(entries: u64, len: u64) -> u64 {
    if len == 0 || len > MAX_BATCH || count() + len > CAPACITY {
        return FULL;
    }
    let dev = storage::device();
    let start = count() + 1;
    let at = offset(start);
    if !current(dev) || !check(dev, at, record(start), len * SECTOR) {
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
        if !seal(p, ENTRY_MAGIC, at + i * SECTOR) {
            return failed();
        }
        last = p;
        i = i + 1;
    }
    if !persist(dev, at, entries, len * SECTOR)
        || !commit(dev, start + len - 1, last, epoch(), pinned())
    {
        return failed();
    }
    copy(LAST, last, SECTOR);
    copy(record(start), entries, len * SECTOR);
    i = 0;
    while i < len {
        if !open(record(start + i), ENTRY_MAGIC, at + i * SECTOR) || !publish(start + i) {
            damage();
            return DAMAGED;
        }
        i = i + 1;
    }
    OK
}

// Prepare an entirely new chain in the inactive bank. Do not touch the
// source bank until publication has finished. The next compaction can
// reuse it. Rebuild from disk through the normal verifier before serving.
pub(super) fn compact() -> u64 {
    let dev = storage::device();
    if !current(dev) {
        return failed();
    }
    let next = epoch() + 1;
    let mut seq = 1u64;
    let mut n = 0u64;
    let mut last = 0u64;
    clear(SHADOW, WIDTH);
    while seq <= count() {
        if retain(seq) {
            let p = SHADOW + n * SECTOR;
            copy(
                p + CONTROL_WORD,
                record(seq) + CONTROL_WORD,
                PREVIOUS - CONTROL_WORD,
            );
            set(p + SEQ_NO, n + 1);
            if n > 0 {
                copy(p + LINK, last + TAG, 16);
            }
            if !seal(p, ENTRY_MAGIC, bank(next) + n * SECTOR) {
                return failed();
            }
            last = p;
            n = n + 1;
        }
        seq = seq + 1;
    }
    if !persist(dev, bank(next), SHADOW, WIDTH) || !commit(dev, n, last, next, 0) {
        return failed();
    }
    empty();
    let result = replay(dev, false);
    if result == IO {
        return failed();
    }
    if result != OK {
        damage();
    }
    result
}
