//! CPU 0 records one summary after all EL0 decoder workers have joined.
//! Keep only counters and sizes in the kernel. No prompt, response, token
//! IDs, vocabulary, filesystem paths or model addresses enter Luma Pulse.
use crate::memory::{read, write};
use crate::paint::div;
use crate::program;

const BASE: u64 = crate::pulse::BASE + 8192;
const RUNS: u64 = BASE;
const TOTAL: u64 = BASE + 8;
const ERRORS: u64 = BASE + 16;
const EMPTY: u64 = BASE + 24;
const ACTIVE: u64 = BASE + 32;
const MODEL: u64 = BASE + 40;
const BYTES: u64 = BASE + 48;
const WORKERS: u64 = BASE + 56;
const TOKENS: u64 = BASE + 64;
const ELAPSED: u64 = BASE + 72;
const RATE: u64 = BASE + 80;
const ROWS: u64 = BASE + 88;
const END: u64 = ROWS + 4 * 8;

// Exclude boot-time model self-tests from the user's session.
pub fn reset() {
    let mut at = BASE;
    while at < END {
        unsafe { write(at, 0) };
        at = at + 8;
    }
}

pub fn runs() -> u64 {
    unsafe { read(RUNS) }
}
pub fn total() -> u64 {
    unsafe { read(TOTAL) }
}
pub fn errors() -> u64 {
    unsafe { read(ERRORS) }
}
pub fn empty() -> u64 {
    unsafe { read(EMPTY) }
}
pub fn active() -> u64 {
    unsafe { read(ACTIVE) }
}
pub fn model() -> u64 {
    if runs() != 0 {
        unsafe { read(MODEL) }
    } else if program::gguf() > 0 {
        2
    } else {
        1
    }
}
pub fn bytes() -> u64 {
    if runs() != 0 {
        unsafe { read(BYTES) }
    } else if program::gguf() > 0 {
        program::gguf()
    } else {
        program::weight_bytes(crate::language_id())
    }
}
pub fn workers() -> u64 {
    if runs() == 0 {
        program::cores()
    } else {
        unsafe { read(WORKERS) }
    }
}
pub fn tokens() -> u64 {
    unsafe { read(TOKENS) }
}
pub fn elapsed_us() -> u64 {
    unsafe { read(ELAPSED) }
}
/// Generated tokens per second in tenths, including prompt evaluation.
pub fn rate() -> u64 {
    unsafe { read(RATE) }
}
pub fn rows(cpu: u64) -> u64 {
    if cpu < 4 {
        unsafe { read(ROWS + 8 * cpu) }
    } else {
        0
    }
}

pub(crate) fn begin(lang: u64, embedded: bool, cores: u64) {
    let external = !embedded && program::gguf() != 0;
    let model = if external {
        2
    } else if lang == program::FLY_MODEL {
        3
    } else if lang == program::SCRIPT_MODEL {
        4
    } else {
        1
    };
    let size = if external {
        program::gguf()
    } else {
        program::weight_bytes(lang)
    };
    crate::pulse_watch::profile(crate::app_abi::LM, lang, cores);
    unsafe {
        write(RUNS, runs() + 1);
        write(MODEL, model);
        write(BYTES, size);
        write(WORKERS, cores);
        let mut at = TOKENS;
        while at < END {
            write(at, 0);
            at = at + 8;
        }
        write(ACTIVE, 1);
    }
}

// A rejected launch leaves elapsed time, token and row counters at zero.
// Empty output can also mean the input had no known words. Do not treat
// such abstentions as a process failure.
pub(crate) fn finish(ticks: u64, hz: u64, generated: u64, failed: bool, dispatch_failed: bool) {
    let failed = failed || generated > 64;
    unsafe {
        if hz != 0 && ticks != 0 {
            let seconds = div(ticks, hz);
            let part = div((ticks - seconds * hz) * 1000000, hz);
            write(ELAPSED, seconds * 1000000 + part);
            let mut cpu = 0u64;
            while cpu < workers() && cpu < 4 {
                write(ROWS + cpu * 8, crate::language::rows(cpu));
                cpu = cpu + 1;
            }
        }
        // EL0 is allowed to supply only a bounded count. It cannot
        // select which counter to update or alter the kernel timer.
        if failed {
            write(ERRORS, errors() + 1);
        } else if generated == 0 {
            write(EMPTY, empty() + 1);
        } else {
            write(TOKENS, generated);
            write(TOTAL, total() + generated);
            if ticks != 0 {
                write(RATE, div(generated * hz * 10 + (ticks >> 1), ticks));
            }
        }
        write(ACTIVE, 0);
    }
    // Program::run_inner already accounts for traps and deadlines.
    if !dispatch_failed {
        crate::pulse::ai_finished(elapsed_us(), failed);
    }
}
