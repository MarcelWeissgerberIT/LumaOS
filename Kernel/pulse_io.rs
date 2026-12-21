//! Successful device transfers only. CPU 0 owns the queues and samples
//! their counters at the same safe points as the CPU history. No addresses,
//! payloads, names, credentials or per-connection state enter this page.
use crate::{ensure, memory, paint::div, pulse, vault};

pub const RX: u64 = 0;
pub const TX: u64 = 1;
pub const READ: u64 = 2;
pub const WRITE: u64 = 3;

const PAGE: u64 = pulse::BASE + 5 * 4096;
const STRIDE: u64 = 32;
const TOTAL: u64 = 0;
const OPS: u64 = 8;
const BASELINE: u64 = 16;
const RATE: u64 = 24;
const MODEL: u64 = PAGE + 4 * STRIDE;
const MAX: u64 = 0xffff_ffff_ffff_ffff;

fn get(p: u64) -> u64 {
    unsafe { memory::read(p) }
}
fn set(p: u64, n: u64) {
    unsafe { memory::write(p, n) }
}
fn slot(kind: u64) -> u64 {
    PAGE + kind * STRIDE
}

pub fn network() -> u64 {
    let nic = if crate::net::online() { 1u64 } else { 0 };
    if crate::wifi::online() {
        nic | 2
    } else {
        nic
    }
}
pub fn disks() -> u64 {
    // The read-only GGUF device stays attached after the boot DMA queue
    // has been reset. Count it only after the load actually succeeded.
    let data = if crate::storage::online() { 1u64 } else { 0 };
    data + get(MODEL)
}
pub(super) fn model_loaded() {
    set(MODEL, 1);
}

pub fn bytes(kind: u64) -> u64 {
    if kind <= WRITE {
        get(slot(kind) + TOTAL)
    } else {
        0
    }
}
pub fn ops(kind: u64) -> u64 {
    if kind <= WRITE {
        get(slot(kind) + OPS)
    } else {
        0
    }
}
pub fn rate(kind: u64) -> u64 {
    if kind <= WRITE {
        get(slot(kind) + RATE)
    } else {
        0
    }
}

// One validated Ethernet frame, ESP-AT payload record, or block request.
// DMA headers, status bytes, flushes and unsuccessful transfers are excluded.
pub(super) fn completed(kind: u64, n: u64) {
    if kind <= WRITE && n != 0 {
        let p = slot(kind);
        let total = get(p + TOTAL);
        let accepted = if n > MAX - total { MAX - total } else { n };
        set(p + TOTAL, total + accepted);
        crate::pulse_resources::completed(kind, accepted);
        let count = get(p + OPS);
        if count < MAX {
            set(p + OPS, count + 1);
        }
    }
}

// Round bytes * counter frequency / elapsed ticks once. Most samples use
// a single UDIV. A large transfer at high counter frequencies may overflow
// that product, so divide the full high:low product in that case.
pub(super) fn per_second(n: u64, hz: u64, elapsed: u64) -> u64 {
    if elapsed == 0 || n == 0 || hz == 0 {
        return 0;
    }
    let mut hi: u64;
    unsafe {
        asm!("umulh {}, {}, {}", out(reg)hi, in(reg)n, in(reg)hz, options(nostack));
    }
    let mut lo = n * hz;
    if hi == 0 {
        let q = div(lo, elapsed);
        hi = lo - q * elapsed;
        lo = q;
    } else if hi >= elapsed {
        return MAX;
    } else {
        let mut bits = 64u64;
        while bits > 0 {
            let carry = hi >> 63;
            hi = (hi << 1) | (lo >> 63);
            lo = lo << 1;
            if carry != 0 || hi >= elapsed {
                hi = hi - elapsed;
                lo = lo | 1;
            }
            bits = bits - 1;
        }
    }
    if lo < MAX && hi >= elapsed - hi {
        lo + 1
    } else {
        lo
    }
}

// Boot traffic belongs in lifetime totals but must not be attributed to
// the first live sampling interval.
pub fn rebase() {
    let mut kind = RX;
    while kind <= WRITE {
        let p = slot(kind);
        set(p + BASELINE, get(p + TOTAL));
        set(p + RATE, 0);
        kind = kind + 1;
    }
}

pub fn sample(elapsed: u64) {
    if elapsed == 0 {
        return;
    }
    let hz = pulse::hz();
    let mut kind = RX;
    while kind <= WRITE {
        let p = slot(kind);
        let total = get(p + TOTAL);
        set(p + RATE, per_second(total - get(p + BASELINE), hz, elapsed));
        set(p + BASELINE, total);
        kind = kind + 1;
    }
}

// Run before the first block request. Test the counters without touching
// any device, then erase the synthetic samples before boot I/O begins.
pub fn init() {
    vault::clear(PAGE, 4096);
    completed(READ, 4096);
    rebase();
    completed(RX, 60);
    completed(RX, 90);
    completed(TX, 0);
    completed(WRITE, 512);
    sample(0);
    ensure(bytes(READ) == 4096 && rate(RX) == 0 && ops(TX) == 0, 0xdb4);
    sample(2 * pulse::hz());
    ensure(
        rate(READ) == 0 && rate(RX) == 75 && ops(RX) == 2 && rate(WRITE) == 256,
        0xdb5,
    );
    sample(pulse::hz());
    ensure(
        bytes(RX) == 150
            && rate(RX) == 0
            && rate(WRITE) == 0
            && per_second(7, 1000, 2000) == 4
            && per_second(1 << 35, 1_000_000_000, 2_000_000_000) == 1 << 34
            && per_second(MAX, 2, MAX) == 2,
        0xdb6,
    );
    vault::clear(PAGE, 4096);
}
