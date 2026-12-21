//! Sparse committed pages in each bank. Count a hash, visibility or
//! vector-index page on the first write. Unused virtual gaps cost nothing.
//! CPU 0 is the sole publisher and reclaims pages in bounded scrub slices.
use super::*;

// One page between INDEX_A/B and TABLE, half per view. The counter and
// bitmap cover 8192 hash pages, 65 bitmap pages, and up to 6149 vector
// head/accumulator pages. Sequential records and postings use their lengths.
const MAPS: u64 = INDEX_A + 2 * INDEX_BYTES;
const HALF: u64 = 2048;
const VECTOR: u64 = 8320;

fn map(address: u64) -> u64 {
    if address >= BIG + VIEW_SIZE {
        MAPS + HALF
    } else {
        MAPS
    }
}
fn word(base: u64, page: u64) -> u64 {
    base + 8 + (page >> 6) * 8
}
fn claim(base: u64, page: u64) {
    let at = word(base, page);
    let mask = 1u64 << (page & 63);
    let previous = get(at);
    if previous & mask == 0 {
        set(at, previous | mask);
        set(base, get(base) + 4096);
    }
}
fn retire(base: u64, mut page: u64, end: u64) {
    while page < end {
        let at = word(base, page);
        let mask = 1u64 << (page & 63);
        let previous = get(at);
        if previous & mask != 0 {
            set(at, previous ^ mask);
            set(base, get(base) - 4096);
        }
        page = page + 1;
    }
}

pub(super) fn index(at: u64) {
    let offset = if at >= BIG {
        (at - BIG_TABLE) & (VIEW_SIZE - 1)
    } else {
        at - TABLE
    };
    claim(map(at), offset >> 12);
}
pub(super) fn vector(start: u64, at: u64) {
    claim(map(start), VECTOR + ((at - start) >> 12));
}
// The very last cell and first posting can share a physical page.
pub(super) fn shares_pool(start: u64, pool: u64) -> bool {
    let page = VECTOR + ((pool - start) >> 12);
    get(word(map(start), page)) & (1u64 << (page & 63)) != 0
}
pub(super) fn scrub_index(start: u64, offset: u64, bytes: u64) {
    retire(map(start), offset >> 12, page_bytes(offset + bytes) >> 12);
}
pub(super) fn scrub_vector(start: u64, left: u64, end: u64) {
    // The metadata page precedes the heads. Reclamation goes backwards.
    let first = if left < 4096 { 4096 } else { left };
    retire(
        map(start),
        VECTOR - 1 + (page_bytes(first) >> 12),
        VECTOR - 1 + (page_bytes(end) >> 12),
    );
}
pub(super) fn reset() {
    clear(map(arena()), HALF);
}
pub(super) fn bytes(view: u64) -> u64 {
    get(map(BIG + view))
}
