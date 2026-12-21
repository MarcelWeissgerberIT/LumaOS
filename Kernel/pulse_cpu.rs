//! Guest CPU accounting from the ARM generic counter. Context-entry and
//! return stamps bracket each EL0 slice, including preemption and traps.
//! Each core owns a separate lane. CPU 0 samples at kernel safe points,
//! after the SMP acquire of DONE, never while a worker can change its lane.
use crate::memory::{read, write};
use crate::paint::div;
use crate::pulse::{hz, micros, now, BASE, LAST};

const CPU: u64 = BASE + 3 * 4096;
const START: u64 = CPU + 2048;
const WINDOW: u64 = START + 8;
const PERIOD: u64 = START + 16;
// CPU 0 records the combined counter at creation. Reused roles keep
// their totals, but a new serial only inherits time it actually earned.
const INSTANCES: u64 = START + 64;
fn instance(role: u64) -> u64 {
    INSTANCES + role * 32
}
fn sum(role: u64) -> u64 {
    unsafe { read(lane(0, role)) + read(lane(1, role)) + read(lane(2, role)) + read(lane(3, role)) }
}
pub fn created(role: u64) {
    let p = instance(role);
    unsafe {
        let at = sum(role);
        write(p, at);
        write(p + 8, at);
        write(p + 16, 0);
    }
}
pub fn instance_us(role: u64) -> u64 {
    micros(sum(role) - unsafe { read(instance(role)) })
}
pub fn instance_load(role: u64) -> u64 {
    unsafe { read(instance(role) + 16) }
}
// In each lane, slot zero counts WFI/WFE idle ticks on CPU 0 and
// dispatched job ticks on the other cores. Slots 1..13 belong to EL0.
fn lane(core: u64, role: u64) -> u64 {
    CPU + core * 512 + role * 8
}
fn add(at: u64, ticks: u64) {
    unsafe { write(at, read(at) + ticks) }
}
pub fn idle(start: u64) {
    add(CPU, now() - start);
}
pub fn job(core: u64, start: u64) {
    add(lane(core, 0), now() - start);
}
pub fn charge(core: u64, role: u64, ticks: u64) {
    if role > 0 && role <= LAST && core < 4 {
        add(lane(core, role), ticks);
    }
}
pub fn user_us(core: u64, role: u64) -> u64 {
    micros(unsafe { read(lane(core, role)) })
}
pub fn window_us() -> u64 {
    micros(unsafe { read(WINDOW) })
}
pub fn core_load(core: u64) -> u64 {
    unsafe { read(lane(core, 0) + 256) }
}
pub fn load(role: u64) -> u64 {
    unsafe { read(lane(0, role) + 256) }
}
// A single core is 100.0%. Scale both terms before multiplying for
// exceptionally long intervals. Round once after summing all workers.
pub fn percent(mut ticks: u64, mut elapsed: u64) -> u64 {
    if elapsed == 0 || ticks == 0 {
        return 0;
    }
    while ticks > 0x003f_ffff_ffff_ffff || elapsed > 0x003f_ffff_ffff_ffff {
        ticks = ticks >> 1;
        elapsed = elapsed >> 1;
    }
    div(ticks * 1000 + (elapsed >> 1), elapsed)
}
fn diff(p: u64) -> u64 {
    unsafe {
        let total = read(p);
        let before = read(p + 128);
        write(p + 128, total);
        total - before
    }
}
fn sample(end: u64, peak: u64) {
    let elapsed = end - unsafe { read(START) };
    if elapsed < unsafe { read(PERIOD) } || elapsed == 0 {
        return;
    }
    unsafe {
        write(START, end);
        write(WINDOW, elapsed);
        let mut busy_total = 0u64;
        let mut ai_total = 0u64;
        let mut core = 0u64;
        while core < 4 {
            let at = lane(core, 0);
            let raw = diff(at);
            // A skewed virtual counter must never turn telemetry into a
            // kernel failure. Bound a sample to the available core time.
            let ticks = if raw > elapsed { elapsed } else { raw };
            let busy = if core != 0 { ticks } else { elapsed - ticks };
            busy_total = busy_total + busy;
            write(at + 256, percent(busy, elapsed));
            core = core + 1;
        }
        let mut id = 1u64;
        while id <= LAST {
            let mut used = 0u64;
            core = 0;
            while core < 4 {
                let part = diff(lane(core, id));
                used = used + if part > elapsed { elapsed } else { part };
                core = core + 1;
            }
            write(lane(0, id) + 256, percent(used, elapsed));
            if id == crate::app_abi::LM || id == crate::pulse::INTENT {
                ai_total = ai_total + used;
            }
            let p = instance(id);
            let total = sum(id);
            let delta = total - read(p + 8);
            write(p + 8, total);
            write(
                p + 16,
                percent(if delta < used { delta } else { used }, elapsed),
            );
            id = id + 1;
        }
        crate::pulse_history::record(elapsed, busy_total, peak, ai_total);
    }
}
pub fn poll(frames: &mut crate::memory::Frames) {
    let end = now();
    if end - unsafe { read(START) } >= unsafe { read(PERIOD) } {
        crate::pulse_io::sample(end - unsafe { read(START) });
        crate::pulse_accel::sample();
        crate::pulse_resources::sample(end - unsafe { read(START) }, frames.free);
        let used = crate::pulse_ram::sample(frames.peak_used());
        sample(
            end,
            crate::pulse_history::ratio(used, crate::pulse_ram::total()),
        );
        crate::pulse_opt::sample(frames.free);
    }
}
fn clear(at: u64, period: u64) {
    crate::vault::clear(CPU, 4096);
    unsafe {
        write(PERIOD, period);
        write(START, at);
    }
}
pub fn init() {
    crate::pulse_history::init();
    // A deterministic two-window check, including a parallel process,
    // a partial interval, unattributed kernel work and idle decay.
    clear(10, 1000);
    add(CPU, 250);
    add(lane(1, 0), 900);
    add(lane(2, 0), 750);
    charge(0, 6, 600);
    created(6);
    charge(1, 6, 800);
    charge(2, 6, 750);
    charge(0, 2, 100);
    sample(1009, 0);
    crate::ensure(load(6) == 0, 0xd74);
    sample(1010, 100);
    crate::ensure(
        core_load(0) == 750
            && core_load(1) == 900
            && core_load(2) == 750
            && core_load(3) == 0
            && load(6) == 2150
            && instance_load(6) == 1550
            && crate::pulse_history::latest(0) == 600000
            && crate::pulse_history::latest(2) == 537500
            && load(2) == 100,
        0xd75,
    );
    add(CPU, 1500);
    sample(2510, 1);
    crate::ensure(
        core_load(0) == 0
            && core_load(1) == 0
            && load(6) == 0
            && percent(4000, 1000) == 4000
            && crate::pulse_history::latest(0) == 0
            && crate::pulse_history::latest(2) == 0,
        0xd76,
    );
    crate::pulse_history::reset();
    crate::pulse_io::rebase();
    clear(now(), hz());
}
