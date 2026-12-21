//! Optional offline guest fixture. Excluded from the ordinary kernel.
//! Only generation and batching differ. Every row goes through the real
//! writer, chained seals, block I/O, mirrored heads and public index.
use super::*;

const START: u64 = BIG_TABLE + (40 << 20);
const BATCH_ROWS: u64 = 4096;

fn digits(p: u64, x: u64) -> u64 {
    let q = crate::paint::div(x, 10);
    let at = if q == 0 { 0 } else { digits(p, q) };
    unsafe {
        crate::memory::put(p + at, 48 + x - 10 * q);
    }
    at + 1
}
pub fn fill(end: u64, revise: bool) -> u64 {
    if !expanded()
        || active()
        || count() != live()
        || count() >= end
        || end > LIMIT
        || (!revise && snapshot() != 0)
        || (revise && (snapshot() == 0 || count() == 0))
    {
        return INVALID;
    }
    while count() < end {
        let remain = end - count();
        let n = if remain > BATCH_ROWS {
            BATCH_ROWS
        } else {
            remain
        };
        clear(START, n * SECTOR);
        let mut i = 0u64;
        while i < n {
            let p = START + i * SECTOR;
            let number = count() + i + 1;
            let key = p + KEY_AT;
            let value = p + VALUE_AT;
            copy(key, b"row." as *const _ as u64, 4);
            let k = 4 + digits(key + 4, if revise { 1 } else { number });
            if !revise && latest(key, k) != 0 {
                return INVALID;
            }
            copy(value, b"Value-" as *const _ as u64, 6);
            let v = 6 + digits(value + 6, number);
            set(p + CONTROL_WORD, PUT | (k << 8) | (v << 16));
            i = i + 1;
        }
        let result = log::append(START, n);
        clear(START, n * SECTOR);
        if result != OK {
            return result;
        }
    }
    OK
}

// Timed section includes lookup and verification, but no formatting,
// serial I/O or key generation. Traverse a permutation of the key space.
pub fn speed(search: bool) -> u64 {
    let rows = count();
    if !expanded() || active() || rows < 8192 || rows != live() {
        return 0;
    }
    let samples = if search { 4096 } else { 100000 };
    let mut mask = 1u64;
    while mask < rows - 1 {
        mask = (mask << 1) | 1;
    }
    let mut pos = 0u64;
    let mut i = 0u64;
    while i < samples {
        pos = (pos * 1664525 + 1013904223) & mask;
        if pos < rows {
            let p = START + i * 32;
            set(p, pos + 1);
            copy(p + 16, b"row." as *const _ as u64, 4);
            set(p + 8, digits(p + 20, pos + 1));
            i = i + 1;
        }
    }
    let hz: u64;
    unsafe {
        asm!("mrs {}, cntfrq_el0", out(reg) hz, options(nostack, preserves_flags));
    }
    let t = log::counter();
    i = 0;
    while i < samples {
        let p = START + i * 32;
        let seq = if search {
            vector::search(p + 20, get(p + 8));
            let id = vector::result(0);
            vector::clear();
            id
        } else {
            latest(p + 16, get(p + 8) + 4)
        };
        if seq != get(p) {
            break;
        }
        i = i + 1;
    }
    let ticks = log::counter() - t;
    clear(START, samples * 32);
    if i != samples || hz == 0 || ticks > 18446744073 {
        return 0;
    }
    crate::paint::div(ticks * 1000000000, hz * samples)
}
