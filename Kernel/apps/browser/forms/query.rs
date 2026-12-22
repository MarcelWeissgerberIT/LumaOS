//! Build a preview atomically. No navigation or network access from here.
use super::*;

struct Query {
    p: u64,
    n: u64,
    full: bool,
    first: bool,
}
impl Query {
    fn push(&mut self, c: u64) {
        if self.n >= URL_LIMIT {
            self.full = true;
            return;
        }
        put(self.p + self.n, c);
        self.n = self.n + 1;
    }
    fn encode(&mut self, p: u64, n: u64) {
        let mut i = 0u64;
        while i < n {
            let b = byte(p + i);
            if b == 32 {
                self.push(43);
            } else if (b >= 48 && b <= 57)
                || (b >= 65 && b <= 90)
                || (b >= 97 && b <= 122)
                || b == 42
                || b == 45
                || b == 46
                || b == 95
            {
                self.push(b);
            } else {
                let digits = ptr!(b"0123456789ABCDEF");
                self.push(37);
                self.push(byte(digits + (b >> 4)));
                self.push(byte(digits + (b & 15)));
            }
            i = i + 1;
        }
    }
    fn append(&mut self, r: u64) {
        self.push(if self.first { 63 } else { 38 });
        self.first = false;
        self.encode(r + KEY_NAME, get(r + KEY_LEN));
        self.push(61);
        self.encode(r + VALUE, get(r + LENGTH));
    }
}
pub(super) fn preview(ui: &App, d: u64, chosen: u64, rows: u64) {
    let count = get(d + USED);
    let source = slot(d, chosen);
    let group = get(source + GROUP);
    let target = d + TARGET;
    set(d + FOCUS, chosen + 1);
    set(d + ERROR, 1);
    set(d + INVALID, chosen + 1);
    if get(d + OVERFLOW) != 0 || get(ui.s + STATUS_CODE) != 200 {
        return;
    }
    let span = attribute(group, get(source + END), ptr!(b"action\0"));
    let len = span >> 32;
    if len > URL_LIMIT {
        return;
    }
    let src = if len == 0 { group } else { points(span) };
    let bytes = assets::resolve(ui, src, len, target);
    if bytes == 0 || bytes > URL_LIMIT {
        return;
    }
    let mut q = Query {
        p: target,
        n: 0,
        full: false,
        first: true,
    };
    // GET form data replaces an existing query, including on an omitted action.
    while q.n < bytes && byte(target + q.n) != 63 && byte(target + q.n) != 35 {
        q.n = q.n + 1;
    }
    let mut i = 0u64;
    let mut submit = if get(source + KIND) == SEND {
        source
    } else {
        0u64
    };
    while i < count {
        let r = slot(d, i);
        if get(r + GROUP) == group {
            let kind = get(r + KIND);
            if kind == BLOCKED {
                return;
            }
            if kind == SEND && submit == 0 {
                submit = r;
            }
            let checked = get(r + CHECK) != 0;
            if get(r + REQUIRED) != 0
                && ((kind == TEXT && get(r + LENGTH) == 0)
                    || (kind == TICK && !checked)
                    || (kind == RADIO && !selected(d, r)))
            {
                set(d + ERROR, 3);
                set(d + INVALID, i + 1);
                set(d + FOCUS, i + 1);
                if get(r + TOP_Y) == 0 {
                    set(ui.s + SCROLL, min(get(ui.s + LAST), get(r + ROW)));
                }
                return;
            }
            if get(r + KEY_LEN) > 0 && (kind == TEXT || (choice(kind) && checked) || r == submit) {
                q.append(r);
            }
        }
        i = i + 1;
    }
    if q.full || q.n > div(ui.w - 60, 12) * rows {
        set(d + ERROR, 2);
        return;
    }
    set(d + FOCUS, 0);
    set(d + ERROR, 0);
    address(ui, target, q.n);
    set(ui.s + EDIT, 2);
}
