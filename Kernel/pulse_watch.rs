//! LumaFLY observes completed CPU 0 dispatches. Retain only timing and
//! outcome counters in a dedicated EL1 page. No commands, paths or prompts.
use crate::ensure;
use crate::memory::{read, write};

const BASE: u64 = crate::pulse::BASE + 4096;
const ON: u64 = BASE;
const PENDING: u64 = BASE + 8;
const TOP: u64 = BASE + 16;
const SIGNAL: u64 = BASE + 24;
const ROLES: u64 = crate::pulse::LAST;
const MODEL: u64 = crate::app_abi::LM;
const INTERACTIVE: u64 = crate::pulse::EXTERNAL;

// One record per role. Slot zero is always empty, including after ack.
const TABLE: u64 = BASE + 64;
const WIDTH: u64 = 80;
const SAMPLES: u64 = 0;
const AVERAGE: u64 = 8;
const SLOW: u64 = 16;
const FAILURES: u64 = 24;
const LATCH: u64 = 32;
const ALERT: u64 = 40;
const OBSERVED: u64 = 48;
const EXPECTED: u64 = 56;
const KIND: u64 = 64;
const INSTANCE: u64 = 72;

const LATENCY: u64 = 1;
const REPEATED: u64 = 2;
const TIMEOUT: u64 = 3;
const FAULT: u64 = 4;
const WARMUP: u64 = 8;
const STREAK: u64 = 3;

// Keep the rolling relaunch limit separate from warning state. Neither
// acknowledging an alert nor a new script serial can refill this budget.
const RECOVERY: u64 = BASE + 2048;
const PREVIOUS: u64 = 0;
const LATEST: u64 = 8;
const RESTARTS: u64 = 16;
const BLOCKED: u64 = 24;
const TOTAL: u64 = RECOVERY;
const STOPPED: u64 = RECOVERY + 8;
fn history(id: u64) -> u64 {
    RECOVERY + 32 * id
}
pub fn desktop_role(id: u64) -> bool {
    use crate::app_abi::*;
    (id >= NOTES && id <= LUMA)
        || id == WEB_PROCESS
        || id == SCRIPT_A_PROCESS
        || id == SCRIPT_B_PROCESS
}
fn reserve(id: u64, now: u64, window: u64) -> bool {
    if !enabled() || !desktop_role(id) {
        return false;
    }
    let p = history(id);
    let older = get(p + PREVIOUS);
    if get(p + BLOCKED) != 0 || (older != 0 && now - older < window) {
        restart_failed(id);
        return false;
    }
    set(p + PREVIOUS, get(p + LATEST));
    set(p + LATEST, now);
    true
}
pub fn allow_restart(id: u64) -> bool {
    reserve(id, crate::pulse::now(), 60 * crate::pulse::hz())
}
pub fn restarted(id: u64) {
    count_restart(id);
    set(SIGNAL, 1);
}
// A manual launch is already visible to the requesting user. It does
// not raise an automatic recovery notification or spend a retry.
pub fn count_restart(id: u64) {
    let p = history(id) + RESTARTS;
    set(p, get(p) + 1);
    set(TOTAL, get(TOTAL) + 1);
}
pub fn restart_failed(id: u64) {
    let p = history(id) + BLOCKED;
    if get(p) == 0 {
        set(p, 1);
        set(STOPPED, get(STOPPED) + 1);
        set(SIGNAL, 1);
    }
}
pub fn restarts(id: u64) -> u64 {
    if id == 0 {
        get(TOTAL)
    } else {
        get(history(id) + RESTARTS)
    }
}
pub fn blocked() -> u64 {
    get(STOPPED)
}

fn get(addr: u64) -> u64 {
    unsafe { read(addr) }
}
fn set(addr: u64, value: u64) {
    unsafe {
        write(addr, value);
    }
}
fn slot(id: u64) -> u64 {
    TABLE + id * WIDTH
}
fn reset() {
    let mut at = BASE;
    while at < slot(ROLES + 1) {
        set(at, 0);
        at = at + 8;
    }
}
pub fn init() {
    reset();
    crate::vault::clear(RECOVERY, 32 * (ROLES + 1));
    set(ON, 1);
}
pub fn enabled() -> bool {
    get(ON) == 1
}
// A reused role can run a different decoder, script or external program.
// Keep outstanding notifications, but never mix failure streaks or train
// a latency baseline on the previous occupant's timings.
pub fn profile(id: u64, kind: u64, instance: u64) {
    if !enabled() || id == 0 || id > ROLES {
        return;
    }
    let p = slot(id);
    if get(p + KIND) != kind || get(p + INSTANCE) != instance {
        set(p + KIND, kind);
        set(p + INSTANCE, instance);
        set(p + SAMPLES, 0);
        set(p + AVERAGE, 0);
        set(p + SLOW, 0);
        set(p + FAILURES, 0);
        set(p + LATCH, 0);
    }
}
pub fn set_enabled(on: bool) {
    if !on {
        reset();
    } else if !enabled() {
        set(ON, 1);
    }
}

pub fn pending() -> u64 {
    get(PENDING)
}
// Prefer the strongest outstanding alert. Break ties by recency.
pub fn last_id() -> u64 {
    get(TOP)
}
pub fn reason_for(id: u64) -> u64 {
    if id > ROLES {
        0
    } else {
        get(slot(id) + ALERT)
    }
}
pub fn reason() -> u64 {
    reason_for(last_id())
}
pub fn elapsed_us() -> u64 {
    get(slot(last_id()) + OBSERVED)
}
pub fn baseline_us() -> u64 {
    get(slot(last_id()) + EXPECTED)
}
// Multiple changes before the next UI poll produce a single wakeup.
pub fn notice() -> bool {
    if get(SIGNAL) == 0 {
        return false;
    }
    set(SIGNAL, 0);
    true
}
pub fn ack() {
    set(PENDING, 0);
    set(TOP, 0);
    set(SIGNAL, 0);
    let mut id = 1u64;
    while id <= ROLES {
        let p = slot(id);
        set(p + ALERT, 0);
        set(p + OBSERVED, 0);
        set(p + EXPECTED, 0);
        id = id + 1;
    }
}

// Report an incident once. Only a higher severity may interrupt again
// before recovery. An acknowledgement does not disable this suppression.
fn alarm(id: u64, code: u64, us: u64) {
    let p = slot(id);
    if code <= get(p + LATCH) {
        return;
    }
    set(p + LATCH, code);
    let previous = get(p + ALERT);
    if code <= previous {
        return;
    }
    if previous == 0 {
        set(PENDING, pending() + 1);
    }
    if code >= reason() {
        set(TOP, id);
    }
    set(p + ALERT, code);
    set(p + OBSERVED, us);
    set(p + EXPECTED, get(p + AVERAGE));
    set(SIGNAL, 1);
}

// All counters saturate at their decision threshold. Compute the EWMA
// from a difference so even a maximum-width elapsed time cannot wrap.
fn streak(addr: u64) -> bool {
    let n = get(addr);
    if n < STREAK {
        set(addr, n + 1);
    }
    n >= STREAK - 1
}
fn learn(p: u64, us: u64) {
    let n = get(p + SAMPLES);
    if n < WARMUP {
        set(p + SAMPLES, n + 1);
    }
    let old = get(p + AVERAGE);
    let sample = if us == 0 { 1 } else { us };
    let next = if n == 0 {
        sample
    } else if sample >= old {
        old + ((sample - old) >> 3)
    } else {
        old - ((old - sample) >> 3)
    };
    set(p + AVERAGE, next);
}

pub fn observe(id: u64, elapsed_us: u64, failed: bool, timed_out: bool, hard_fault: bool) {
    if id == 0 || id > ROLES || !enabled() {
        return;
    }
    let p = slot(id);
    if failed || timed_out || hard_fault {
        set(p + SLOW, 0);
        let repeated = streak(p + FAILURES);
        if hard_fault {
            alarm(id, FAULT, elapsed_us);
        } else if timed_out {
            alarm(id, TIMEOUT, elapsed_us);
        } else if repeated {
            alarm(id, REPEATED, elapsed_us);
        }
        return;
    }
    set(p + FAILURES, 0);
    // CLI sessions include user think time. Model requests have a higher
    // floor. Never train the reference on failures or latency outliers.
    let floor = if id == MODEL { 2_000_000 } else { 50_000 };
    if id != INTERACTIVE
        && get(p + SAMPLES) >= WARMUP
        && elapsed_us >= floor
        && (elapsed_us >> 2) >= get(p + AVERAGE)
    {
        if streak(p + SLOW) {
            alarm(id, LATENCY, elapsed_us);
        }
        return;
    }
    set(p + SLOW, 0);
    set(p + LATCH, 0);
    learn(p, elapsed_us);
}

fn successes(id: u64, us: u64, count: u64) {
    let mut i = 0u64;
    while i < count {
        observe(id, us, false, false, false);
        i = i + 1;
    }
}

// Boot checks use synthetic timings. Discard all samples before exposing
// the watcher to real dispatches.
pub fn test() {
    init();
    let max = 0xffff_ffff_ffff_ffffu64;
    observe(0, 7, true, true, true);
    observe(max, 7, true, true, true);
    successes(1, 10_000, WARMUP);
    successes(1, 50_000, 2);
    successes(1, 10_000, 1);
    successes(1, 50_000, 2);
    ensure(pending() == 0 && !notice(), 0xd60);
    successes(1, 50_000, 1);
    ensure(
        pending() == 1
            && last_id() == 1
            && reason() == LATENCY
            && elapsed_us() == 50_000
            && baseline_us() == 10_000
            && notice()
            && !notice(),
        0xd61,
    );
    ack();
    successes(1, 90_000, 5);
    ensure(
        pending() == 0 && !notice() && reason() == 0 && elapsed_us() == 0,
        0xd62,
    );
    successes(1, 10_000, 1);
    successes(1, 50_000, 3);
    ensure(notice() && pending() == 1, 0xd63);
    observe(1, 3, true, false, false);
    successes(1, 10_000, 1);
    observe(1, 3, true, false, false);
    observe(1, 3, true, false, false);
    ensure(!notice(), 0xd64);
    observe(1, 3, true, false, false);
    ensure(notice() && reason() == REPEATED && pending() == 1, 0xd65);
    observe(1, 12, true, true, false);
    ensure(notice() && reason() == TIMEOUT && pending() == 1, 0xd66);
    observe(1, 13, true, false, true);
    observe(ROLES, 14, true, true, false);
    ensure(
        notice()
            && !notice()
            && reason() == FAULT
            && pending() == 2
            && last_id() == 1
            && elapsed_us() == 13
            && reason_for(ROLES) == TIMEOUT,
        0xd67,
    );
    set_enabled(false);
    observe(1, 10, true, true, true);
    ensure(!enabled() && pending() == 0 && !notice(), 0xd68);
    set_enabled(true);
    successes(INTERACTIVE, 0, WARMUP);
    successes(INTERACTIVE, max, 4);
    successes(MODEL, 0, WARMUP);
    successes(MODEL, 1_000_000, 4);
    successes(2, max, WARMUP + 4);
    ensure(pending() == 0 && !notice(), 0xd69);
    successes(MODEL, 2_000_000, 3);
    ensure(reason_for(MODEL) == LATENCY && baseline_us() > 0, 0xd6a);
    ack();
    ensure(!notice() && baseline_us() == 0, 0xd6b);
    profile(INTERACTIVE, 1, 1);
    observe(INTERACTIVE, 1, true, false, false);
    observe(INTERACTIVE, 1, true, false, false);
    profile(INTERACTIVE, 1, 2);
    observe(INTERACTIVE, 1, true, false, false);
    ensure(pending() == 0, 0xd6c);
    profile(INTERACTIVE, 1, 2);
    observe(INTERACTIVE, 1, true, false, false);
    observe(INTERACTIVE, 1, true, false, false);
    profile(INTERACTIVE, 2, 2);
    ensure(pending() == 1 && reason() == REPEATED, 0xd6d);
    ensure(
        !reserve(INTERACTIVE, 10, 60)
            && !reserve(MODEL, 10, 60)
            && !reserve(0, 10, 60)
            && !reserve(9, 10, 60),
        0xd6e,
    );
    ensure(
        reserve(1, 10, 60) && reserve(1, 11, 60) && reserve(1, 70, 60),
        0xd6f,
    );
    restarted(1);
    ack();
    set_enabled(false);
    ensure(!reserve(1, 70, 60) && !reserve(2, 70, 60), 0xd70);
    set_enabled(true);
    ensure(
        !reserve(1, 70, 60)
            && !reserve(1, 180, 60)
            && reserve(2, 70, 60)
            && blocked() == 1
            && restarts(1) == 1
            && restarts(0) == 1,
        0xd71,
    );
    restart_failed(2);
    restart_failed(2);
    ensure(blocked() == 2, 0xd72);
    set_enabled(false);
}
