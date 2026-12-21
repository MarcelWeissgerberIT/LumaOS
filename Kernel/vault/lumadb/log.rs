//! Disk protocol: one data sector at a time followed by two independently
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
fn valid_head(p: u64, raw: u64, offset: u64) -> bool {
    copy(p, raw, SECTOR);
    open(p, HEAD_MAGIC, offset)
        && get(p + SEQ_NO) > 0
        && get(p + SEQ_NO) <= CAPACITY
        && zeros(p + 64, TAG - 64)
}
fn offset(seq: u64) -> u64 {
    START + (seq - 1) * SECTOR
}
fn linked(p: u64, seq: u64) -> bool {
    if seq == 0 {
        zeros(p + LINK, 16)
    } else {
        equal(p + LINK, record(seq) + TAG, 16)
    }
}

// An interrupted first publication can leave one record and a torn first
// head. No other bytes may follow. An established log always has at least
// one authenticated head, even while the other is being replaced.
fn replay_prefix() -> bool {
    let a = valid_head(A, RAW_A, HEAD_A);
    let b = valid_head(B, RAW_B, HEAD_B);
    let x = if a { get(A + SEQ_NO) } else { 0u64 };
    let y = if b { get(B + SEQ_NO) } else { 0u64 };
    let n = if x > y { x } else { y };
    if n == 0 {
        if !zeros(RAW_B, SECTOR) || (!zeros(RAW_A, SECTOR) && zeros(record(1), SECTOR)) {
            return false;
        }
    } else if x != y {
        if a && b && (x > y + 1 || y > x + 1) {
            return false;
        }
        set(RECOVERED, 1);
    }
    // Always replace an older or damaged copy before the newest one.
    set(FIRST_HEAD, if x > y { HEAD_B } else { HEAD_A });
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
            return false;
        }
        seq = seq + 1;
    }
    if (a && !linked(A, x)) || (b && !linked(B, y)) {
        return false;
    }
    if n < CAPACITY && !zeros(record(n + 1), SECTOR) {
        set(RECOVERED, 1);
        seq = seq + 1;
    }
    seq > CAPACITY || zeros(record(seq), (CAPACITY + 1 - seq) * SECTOR)
}
pub(super) fn replay(dev: u64) -> u64 {
    if START + CAPACITY * SECTOR > FIRST
        || END > 0xceb0_0000
        || !storage::io(dev, IN, HEAD_A, SECTOR, RAW_A)
        || !storage::io(dev, IN, HEAD_B, SECTOR, RAW_B)
    {
        return IO;
    }
    let mut i = 0u64;
    while i < CAPACITY * SECTOR {
        let left = CAPACITY * SECTOR - i;
        let n = if left > BUFFER_SIZE {
            BUFFER_SIZE
        } else {
            left
        };
        if !storage::io(dev, IN, START + i, n, CACHE_DB + i) {
            return IO;
        }
        i = i + n;
    }
    // Enforce the vault's fresh-session requirement for DB-only writes
    // too, including a sector flushed just before an interrupted commit.
    if equal(RANDOM, RAW_A + 16, 16) || equal(RANDOM, RAW_B + 16, 16) {
        return IO;
    }
    i = 1;
    while i <= CAPACITY {
        if equal(RANDOM, record(i) + 16, 16) {
            return IO;
        }
        i = i + 1;
    }
    if replay_prefix() {
        OK
    } else {
        DAMAGED
    }
}

fn same_sector(dev: u64, at: u64, p: u64) -> bool {
    storage::io(dev, IN, at, SECTOR, CHECK) && equal(CHECK, p, SECTOR)
}
fn persist(dev: u64, at: u64, p: u64) -> bool {
    storage::io(dev, OUT, at, SECTOR, p) && storage::flush(dev) && same_sector(dev, at, p)
}
fn head(dev: u64, at: u64, seq: u64, entry: u64) -> bool {
    clear(NEW_HEAD, SECTOR);
    set(NEW_HEAD + SEQ_NO, seq);
    copy(NEW_HEAD + LINK, entry + TAG, 16);
    if !seal(NEW_HEAD, HEAD_MAGIC, at) || !persist(dev, at, NEW_HEAD) {
        return false;
    }
    copy(if at == HEAD_A { RAW_A } else { RAW_B }, NEW_HEAD, SECTOR);
    true
}

fn write_commit(dev: u64, seq: u64, entry: u64) -> bool {
    let at = offset(seq);
    // Verify the live volume and both publication points. A discarded tail
    // can be reused only if it still matches the exact bytes seen at boot.
    if !same_sector(dev, 0, HEADER)
        || !same_sector(dev, HEAD_A, RAW_A)
        || !same_sector(dev, HEAD_B, RAW_B)
        || !same_sector(dev, at, record(seq))
        || (seq > 1 && !same_sector(dev, at - SECTOR, LAST))
    {
        return false;
    }
    set(entry + SEQ_NO, seq);
    if seq > 1 {
        copy(entry + LINK, record(seq - 1) + TAG, 16);
    }
    if !seal(entry, ENTRY_MAGIC, at) || !persist(dev, at, entry) {
        return false;
    }
    let first = if get(FIRST_HEAD) == HEAD_B {
        HEAD_B
    } else {
        HEAD_A
    };
    let second = if first == HEAD_A { HEAD_B } else { HEAD_A };
    if !head(dev, first, seq, entry) || !head(dev, second, seq, entry) {
        return false;
    }
    copy(LAST, entry, SECTOR);
    set(FIRST_HEAD, second);
    true
}

pub(super) fn append(entry: u64) -> u64 {
    // An enlarged private working image must publish LVAULT07 before a
    // DB-only write can be acknowledged. Normal writes skip FS metadata.
    if size() != SIZE && get(HEADER) == MAGIC && (!storage::begin() || !storage::commit(false)) {
        return IO;
    }
    let seq = count() + 1;
    if !write_commit(storage::device(), seq, entry) {
        storage::abort();
        return IO;
    }
    let p = record(seq);
    copy(p, entry, SECTOR);
    if !open(p, ENTRY_MAGIC, offset(seq)) || !publish(seq) {
        damage();
        return DAMAGED;
    }
    OK
}
