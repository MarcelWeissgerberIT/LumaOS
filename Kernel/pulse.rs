//! CPU 0 records the lifecycle of the real EL0 programs. IDs name reusable
//! kernel roles, not PIDs. A serial plus a role identifies each incarnation.
//! Private pages between script scratch and the network arena contain
//! counters, LumaFLY baselines, CPU samples, memory, I/O and history.
use crate::app_abi::*;
use crate::{memory, paint::div, pulse_ai as ai, pulse_cpu as cpu, pulse_watch as watch};

pub const BASE: u64 = 0xce01_0000;
pub const LAST: u64 = 13;
pub const INTENT: u64 = 7;
pub const EXTERNAL: u64 = 11;
const SERIAL: u64 = BASE;
const READY: u64 = BASE + 8;
const STRIDE: u64 = 128;
// The first word is the latest serial for this role.
const FRAMES: u64 = 8;
const THREADS: u64 = 16;
const LAST_US: u64 = 24;
const END_TICK: u64 = 32;
const FAILED: u64 = 40;
const STARTS: u64 = 48;
const ALLOCATED: u64 = 56;
const ERRORS: u64 = 64;
const CALLS: u64 = 72;
const TOTAL_US: u64 = 80;

fn get(p: u64) -> u64 {
    unsafe { memory::read(p) }
}
fn set(p: u64, x: u64) {
    unsafe {
        memory::write(p, x);
    }
}
fn row(id: u64) -> u64 {
    BASE + id * STRIDE
}
pub fn now() -> u64 {
    let n: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0",out(reg)n,options(nostack));
    }
    n
}
pub fn hz() -> u64 {
    let n: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)n,options(nostack));
    }
    n
}
pub(super) fn micros(ticks: u64) -> u64 {
    let rate = hz();
    let seconds = div(ticks, rate);
    seconds * 1000000 + div((ticks - seconds * rate) * 1000000, rate)
}
pub fn init() {
    crate::vault::clear(BASE, 4096);
    ai::reset();
    watch::test();
    watch::init();
    crate::pulse_accel::init();
    cpu::init();
    crate::pulse_resources::init();
    crate::pulse_opt::init();
    set(READY, 1);
}
fn enabled(id: u64) -> bool {
    id >= 1 && id <= LAST && get(READY) == 1
}
pub fn created(id: u64, frames: u64, threads: u64) {
    if !enabled(id) {
        return;
    }
    let p = row(id);
    let serial = get(SERIAL) + 1;
    cpu::created(id);
    if id == SCRIPT_A_PROCESS || id == SCRIPT_B_PROCESS {
        watch::profile(id, id, serial);
    }
    set(SERIAL, serial);
    set(p, serial);
    set(p + FRAMES, frames);
    set(p + THREADS, threads);
    set(p + LAST_US, 0);
    set(p + END_TICK, 0);
    set(p + FAILED, 0);
    set(p + STARTS, get(p + STARTS) + 1);
    set(p + ALLOCATED, frames);
    crate::pulse_resources::created(id, serial, frames);
}
pub fn external_threads(n: u64) {
    let p = row(EXTERNAL);
    if enabled(EXTERNAL) && get(p + FRAMES) > 0 && n > get(p + THREADS) {
        set(p + THREADS, n);
    }
}
pub fn released(id: u64) {
    if enabled(id) {
        set(row(id) + FRAMES, 0);
        crate::pulse_resources::released(id);
    }
}

// End-of-dispatch samples include time spent waiting for other decoder
// workers. This measures wall time, never a fabricated CPU percentage.
pub fn completed(id: u64, start: u64, failed: bool, timeout: bool, trap: bool) {
    finish(id, start, failed, timeout, trap, false);
}
pub fn interrupted(id: u64, start: u64) {
    finish(id, start, false, false, false, true);
}
fn finish(id: u64, start: u64, failed: bool, timeout: bool, trap: bool, manual: bool) {
    if !enabled(id) {
        return;
    }
    let end = now();
    let p = row(id);
    let cost = micros(end - start);
    set(p + LAST_US, cost);
    set(p + END_TICK, end);
    set(p + FAILED, if failed { 1 } else { 0 });
    if failed {
        set(p + ERRORS, get(p + ERRORS) + 1);
    }
    set(p + CALLS, get(p + CALLS) + 1);
    set(p + TOTAL_US, get(p + TOTAL_US) + cost);
    // Let the decoder validate its output first. Traps are reported here.
    if !manual && (id != LM || failed || ai::active() == 0) {
        watch::observe(id, cost, failed, timeout, trap);
    }
}
pub fn ai_finished(cost: u64, failed: bool) {
    if enabled(LM) {
        watch::observe(LM, cost, failed, false, false);
    }
}

pub struct Sample {
    pub id: u64,
    pub serial: u64,
    pub frames: u64,
    pub threads: u64,
    pub calls: u64,
    pub total_us: u64,
    pub last_us: u64,
    pub state: u64,
    pub starts: u64,
    pub allocated: u64,
    pub errors: u64,
}
pub fn sample(id: u64, t: u64) -> Sample {
    let p = row(id);
    let frames = get(p + FRAMES);
    let last = get(p + END_TICK);
    let state = if get(p + FAILED) != 0 {
        2
    } else if frames == 0 {
        3
    } else if last != 0 && t >= last && t - last < 2 * hz() {
        1
    } else {
        0
    };
    Sample {
        id,
        serial: get(p),
        frames,
        threads: get(p + THREADS),
        calls: get(p + CALLS),
        total_us: get(p + TOTAL_US),
        last_us: get(p + LAST_US),
        state,
        starts: get(p + STARTS),
        allocated: get(p + ALLOCATED),
        errors: get(p + ERRORS),
    }
}
pub fn known(id: u64) -> bool {
    enabled(id) && get(row(id)) != 0
}
// Only the System address space receives this projection. No kernel
// pointer, program data, command line, model input or process handle.
pub fn project(d: u64) {
    let mut flags = if crate::pulse_io::network() != 0 {
        1u64
    } else {
        0
    };
    if crate::pulse_io::disks() != 0 {
        flags = flags | 2;
    }
    set(d + PULSE_DEVICES, flags | crate::pulse_accel::flags());
    crate::pulse_accel::project(d);
    crate::pulse_history::project(d);
    crate::pulse_resources::policy(d);
    let t = now();
    let mut core = 0u64;
    while core < 4 {
        set(d + PULSE_CPU + core * 8, cpu::core_load(core));
        core = core + 1;
    }
    set(d + PULSE_RESTARTS, watch::restarts(0));
    set(d + PULSE_BLOCKED, watch::blocked());
    set(d + PULSE_WINDOW_US, cpu::window_us());
    set(d + PULSE_ALERTS, watch::pending());
    set(d + PULSE_WATCH, if watch::enabled() { 1 } else { 0 });
    set(d + PULSE_ALERT_ID, watch::last_id());
    set(d + PULSE_REASON, watch::reason());
    set(d + PULSE_MODEL, ai::bytes());
    set(d + PULSE_TOKENS, ai::tokens());
    set(d + PULSE_RATE, ai::rate());
    set(d + PULSE_RUNS, ai::runs());
    set(d + PULSE_MODEL_ID, ai::model());
    set(d + PULSE_WORKERS, ai::workers());
    let mut i = 1u64;
    let mut n = 0u64;
    while i <= LAST && n < PULSE_LIMIT {
        if known(i) {
            let item = sample(i, t);
            let dst = d + PULSE_ROWS + n * PULSE_STRIDE;
            set(dst, item.id);
            set(dst + 8, item.calls);
            set(dst + 16, item.total_us);
            set(dst + 24, item.frames);
            set(dst + 32, item.state);
            set(dst + 40, item.threads);
            set(dst + 48, item.last_us);
            set(dst + 56, item.errors);
            set(dst + 64, cpu::load(i));
            set(dst + 72, watch::restarts(i));
            set(dst + 80, item.serial);
            set(dst + 88, 0);
            crate::pulse_resources::project(d, n, i);
            n = n + 1;
        }
        i = i + 1;
    }
    set(d + PULSE_COUNT, n);
}
