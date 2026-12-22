//! Custom properties are spans in the active HTML or stylesheet. Resolve
//! whole-value var() expressions once, before compiling declarations.
use super::*;

const BINDINGS: u64 = CACHE + 1536;
const TOTAL: u64 = CACHE + 8;
const LIMIT: u64 = 16;
const STRIDE: u64 = 32;
const IMPORTANT: u64 = 1u64 << 32;

fn binding(ui: &App, i: u64) -> u64 {
    ui.d + BINDINGS + i * STRIDE
}
fn named(key: u64, n: u64) -> bool {
    n >= 3
        && n <= 64
        && byte(key) == 45
        && byte(key + 1) == 45
        && selectors::name(key + 2, key + n) == key + n
}
fn lookup(ui: &App, key: u64, n: u64) -> u64 {
    let mut i = 0u64;
    while i < get(ui.d + TOTAL) {
        let at = binding(ui, i);
        if get(at + 8) & 255 == n && same(key, get(at), n, false) {
            return at;
        }
        i = i + 1;
    }
    0
}
pub(super) fn define(ui: &App, key: u64, n: u64, p: u64, len: u64, priority: bool) {
    if !named(key, n) || len > 512 {
        return;
    }
    let mut at = lookup(ui, key, n);
    if at == 0 {
        let count = get(ui.d + TOTAL);
        if count == LIMIT {
            return;
        }
        at = binding(ui, count);
        set(ui.d + TOTAL, count + 1);
        set(at, key);
        set(at + 8, n);
    } else if !priority && get(at + 24) & IMPORTANT != 0 {
        return;
    }
    set(at + 16, p);
    set(at + 24, len | if priority { IMPORTANT } else { 0 });
}
pub(super) struct Value {
    pub(super) p: u64,
    pub(super) n: u64,
}
// When tracing, collect dependencies even in an unused fallback. The only
// supported substitution site is a complete property value. Each fallback
// is a strictly shorter span, never a recursive expansion.
fn expression(ui: &App, mut p: u64, mut n: u64, trace: u64) -> Value {
    while n >= 4 && eq(p, 4, ptr!(b"var(\0")) {
        if n < 8 || n > 512 || byte(p + n - 1) != 41 {
            return Value { p: 0, n: 0 };
        }
        let end = p + n - 1;
        let key = trivia(p + 4, end);
        let comma = scan(key, end, 44, 44);
        let len = tail(key, comma) - key;
        if !named(key, len) {
            return Value { p: 0, n: 0 };
        }
        let at = lookup(ui, key, len);
        if at != 0 {
            if trace != 0 {
                let i = (at - binding(ui, 0)) >> 5;
                set(trace + 8, get(trace + 8) | (1u64 << (8 + i)));
            } else if get(at + 24) != 0 {
                return Value {
                    p: get(at + 16),
                    n: get(at + 24),
                };
            }
        }
        if comma == end {
            return Value { p: 0, n: 0 };
        }
        p = trivia(comma + 1, end);
        n = tail(p, end) - p;
    }
    Value { p, n }
}
pub(super) fn resolve(ui: &App, p: u64, n: u64) -> Value {
    expression(ui, p, n, 0)
}
pub(super) fn finish(ui: &App) {
    let count = get(ui.d + TOTAL);
    let mut i = 0u64;
    while i < count {
        let at = binding(ui, i);
        set(at + 24, get(at + 24) & 0xffffffff);
        expression(ui, get(at + 16), get(at + 24), at);
        i = i + 1;
    }
    // Compute transitive dependencies as 16-bit masks. This catches cycles
    // without recursion and bounds work even for chains of fallback values.
    let mut via = 0u64;
    while via < count {
        let deps = get(binding(ui, via) + 8) >> 8;
        i = 0;
        while i < count {
            let at = binding(ui, i) + 8;
            if get(at) & (1u64 << (8 + via)) != 0 {
                set(at, get(at) | (deps << 8));
            }
            i = i + 1;
        }
        via = via + 1;
    }
    let mut done = 0u64;
    let mut pass = 0u64;
    while pass < count && done != (1u64 << count) - 1 {
        i = 0;
        while i < count {
            let at = binding(ui, i);
            let bit = 1u64 << i;
            let deps = get(at + 8) >> 8;
            if deps & bit != 0 {
                set(at + 24, 0);
                done = done | bit;
            } else if done & bit == 0 && deps & done == deps {
                let v = resolve(ui, get(at + 16), get(at + 24));
                // Inline display: var(--flow) contains no literal layout
                // keyword for the lightweight HTML prepass to notice.
                if eq(v.p, v.n, ptr!(b"grid\0"))
                    || eq(v.p, v.n, ptr!(b"flex\0"))
                    || eq(v.p, v.n, ptr!(b"inline-grid\0"))
                    || eq(v.p, v.n, ptr!(b"inline-flex\0"))
                {
                    layout::enable();
                }
                set(at + 16, v.p);
                set(at + 24, v.n);
                done = done | bit;
            }
            i = i + 1;
        }
        pass = pass + 1;
    }
}
