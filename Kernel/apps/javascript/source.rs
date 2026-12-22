//! Shared policy for discovering and executing classic script tags.
//! Attribute scanning and source spans stay in EL0. Only the resource
//! service may resolve, authorize or fetch a discovered URL.
use super::*;

const INLINE: u64 = 1u64 << 32;
const DEFER: u64 = 1u64 << 33;
const SRC: u64 = 1;
const TYPE: u64 = 2;
const CHARSET: u64 = 4;
const LATE: u64 = 8;

// A zero result means skip the entire tag, including any raw text.
// Never silently ignore module, async, integrity or policy attributes.
fn classify(ui: &App, mut p: u64, stop: u64) -> u64 {
    let mut seen = 0u64;
    let mut src = 0u64;
    while p < stop {
        while p < stop && space(byte(p)) {
            p = p + 1;
        }
        if p == stop {
            break;
        }
        let name = p;
        while p < stop && !space(byte(p)) && byte(p) != 61 {
            p = p + 1;
        }
        let len = p - name;
        let kind = if eq(name, len, ptr!(b"src\0")) {
            SRC
        } else if eq(name, len, ptr!(b"type\0")) {
            TYPE
        } else if eq(name, len, ptr!(b"charset\0")) {
            CHARSET
        } else if eq(name, len, ptr!(b"defer\0")) {
            LATE
        } else {
            return 0;
        };
        if (seen & kind) != 0 {
            return 0;
        }
        seen = seen | kind;
        while p < stop && space(byte(p)) {
            p = p + 1;
        }
        if p == stop || byte(p) != 61 {
            if kind == LATE {
                continue;
            }
            return 0;
        }
        p = p + 1;
        while p < stop && space(byte(p)) {
            p = p + 1;
        }
        let mut q = 0u64;
        if p < stop && quote(byte(p)) {
            q = byte(p);
            p = p + 1;
        }
        let start = p;
        while p < stop
            && if q == 0 {
                !space(byte(p))
            } else {
                byte(p) != q
            }
        {
            p = p + 1;
        }
        let n = p - start;
        if q != 0 {
            if p == stop {
                return 0;
            }
            p = p + 1;
            if p < stop && !space(byte(p)) {
                return 0;
            }
        }
        if kind == SRC {
            if n == 0 || n > URL_LIMIT {
                return 0;
            }
            src = (n << 20) | (start - (ui.d + BODY));
        } else if kind == TYPE {
            if n != 0
                && !eq(start, n, ptr!(b"text/javascript\0"))
                && !eq(start, n, ptr!(b"application/javascript\0"))
            {
                return 0;
            }
        } else if kind == CHARSET {
            if !eq(start, n, ptr!(b"utf-8\0")) {
                return 0;
            }
        } else if n != 0 && !eq(start, n, ptr!(b"defer\0")) {
            return 0;
        }
    }
    if src == 0 {
        if (seen & (LATE | CHARSET)) != 0 {
            0
        } else {
            INLINE
        }
    } else if seen & LATE != 0 {
        DEFER | src
    } else {
        src
    }
}

pub(super) fn external(ui: &App, attrs: u64, stop: u64) -> u64 {
    classify(ui, attrs, stop) & MASK
}

pub(super) fn register(ui: &App, attrs: u64, stop: u64, mut start: u64, mut end: u64) {
    let kind = classify(ui, attrs, stop);
    if kind == 0 {
        return;
    }
    if kind != INLINE {
        if get(ui.s + STATUS_CODE) != 200 {
            return;
        }
        let ready = assets::script(ui, attrs, stop);
        if ready == 0 {
            return;
        }
        start = ready & MASK;
        end = start + (ready >> 32);
        if start < assets::script_base(ui) || end > assets::script_end(ui) {
            set(ui.d + STATE, ERROR);
            return;
        }
    }
    let i = get(ui.d + SCRIPTS);
    if i >= 16 {
        set(ui.d + STATE, SPACE);
        return;
    }
    let slot = ui.d + SCRIPT + i * 16;
    set(slot, start);
    set(slot + 8, end | (kind & DEFER));
    set(ui.d + SCRIPTS, i + 1);
}

impl Engine {
    pub(super) fn execute(&mut self) {
        let count = get(self.d + SCRIPTS);
        if count == 0 {
            self.fail(EMPTY);
        }
        // Both passes share the same execution budget and namespace.
        let mut pass = 0u64;
        while pass <= DEFER && self.err == 0 {
            let mut i = 0u64;
            while i < count && self.err == 0 {
                let slot = self.d + SCRIPT + 16 * i;
                let end = get(slot + 8);
                if (end & DEFER) == pass {
                    self.range(get(slot), end & MASK);
                }
                i = i + 1;
            }
            pass = pass + DEFER;
        }
        // Only relative references survive a tab move or a later click.
        wipe(self.d + SCRIPT, self.d + SCRIPT + 16 * count);
        set(self.d + SCRIPTS, 0);
    }
}
