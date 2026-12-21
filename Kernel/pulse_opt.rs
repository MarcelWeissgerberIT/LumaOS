//! LumaFLY adapts optional work at completed Pulse intervals on CPU 0.
//! The dominant role is diagnostic only. Never change app scheduling,
//! terminate a task, or defer a required I/O operation on this signal.
use crate::{
    lumadb, memory, pulse, pulse_cpu as cpu, pulse_history, pulse_io as io,
    pulse_resources as resources,
};

const BASE: u64 = pulse::BASE + 9 * 4096;
const MODE: u64 = BASE;
const REASON: u64 = BASE + 8;
const ROLE: u64 = BASE + 16;
const SERIAL: u64 = BASE + 24;
const ACTIONS: u64 = BASE + 32;
const CANDIDATE: u64 = BASE + 40;
const HIGH: u64 = BASE + 48;
const QUIET: u64 = BASE + 56;
const BALANCED: u64 = 1;
const PRESSURE: u64 = 2;
const CPU: u64 = 1;
const RAM: u64 = 2;
const NETWORK: u64 = 3;
const DISK: u64 = 4;
const MAX: u64 = 0xffff_ffff_ffff_ffff;

fn get(p: u64) -> u64 {
    unsafe { memory::read(p) }
}
fn set(p: u64, n: u64) {
    unsafe { memory::write(p, n) }
}
pub fn mode() -> u64 {
    get(MODE)
}
pub fn reason() -> u64 {
    get(REASON)
}
pub fn target() -> u64 {
    let id = get(ROLE);
    if !pulse::known(id) || pulse::sample(id, 0).serial != get(SERIAL) {
        return 0;
    }
    // A replacement may have started before the interval was sampled.
    // Never attribute earlier instances' work to an idle replacement.
    let contributed = match reason() {
        CPU => cpu::instance_load(id) > 0,
        RAM => resources::current(id) > 0,
        NETWORK => resources::rate(id, io::RX) > 0 || resources::rate(id, io::TX) > 0,
        DISK => resources::rate(id, io::READ) > 0 || resources::rate(id, io::WRITE) > 0,
        _ => false,
    };
    if contributed {
        id
    } else {
        0
    }
}
pub fn actions() -> u64 {
    get(ACTIONS)
}
fn reset(mode: u64) {
    set(MODE, mode);
    set(REASON, 0);
    set(ROLE, 0);
    set(SERIAL, 0);
    set(CANDIDATE, 0);
    set(HIGH, 0);
    set(QUIET, 0);
}
pub fn init() {
    crate::vault::clear(BASE, 4096);
    reset(BALANCED);
}
pub fn set_enabled(on: bool) {
    if !on {
        reset(0);
    } else if mode() == 0 {
        reset(BALANCED);
    }
}

// Count work actually reduced, never a recommendation or a busy sample.
pub fn spared() {
    if mode() == PRESSURE && actions() < MAX {
        set(ACTIONS, actions() + 1);
    }
}
pub fn refresh_period(normal_ticks: u64) -> u64 {
    if mode() == PRESSURE {
        normal_ticks * 2
    } else {
        normal_ticks
    }
}
pub fn pace_copy() -> bool {
    mode() == PRESSURE
}

fn add(a: u64, b: u64) -> u64 {
    if b > MAX - a {
        MAX
    } else {
        a + b
    }
}
struct Demand {
    total: u64,
    largest: u64,
    role: u64,
}
impl Demand {
    fn empty() -> Self {
        Self {
            total: 0,
            largest: 0,
            role: 0,
        }
    }
    fn include(&mut self, id: u64, amount: u64) {
        self.total = add(self.total, amount);
        if amount > self.largest {
            self.largest = amount;
            self.role = id;
        }
    }
}

fn observe(signal: u64, id: u64) {
    if signal == 0 {
        set(HIGH, 0);
        if mode() == PRESSURE {
            set(QUIET, get(QUIET) + 1);
            if get(QUIET) >= 4 {
                reset(BALANCED);
            }
        }
        return;
    }
    set(QUIET, 0);
    if mode() != PRESSURE {
        if get(CANDIDATE) != signal {
            set(CANDIDATE, signal);
            set(HIGH, 0);
        }
        set(HIGH, get(HIGH) + 1);
        if get(HIGH) < 3 {
            return;
        }
        set(MODE, PRESSURE);
    }
    set(REASON, signal);
    set(ROLE, id);
    set(
        SERIAL,
        if id == 0 {
            0
        } else {
            pulse::sample(id, 0).serial
        },
    );
}

pub fn sample(free_frames: u64) {
    if mode() == 0 {
        return;
    }
    let mut cpu_time = Demand::empty();
    let mut resident = Demand::empty();
    let mut disk = Demand::empty();
    let mut network = Demand::empty();
    // Aggregate the completed interval across short-lived instances,
    // excluding system I/O and EL1 time. Only live allocations cost RAM.
    let mut id = 1u64;
    while id <= pulse::LAST {
        if pulse::known(id) {
            cpu_time.include(id, cpu::load(id));
            resident.include(id, resources::current(id));
            network.include(
                id,
                add(
                    resources::session_rate(id, io::RX),
                    resources::session_rate(id, io::TX),
                ),
            );
            disk.include(
                id,
                add(
                    resources::session_rate(id, io::READ),
                    resources::session_rate(id, io::WRITE),
                ),
            );
        }
        id = id + 1;
    }

    // The small allocator can run low long before physical RAM does.
    // Do not attribute kernel pressure to a tiny desktop process.
    // Apply the release threshold only to the current source. Recovery
    // from a CPU burst must not turn a modest transfer into disk pressure.
    let active = reason();
    let low = if active == RAM { 6144 } else { 4096 };
    let used = if active == RAM { 800_000 } else { 900_000 };
    if free_frames <= low || pulse_history::latest(1) >= used {
        observe(
            RAM,
            if resident.largest >= 4 << 20 {
                resident.role
            } else {
                0
            },
        );
        return;
    }

    // CPU units are tenths of a percent of one core. Throughput alone
    // is not contention: require concurrent copy work or a busy CPU 0.
    let busy = cpu::core_load(0);
    let copying = lumadb::phase() == 1 || lumadb::phase() == 2;
    let disk_limit = if active == DISK { 16 << 20 } else { 32 << 20 };
    let net_limit = if active == NETWORK { 4 << 20 } else { 8 << 20 };
    let core_limit = if active == CPU { 600 } else { 850 };
    let all_limit = if active == CPU { 2200 } else { 3000 };
    if disk.total >= disk_limit && (copying || busy >= if active == DISK { 450 } else { 650 }) {
        observe(DISK, disk.role);
    } else if network.total >= net_limit
        && (copying || busy >= if active == NETWORK { 450 } else { 650 })
    {
        observe(NETWORK, network.role);
    } else if (busy >= core_limit && cpu_time.total >= core_limit) || cpu_time.total >= all_limit {
        observe(CPU, cpu_time.role);
    } else {
        observe(0, 0);
    }
}
