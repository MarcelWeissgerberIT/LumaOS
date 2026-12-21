//! Accelerator counter interface for trusted board drivers on CPU 0.
//! A driver publishes cumulative active and total device ticks from the
//! same clock. Never derive accelerator load from CPU or display activity.
use crate::app_abi::*;
use crate::{ensure, memory, pulse, pulse_history, vault, virtio};

pub const GPU: u64 = 0;
pub const NPU: u64 = 1;
const BASE: u64 = pulse::BASE + 7 * 4096;
const WIDTH: u64 = 96;
const PRESENT: u64 = 0;
const GENERATION: u64 = 8;
const BUSY: u64 = 16;
const CLOCK: u64 = 24;
const UPDATED: u64 = 32;
const BASELINE: u64 = 40;
const LAST_BUSY: u64 = 48;
const LAST_CLOCK: u64 = 56;
const VALID: u64 = 64;
const LOAD: u64 = 72;

fn get(addr: u64) -> u64 {
    unsafe { memory::read(addr) }
}
fn set(addr: u64, n: u64) {
    unsafe { memory::write(addr, n) }
}
fn slot(id: u64) -> u64 {
    BASE + WIDTH * id
}

pub fn detach(id: u64) {
    if id <= NPU {
        vault::clear(slot(id), WIDTH);
    }
}
// Change generation on reset, replacement or clock domain change.
pub fn attach(id: u64, generation: u64) {
    if id > NPU || generation == 0 {
        return;
    }
    detach(id);
    set(slot(id) + PRESENT, 1);
    set(slot(id) + GENERATION, generation);
}
pub fn present(id: u64) -> bool {
    id <= NPU && get(slot(id) + PRESENT) != 0
}
pub fn valid(id: u64) -> bool {
    present(id) && get(slot(id) + VALID) != 0
}
pub fn ppm(id: u64) -> u64 {
    if valid(id) {
        get(slot(id) + LOAD)
    } else {
        0
    }
}
// Only the last reading before a sampling boundary is needed. A stale
// completion must not replace a counter from a newer device instance.
pub fn counters(id: u64, generation: u64, busy: u64, clock: u64) -> bool {
    if !present(id) {
        return false;
    }
    let p = slot(id);
    if get(p + GENERATION) != generation {
        return false;
    }
    if busy > clock {
        set(p + UPDATED, 0);
        set(p + BASELINE, 0);
        set(p + VALID, 0);
        return false;
    }
    set(p + BUSY, busy);
    set(p + CLOCK, clock);
    set(p + UPDATED, 1);
    true
}
fn latch(id: u64) {
    let p = slot(id);
    set(p + VALID, 0);
    if get(p + UPDATED) == 0 {
        set(p + BASELINE, 0);
        return;
    }
    set(p + UPDATED, 0);
    let b = get(p + BUSY);
    let t = get(p + CLOCK);
    let last_b = get(p + LAST_BUSY);
    let last_t = get(p + LAST_CLOCK);
    set(p + LAST_BUSY, b);
    set(p + LAST_CLOCK, t);
    if get(p + BASELINE) != 0 && t > last_t && b >= last_b && b - last_b <= t - last_t {
        set(p + LOAD, pulse_history::ratio(b - last_b, t - last_t));
        set(p + VALID, 1);
    }
    set(p + BASELINE, 1);
}
pub fn sample() {
    latch(GPU);
    latch(NPU);
}
pub fn flags() -> u64 {
    let mut mask = 0u64;
    let mut id = GPU;
    while id <= NPU {
        if present(id) {
            mask = mask | (16u64 << id);
        }
        if valid(id) {
            mask = mask | (4u64 << id);
        }
        id = id + 1;
    }
    mask
}
pub fn project(d: u64) {
    set(d + PULSE_GPU, ppm(GPU));
    set(d + PULSE_NPU, ppm(NPU));
}
pub fn init() {
    // Deterministic boot checks. Erase every test value before discovery.
    vault::clear(BASE, 4096);
    attach(GPU, 1);
    attach(NPU, 2);
    ensure(!counters(NPU, 1, 1, 2) && !counters(2, 1, 1, 2), 0xdc0);
    counters(GPU, 1, 100, 200);
    counters(NPU, 2, 0, 100);
    sample();
    ensure(flags() == 48, 0xdc1);
    counters(GPU, 1, 120, 240);
    counters(GPU, 1, 125, 300);
    counters(NPU, 2, 0, 150);
    sample();
    ensure(flags() == 60 && ppm(GPU) == 250000 && ppm(NPU) == 0, 0xdc2);
    counters(GPU, 1, 1, 5);
    sample();
    ensure(flags() == 48, 0xdc3);
    counters(GPU, 1, 8, 10);
    counters(NPU, 2, 10, 200);
    sample();
    ensure(flags() == 48 && !counters(NPU, 2, 201, 200), 0xdc4);
    detach(GPU);
    detach(NPU);
    ensure(flags() == 0, 0xdc5);
    // VirtIO GPU device ID 16 identifies a display, not a busy counter.
    // Read transport IDs only. Do not initialize a queue or take ownership.
    if virtio::find(16, 0) != 0 {
        attach(GPU, 1);
    }
}
