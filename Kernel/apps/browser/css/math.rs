//! Compile relative CSS widths once per document. Leaves are the same
//! fixed or percentage lengths used by geometry. Only numeric values enter
//! the shared page. Repeated inline styles reuse immutable expressions.
use super::*;

const START: u64 = WEB_BASE + (WEB_MATH - WEB_EXTRA) * 4096;
const REF: u64 = 4097;
const SLOTS: u64 = 512;
const PLUS: u64 = 1;
const MINUS: u64 = 2;
const LESS: u64 = 3;
const MORE: u64 = 4;
const CLAMP: u64 = 5;
const DEPTH: u64 = 3;

pub(super) fn parse(p: u64, n: u64) -> u64 {
    if n > 192 {
        return INVALID;
    }
    argument(p, p + n, DEPTH)
}

fn argument(p: u64, end: u64, depth: u64) -> u64 {
    let p = skip(p, end);
    let end = trim(p, end);
    if end == p {
        return INVALID;
    }
    if byte(end - 1) != 41 {
        return scalar(p, end - p);
    }
    if depth == 0 || p + 7 > end {
        return INVALID;
    }
    let stop = end - 1;
    let mut op = if eq(p, 4, ptr!(b"min(\0")) {
        LESS
    } else if eq(p, 4, ptr!(b"max(\0")) {
        MORE
    } else if eq(p, 5, ptr!(b"calc(\0")) {
        PLUS
    } else if eq(p, 6, ptr!(b"clamp(\0")) {
        CLAMP
    } else {
        return INVALID;
    };
    let start = p + if op == CLAMP {
        6
    } else if op == PLUS {
        5
    } else {
        4
    };
    let middle = if op == PLUS {
        let at = scan(start, stop, 43, 45);
        if at <= start || at + 1 >= stop || !space(byte(at - 1)) || !space(byte(at + 1)) {
            return INVALID;
        }
        if byte(at) == 45 {
            op = MINUS;
        }
        at
    } else {
        scan(start, stop, 44, 44)
    };
    if middle == stop {
        return INVALID;
    }
    let last = if op == CLAMP {
        scan(middle + 1, stop, 44, 44)
    } else {
        stop
    };
    if op == CLAMP && last == stop {
        return INVALID;
    }
    let a = argument(start, middle, depth - 1);
    let b = argument(middle + 1, last, depth - 1);
    let c = if op == CLAMP {
        argument(last + 1, stop, depth - 1)
    } else {
        0
    };
    if a >= INVALID || b >= INVALID || c >= INVALID {
        return INVALID;
    }
    let word = a | (b << 16) | (c << 32) | (op << 48);
    let hash = (a * 73 + b * 29 + c * 43 + op * 7) & (SLOTS - 1);
    let mut i = 0u64;
    while i < 16 {
        let slot = (hash + i) & (SLOTS - 1);
        let at = START + slot * 8;
        let old = get(at);
        if old == 0 || old == word {
            set(at, word);
            return REF + slot;
        }
        i = i + 1;
    }
    INVALID
}

// Keep negatives inside a nested calculation. Three binary additions of
// the largest legal inputs leave ample headroom on either side of ZERO.
const ZERO: u64 = 1 << 24;
fn eval(raw: u64, space: u64, depth: u64) -> u64 {
    if raw < REF {
        return ZERO + raw;
    }
    if raw & FR != 0 {
        return ZERO + div(space * (raw & 32767), 100);
    }
    if raw >= REF + SLOTS || depth == 0 {
        return ZERO;
    }
    let word = get(START + (raw - REF) * 8);
    let left = eval(word & 65535, space, depth - 1);
    let right = eval((word >> 16) & 65535, space, depth - 1);
    match word >> 48 {
        PLUS => left + right - ZERO,
        MINUS => left + ZERO - right,
        LESS => min(left, right),
        MORE => {
            if left > right {
                left
            } else {
                right
            }
        }
        CLAMP => {
            let cap = eval((word >> 32) & 65535, space, depth - 1);
            let preferred = min(right, cap);
            if left > preferred {
                left
            } else {
                preferred
            }
        }
        _ => ZERO,
    }
}

pub(super) fn resolve(raw: u64, space: u64) -> u64 {
    let v = eval(raw, space, DEPTH);
    if v <= ZERO {
        0
    } else {
        min(v - ZERO, space)
    }
}
