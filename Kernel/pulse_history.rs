//! Bounded session history, written and read on CPU 0 at SMP safe points.
//! Each interval stores three parts-per-million readings and four I/O rates.
//! Preserve short decoder bursts even when the displayed percent rounds to zero.
use crate::app_abi::*;
use crate::{ensure, memory, paint::div, pulse, vault};

const PAGE: u64 = pulse::BASE + 4 * 4096;
const HEAD: u64 = PAGE;
const COUNT: u64 = PAGE + 8;
const SPAN: u64 = PAGE + 16;
const RECORDS: u64 = PAGE + 64;
const WIDTH: u64 = 64;
const LIMIT: u64 = 60;
const FULL: u64 = 1_000_000;

fn get(p: u64) -> u64 {
    unsafe { memory::read(p) }
}
fn set(p: u64, n: u64) {
    unsafe { memory::write(p, n) }
}
pub fn count() -> u64 {
    get(COUNT)
}
pub fn span() -> u64 {
    get(SPAN)
}
fn wrap(n: u64) -> u64 {
    if n >= LIMIT {
        n - LIMIT
    } else {
        n
    }
}
fn position(i: u64) -> u64 {
    RECORDS + wrap(get(HEAD) + i) * WIDTH
}
pub fn duration(i: u64) -> u64 {
    if i < count() {
        get(position(i))
    } else {
        0
    }
}
pub fn value(i: u64, series: u64) -> u64 {
    if series < 7 && i < count() {
        get(position(i) + 8 + series * 8)
    } else {
        0
    }
}
pub fn latest(series: u64) -> u64 {
    let n = count();
    if n == 0 {
        0
    } else {
        value(n - 1, series)
    }
}
pub fn peak(series: u64) -> u64 {
    let mut m = 0u64;
    let mut i = 0u64;
    while i < count() {
        let v = value(i, series);
        if v > m {
            m = v;
        }
        i = i + 1;
    }
    m
}
pub fn ratio(mut used: u64, mut total: u64) -> u64 {
    if total == 0 || used == 0 {
        return 0;
    }
    if used >= total {
        return FULL;
    }
    while total > (1u64 << 43) {
        used = used >> 1;
        total = total >> 1;
    }
    let n = div(used * FULL + (total >> 1), total);
    if n == 0 {
        1
    } else {
        n
    }
}
pub fn record(elapsed: u64, busy: u64, ram_ppm: u64, ai: u64) {
    if elapsed == 0 {
        return;
    }
    let n = count();
    let dst = position(n);
    let mut us = span();
    if n == LIMIT {
        us = us - get(dst);
        set(HEAD, wrap(get(HEAD) + 1));
    } else {
        set(COUNT, n + 1);
    }
    let dt = pulse::micros(elapsed);
    set(dst, dt);
    set(dst + 8, ratio(busy, elapsed * 4));
    set(dst + 16, ram_ppm);
    set(dst + 24, ratio(ai, elapsed * 4));
    let mut i = 0u64;
    while i < 4 {
        set(dst + 32 + 8 * i, crate::pulse_io::rate(i));
        i = i + 1;
    }
    set(SPAN, us + dt);
}
pub fn project(d: u64) {
    let mut i = 0u64;
    while i < 4 {
        set(d + PULSE_IO_RATES + 8 * i, crate::pulse_io::rate(i));
        set(d + PULSE_IO_TOTALS + 8 * i, crate::pulse_io::bytes(i));
        set(d + PULSE_IO_PEAKS + 8 * i, peak(3 + i));
        i = i + 1;
    }
    set(d + PULSE_POINTS, count());
    set(d + PULSE_SPAN, div(span() + 500000, FULL));
    let mut tiny = 0u64;
    let mut s = 0u64;
    while s < 3 {
        let now = latest(s);
        if now > 0 && now < 1000 {
            tiny = tiny | (1u64 << s);
        }
        set(d + PULSE_VALUES + s * 8, div(now + 500, 1000));
        let high = peak(s);
        if high > 0 && high < 1000 {
            tiny = tiny | (1u64 << (8 + s));
        }
        set(d + PULSE_PEAKS + s * 8, div(high + 500, 1000));
        s = s + 1;
    }
    set(d + PULSE_TINY, tiny);
}
pub fn reset() {
    vault::clear(PAGE, 4096);
}
pub fn init() {
    reset();
    let t = pulse::hz();
    record(0, 0, 0, 0);
    ensure(
        count() == 0 && latest(0) == 0 && RECORDS + LIMIT * WIDTH <= PAGE + 4096,
        0xda0,
    );
    record(t, t * 2, ratio(5, 10), t);
    ensure(
        count() == 1
            && span() == FULL
            && latest(0) == 500000
            && latest(1) == 500000
            && latest(2) == 250000,
        0xda1,
    );
    let mut i = 1u64;
    while i <= LIMIT + 2 {
        record(t, 0, i, 0);
        i = i + 1;
    }
    ensure(
        count() == LIMIT
            && span() == LIMIT * FULL
            && value(0, 1) == 3
            && latest(1) == 62
            && value(0, 7) == 0
            && peak(2) == 0
            && value(LIMIT, 0) == 0,
        0xda2,
    );
    record(3 * t, 12 * t, FULL, 1);
    ensure(
        duration(59) == 3 * FULL
            && span() == 62 * FULL
            && peak(0) == FULL
            && latest(1) == FULL
            && latest(2) > 0,
        0xda3,
    );
    reset();
}
