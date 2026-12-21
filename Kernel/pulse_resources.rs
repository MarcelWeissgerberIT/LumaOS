//! CPU 0 records successful transfers on behalf of a process instance.
//! Role zero owns boot traffic, system services and background maintenance.
//! One EL1 page, no heap, no user-controlled owner or address.
use crate::app_abi::*;
use crate::{memory, pulse, pulse_io as io, pulse_opt as opt, pulse_ram as ram, vault};

const BASE: u64 = pulse::BASE + 8 * memory::PAGE;
const OWNER: u64 = BASE;
const ACTIVE: u64 = BASE + 8;
const ROWS: u64 = BASE + 64;
const WIDTH: u64 = 240;
const LOADER: u64 = pulse::LAST + 1;
const SERIAL: u64 = 0;
const PRIVATE: u64 = 8;
const PEAK: u64 = 16;
const SESSION_PEAK: u64 = 24;
const CHANNELS: u64 = 32;
const CHANNEL: u64 = 48;
const BYTES: u64 = 0;
const PREVIOUS: u64 = 8;
const RATE: u64 = 16;
const SESSION: u64 = 24;
const PREV_SESSION: u64 = 32;
const SESSION_RATE: u64 = 40;

fn get(p: u64) -> u64 {
    unsafe { memory::read(p) }
}
fn set(p: u64, n: u64) {
    unsafe { memory::write(p, n) }
}
fn row(id: u64) -> u64 {
    ROWS + id * WIDTH
}
fn channel(id: u64, kind: u64) -> u64 {
    row(id) + CHANNELS + kind * CHANNEL
}

pub fn init() {
    crate::ensure(
        row(LOADER + 1) <= BASE + memory::PAGE
            && PULSE_RESOURCES + pulse::LAST * PULSE_RESOURCE_STRIDE <= PULSE_OPT_MODE,
        0xdd2,
    );
    vault::clear(BASE, memory::PAGE);
    // Start from the same boundary as the device rates. The lifetime
    // ledger must reconcile even if GGUF and LumaFS were loaded at boot.
    let mut k = 0u64;
    while k < 4 {
        let p = channel(0, k);
        let n = io::bytes(k);
        set(p + BYTES, n);
        set(p + PREVIOUS, n);
        set(p + SESSION, n);
        set(p + PREV_SESSION, n);
        k = k + 1;
    }
    set(ACTIVE, 1);
}

// Nested CPU 0 service scopes carry a generation, so even a restart
// inside a service cannot make a late completion belong to a new process.
pub fn enter(id: u64) -> u64 {
    let previous = get(OWNER);
    let next = if id > 0 && id <= pulse::LAST && get(row(id) + PRIVATE) != 0 {
        (get(row(id) + SERIAL) << 8) | id
    } else {
        0
    };
    set(OWNER, next);
    previous
}
pub fn leave(previous: u64) {
    set(OWNER, previous);
}
fn owner() -> u64 {
    let token = get(OWNER);
    let role = token & 255;
    if token == LOADER || (role <= pulse::LAST && token >> 8 == get(row(role) + SERIAL)) {
        role
    } else {
        0
    }
}
fn credit(id: u64, kind: u64, n: u64) {
    // The device already clipped the increment to the remaining global
    // u64 range. Each byte belongs to exactly one row.
    let p = channel(id, kind);
    set(p + BYTES, get(p + BYTES) + n);
    set(p + SESSION, get(p + SESSION) + n);
}
pub fn completed(kind: u64, n: u64) {
    if kind <= io::WRITE && get(ACTIVE) == 1 {
        credit(owner(), kind, n);
    }
}

// Until ELF validation and setup succeed, reads cannot be charged to
// either the previous incarnation or a process that may never exist.
pub fn begin_launch() -> u64 {
    let previous = get(OWNER);
    vault::clear(row(LOADER), WIDTH);
    set(OWNER, LOADER);
    previous
}
fn settle(id: u64) {
    let mut k = 0u64;
    while k < 4 {
        let p = channel(LOADER, k);
        credit(id, k, get(p + BYTES));
        k = k + 1;
    }
    vault::clear(row(LOADER), WIDTH);
}
pub fn end_launch(previous: u64) {
    if get(OWNER) == LOADER {
        settle(0);
    }
    leave(previous);
}

pub fn current(id: u64) -> u64 {
    if id > pulse::LAST {
        return 0;
    }
    let bytes = get(row(id) + PRIVATE);
    if id == pulse::EXTERNAL && bytes != 0 {
        bytes + ram::private_bytes()
    } else {
        bytes
    }
}
pub fn peak(id: u64) -> u64 {
    get(row(id) + PEAK)
}
pub fn session_peak(id: u64) -> u64 {
    get(row(id) + SESSION_PEAK)
}
fn update_peak(id: u64) {
    let p = row(id);
    let n = current(id);
    if n > get(p + PEAK) {
        set(p + PEAK, n);
        if n > get(p + SESSION_PEAK) {
            set(p + SESSION_PEAK, n);
        }
    }
}
pub fn external_peak() {
    update_peak(pulse::EXTERNAL);
}
pub fn created(id: u64, serial: u64, frames: u64) {
    let p = row(id);
    set(p + SERIAL, serial);
    set(p + PRIVATE, frames * memory::PAGE);
    set(p + PEAK, 0);
    update_peak(id);
    let mut k = 0u64;
    while k < 4 {
        let lane = channel(id, k);
        set(lane + BYTES, 0);
        set(lane + PREVIOUS, 0);
        set(lane + RATE, 0);
        k = k + 1;
    }
    if id == pulse::EXTERNAL && get(OWNER) == LOADER {
        settle(id);
        enter(id);
    }
}
pub fn released(id: u64) {
    set(row(id) + PRIVATE, 0);
}

pub fn private_total() -> u64 {
    let mut id = 1u64;
    let mut private = 0u64;
    while id <= pulse::LAST {
        private = private + current(id);
        id = id + 1;
    }
    private
}
pub fn system(free: u64) {
    let used = ram::snapshot(free).used;
    let private = private_total();
    set(
        row(0) + PRIVATE,
        if private > used { 0 } else { used - private },
    );
    update_peak(0);
}
pub fn bytes(id: u64, kind: u64, session: bool) -> u64 {
    get(channel(id, kind) + if session { SESSION } else { BYTES })
}
pub fn rate(id: u64, kind: u64) -> u64 {
    get(channel(id, kind) + RATE)
}
pub fn session_rate(id: u64, kind: u64) -> u64 {
    get(channel(id, kind) + SESSION_RATE)
}

pub fn sample(elapsed: u64, free: u64) {
    let hz = pulse::hz();
    system(free);
    let mut id = 0u64;
    while id <= pulse::LAST {
        if id == 0 || get(row(id) + SERIAL) != 0 {
            let mut k = 0u64;
            while k < 4 {
                let p = channel(id, k);
                let n = get(p + BYTES);
                let total = get(p + SESSION);
                let recent = n - get(p + PREVIOUS);
                let all = total - get(p + PREV_SESSION);
                let bps = io::per_second(recent, hz, elapsed);
                set(p + RATE, bps);
                set(
                    p + SESSION_RATE,
                    if all == recent {
                        bps
                    } else {
                        io::per_second(all, hz, elapsed)
                    },
                );
                set(p + PREVIOUS, n);
                set(p + PREV_SESSION, total);
                k = k + 1;
            }
        }
        id = id + 1;
    }
}
pub fn policy(d: u64) {
    set(d + PULSE_OPT_MODE, opt::mode());
    set(d + PULSE_OPT_REASON, opt::reason());
    set(d + PULSE_OPT_TARGET, opt::target());
    set(d + PULSE_OPT_ACTIONS, opt::actions());
}
pub fn project(d: u64, index: u64, id: u64) {
    if index >= pulse::LAST {
        return;
    }
    let dst = d + PULSE_RESOURCES + index * PULSE_RESOURCE_STRIDE;
    set(dst, current(id));
    set(dst + 8, peak(id));
    let mut k = 0u64;
    while k < 4 {
        set(dst + 16 + k * 8, rate(id, k));
        set(dst + 48 + k * 8, bytes(id, k, false));
        k = k + 1;
    }
    set(dst + 80, 0);
    set(dst + 88, 0);
}
