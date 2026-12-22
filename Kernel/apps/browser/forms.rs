//! Native form controls live outside the DOM. Only an explicit confirmation
//! in the address bar can issue the resulting same-origin GET request.
use super::*;
#[path = "forms/fields.rs"]
mod fields;
#[path = "forms/query.rs"]
mod query;

// Pages 22..27. Each tab keeps 1 KiB of state and sixteen records.
// Form and control identities are positions in the immutable HTML source.
const BASE: u64 = 22 * 4096;
const SPAN: u64 = 8192;
const FIRST: u64 = 1024;
const STRIDE: u64 = 448;
const CONTROLS: u64 = 16;
const USED: u64 = 0;
const FOCUS: u64 = 8; // Index plus one. No absolute address survives tab compaction.
const ERROR: u64 = 16;
const INVALID: u64 = 24;
const OVERFLOW: u64 = 32;
const TARGET: u64 = 512;

const ID: u64 = 0;
const GROUP: u64 = 8;
const END: u64 = 16;
const KIND: u64 = 24;
const KEY_LEN: u64 = 32;
const LENGTH: u64 = 40;
const CHECK: u64 = 48;
const CARET_AT: u64 = 56;
const REQUIRED: u64 = 64;
const TOP_Y: u64 = 72;
const WIDTH: u64 = 80;
const MAX_LEN: u64 = 88;
const LABEL_LEN: u64 = 96;
const ROW: u64 = 104;
const KEY_NAME: u64 = 128; // 64 bytes
const VALUE: u64 = 192; // 160 bytes
const HINT: u64 = 352; // 96 bytes

const TEXT: u64 = 1;
const TICK: u64 = 2;
const SEND: u64 = 3;
const RESET: u64 = 4;
const BLOCKED: u64 = 5;
const RADIO: u64 = 6;

fn tab(ui: &App, idx: u64) -> u64 {
    ui.d + BASE + idx * SPAN
}
fn active(ui: &App) -> u64 {
    tab(ui, tabs::index(ui))
}
fn slot(d: u64, index: u64) -> u64 {
    d + FIRST + index * STRIDE
}
pub(super) fn reset(ui: &App) {
    tabs::erase(active(ui), SPAN);
}
pub(super) fn close(ui: &App, idx: u64, count: u64) {
    let first = tab(ui, idx);
    let last = tab(ui, count - 1);
    tabs::move64(first, first + SPAN, last - first);
    tabs::erase(last, SPAN);
}

// Unlike a URL attribute, empty and boolean attributes must be distinguishable
// from missing ones. Store a bounded source span with a non-zero low word.
fn attribute(mut p: u64, end: u64, key: u64) -> u64 {
    while p < end {
        while p < end && (space(byte(p)) || byte(p) == 47) {
            p = p + 1;
        }
        let name = p;
        while p < end && !space(byte(p)) && byte(p) != 61 && byte(p) != 47 {
            p = p + 1;
        }
        let wanted = p > name && eq(name, p - name, key);
        while p < end && space(byte(p)) {
            p = p + 1;
        }
        let mut start = p;
        let mut length = 0u64;
        if p < end && byte(p) == 61 {
            p = p + 1;
            while p < end && space(byte(p)) {
                p = p + 1;
            }
            let delimiter = if p < end && quote(byte(p)) {
                let q = byte(p);
                p = p + 1;
                q
            } else {
                0u64
            };
            start = p;
            while p < end
                && if delimiter == 0 {
                    !space(byte(p))
                } else {
                    byte(p) != delimiter
                }
            {
                p = p + 1;
            }
            length = p - start;
            if p < end && delimiter != 0 {
                p = p + 1;
            }
        }
        if wanted {
            return start | (length << 32);
        }
        if p == name {
            break;
        }
    }
    0
}
fn points(a: u64) -> u64 {
    a & 0xffffffff
}
fn is(a: u64, key: u64) -> bool {
    a != 0 && eq(points(a), a >> 32, key)
}
fn plain(dst: u64, cap: u64, span: u64) -> u64 {
    let mut p = points(span);
    let end = p + (span >> 32);
    let mut len = 0u64;
    while p < end {
        let c = next_text(p, end);
        let width = encoded_size(c.code);
        if len + width > cap {
            return cap + 1;
        }
        encode(
            dst + len,
            if c.code < 32 || c.code == 127 {
                32
            } else {
                c.code
            },
        );
        len = len + width;
        p = p + c.len;
    }
    len
}
fn choice(kind: u64) -> bool {
    kind == TICK || kind == RADIO
}
fn same_group(r: u64, other: u64) -> bool {
    let n = get(r + KEY_LEN);
    if n == 0
        || get(other + KIND) != RADIO
        || get(other + GROUP) != get(r + GROUP)
        || get(other + KEY_LEN) != n
    {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if byte(r + KEY_NAME + i) != byte(other + KEY_NAME + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn selected(d: u64, r: u64) -> bool {
    let mut i = 0u64;
    while i < get(d + USED) {
        let s = slot(d, i);
        if same_group(r, s) && get(s + CHECK) != 0 {
            return true;
        }
        i = i + 1;
    }
    false
}
fn choose(d: u64, r: u64) {
    if get(r + KIND) == TICK {
        set(r + CHECK, 1 - get(r + CHECK));
        return;
    }
    let mut i = 0u64;
    while i < get(d + USED) {
        let s = slot(d, i);
        if same_group(r, s) {
            set(s + CHECK, 0);
        }
        i = i + 1;
    }
    set(r + CHECK, 1);
}
fn control_kind(attrs: u64, stop: u64, button: bool) -> u64 {
    if attribute(attrs, stop, ptr!(b"disabled\0")) != 0
        || attribute(attrs, stop, ptr!(b"hidden\0")) != 0
    {
        return 0;
    }
    let kind = attribute(attrs, stop, ptr!(b"type\0"));
    if is(kind, ptr!(b"hidden\0")) {
        return 0;
    }
    // An override might change a GET into a POST or switch the target.
    if attribute(attrs, stop, ptr!(b"form\0")) != 0
        || attribute(attrs, stop, ptr!(b"formmethod\0")) != 0
        || attribute(attrs, stop, ptr!(b"formaction\0")) != 0
        || attribute(attrs, stop, ptr!(b"readonly\0")) != 0
        || is(
            attribute(attrs, stop, ptr!(b"autocomplete\0")),
            ptr!(b"current-password\0"),
        )
        || is(
            attribute(attrs, stop, ptr!(b"autocomplete\0")),
            ptr!(b"new-password\0"),
        )
    {
        return BLOCKED;
    }
    if is(kind, ptr!(b"reset\0")) {
        RESET
    } else if is(kind, ptr!(b"submit\0")) || (button && kind == 0) {
        SEND
    } else if button {
        BLOCKED
    } else if kind == 0 || is(kind, ptr!(b"text\0")) || is(kind, ptr!(b"search\0")) {
        TEXT
    } else if is(kind, ptr!(b"checkbox\0")) {
        TICK
    } else if is(kind, ptr!(b"radio\0")) {
        RADIO
    } else {
        BLOCKED
    }
}

fn init(r: u64, attrs: u64, stop: u64, kind: u64, label: u64) -> bool {
    let name = attribute(attrs, stop, ptr!(b"name\0"));
    let key = plain(r + KEY_NAME, 64, name);
    let value = attribute(attrs, stop, ptr!(b"value\0"));
    let mut len = plain(r + VALUE, 160, value);
    if key > 64 || len > 160 {
        return false;
    }
    if choice(kind) {
        if kind == RADIO && key == 0 {
            return false;
        }
        if value == 0 {
            copy(r + VALUE, ptr!(b"on"), 2);
            len = 2;
        }
        if attribute(attrs, stop, ptr!(b"checked\0")) != 0 {
            set(r + CHECK, 1);
        }
    }
    let mut hint = label;
    if hint == 0 && kind == TEXT {
        hint = attribute(attrs, stop, ptr!(b"placeholder\0"));
    }
    if hint == 0 {
        hint = attribute(attrs, stop, ptr!(b"aria-label\0"));
    }
    if hint == 0 {
        hint = if kind == RADIO && value != 0 {
            value
        } else if kind == TEXT || choice(kind) {
            name
        } else {
            value
        };
    }
    let mut size = plain(r + HINT, 96, hint);
    if size > 96 {
        size = 0;
    }
    if attribute(attrs, stop, ptr!(b"required\0")) != 0 {
        set(r + REQUIRED, 1);
    }
    let limit = attribute(attrs, stop, ptr!(b"maxlength\0"));
    let mut max_len = 160u64;
    if limit >> 32 > 0 && limit >> 32 <= 3 {
        let mut p = points(limit);
        let mut num = 0u64;
        while p < points(limit) + (limit >> 32) {
            let b = byte(p);
            if b < 48 || b > 57 {
                return false;
            }
            num = num * 10 + b - 48;
            p = p + 1;
        }
        max_len = min(num, max_len);
    }
    set(r + MAX_LEN, max_len);
    set(r + LABEL_LEN, size);
    set(r + KEY_LEN, key);
    set(r + LENGTH, len);
    set(r + CARET_AT, len);
    true
}

pub(super) struct Scope {
    d: u64,
    group: u64,
    stop: u64,
    count: u64,
    draw: bool,
    blocked: bool,
    scanned: u64,
}
impl Scope {
    pub(super) fn new(ui: &App, mode: u64, rows: u64) -> Self {
        let d = active(ui);
        let draw = mode == 0 && rows != 0;
        if draw {
            set(d + USED, 0);
            set(d + OVERFLOW, 0);
        }
        Self {
            d,
            group: 0,
            stop: 0,
            count: 0,
            draw,
            blocked: false,
            scanned: 0,
        }
    }
    pub(super) fn tag(
        &mut self,
        ui: &App,
        line: &mut Layout,
        start: u64,
        n: u64,
        attrs: u64,
        stop: u64,
        closing: bool,
        mut p: u64,
        end: u64,
    ) -> u64 {
        if eq(start, n, ptr!(b"form\0")) {
            if !closing && self.group != 0 && self.draw {
                set(self.d + OVERFLOW, 1);
            }
            self.group = if closing { 0 } else { attrs };
            self.stop = stop;
            let method = attribute(attrs, stop, ptr!(b"method\0"));
            self.blocked = method != 0 && !is(method, ptr!(b"get\0"))
                || get(ui.s + STATUS_CODE) != 200
                || attribute(attrs, stop, ptr!(b"hidden\0")) != 0;
            return 0; // keep the enclosing element on the ordinary CSS stack
        }
        if self.group == 0 || closing {
            return 0;
        }
        let button = eq(start, n, ptr!(b"button\0"));
        if !button && !eq(start, n, ptr!(b"input\0")) {
            if self.draw
                && (eq(start, n, ptr!(b"select\0"))
                    || eq(start, n, ptr!(b"fieldset\0"))
                        && attribute(attrs, stop, ptr!(b"disabled\0")) != 0)
            {
                set(self.d + OVERFLOW, 1);
            }
            return 0;
        }
        // Bound attribute scans and selector matching even on pages with
        // thousands of disabled, hidden or otherwise unusable controls.
        if self.scanned >= 64 || stop - attrs > 4096 {
            if self.draw {
                set(self.d + OVERFLOW, 1);
            }
            return p;
        }
        self.scanned = self.scanned + 1;
        let mut label = 0u64;
        let mut kind = control_kind(attrs, stop, button);
        if button || choice(kind) {
            let mut last = p;
            while last < end && byte(last) != 60 {
                last = last + 1;
            }
            let mut begin = p;
            let mut finish = last;
            while begin < finish && space(byte(begin)) {
                begin = begin + 1;
            }
            while finish > begin && space(byte(finish - 1)) {
                finish = finish - 1;
            }
            if finish > begin {
                label = begin | ((finish - begin) << 32);
            }
            if button {
                if last + 9 <= end && eq(last, 9, ptr!(b"</button>\0")) {
                    p = last + 9;
                } else {
                    kind = BLOCKED;
                }
            } else if label != 0 {
                p = last;
            }
        }
        if kind == 0 || line.style & css::HIDDEN != 0 {
            return p;
        }
        line.flush(ui);
        if self.count >= CONTROLS {
            if self.draw {
                set(self.d + OVERFLOW, 1);
            }
            return p;
        }
        if css::apply(ui, start, n, attrs, stop, line.style) & css::HIDDEN != 0 {
            return p;
        }
        if self.draw {
            let r = slot(self.d, self.count);
            if self.blocked || label >> 32 > 96 {
                kind = BLOCKED;
            }
            if get(r + ID) != attrs {
                tabs::erase(r, STRIDE);
                set(r + ID, attrs);
                set(r + GROUP, self.group);
                set(r + END, self.stop);
                if kind != BLOCKED && !init(r, attrs, stop, kind, label) {
                    kind = BLOCKED;
                }
                set(r + KIND, kind);
                if kind == RADIO && get(r + CHECK) != 0 && selected(self.d, r) {
                    set(r + CHECK, 0);
                }
            }
            set(self.d + USED, self.count + 1);
            fields::draw(ui, line, self.d, self.count);
        }
        self.count = self.count + 1;
        line.row = line.row + 2;
        p
    }
}
pub(super) fn handle(ui: &App, rows: u64) -> bool {
    fields::handle(ui, active(ui), rows)
}
