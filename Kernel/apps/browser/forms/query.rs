//! GET is built atomically in the URL scratch area. POST only counts bytes
//! until confirmation. Its payload is then encoded directly into page 30.
use super::*;

struct Query {
    p: u64,
    n: u64,
    full: bool,
    first: bool,
    post: bool,
}
impl Query {
    fn push(&mut self, c: u64) {
        if self.n >= if self.post { WEB_POST_LIMIT } else { URL_LIMIT } {
            self.full = true;
            return;
        }
        if self.p != 0 {
            put(self.p + self.n, c);
        }
        self.n = self.n + 1;
    }
    fn encode(&mut self, p: u64, n: u64) {
        let mut i = 0u64;
        while i < n && !self.full {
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
        if !self.first {
            self.push(38);
        } else if !self.post {
            self.push(63);
        }
        self.first = false;
        self.encode(r + KEY_NAME, get(r + KEY_LEN));
        self.push(61);
        if get(r + KIND) == HIDDEN {
            // CSRF fields can be longer than a text input. Decode directly
            // from the document with space for just one UTF-8 scalar.
            let span = get(r + HIDDEN_SPAN);
            let mut p = points(span);
            let end = p + (span >> 32);
            while p < end && !self.full {
                let ch = next_text(p, end);
                encode(r + VALUE, ch.code);
                self.encode(r + VALUE, encoded_size(ch.code));
                p = p + ch.len;
            }
            set(r + VALUE, 0);
        } else {
            self.encode(r + VALUE, get(r + LENGTH));
        }
    }
}

pub(super) fn target(ui: &App, group: u64, stop: u64, dst: u64, post: bool, action: u64) -> u64 {
    if post
        && (get(ui.d + TLS_OK) != 1
            || !matches_network(ui)
            || get(ui.d + WEB_DOCS + tabs::index(ui) * 8) == 0
            || !is(attribute(group, stop, ptr!(b"method\0")), ptr!(b"post\0")))
    {
        return 0;
    }
    let span = if action == 0 {
        attribute(group, stop, ptr!(b"action\0"))
    } else if post && action >> 32 > 0 {
        action
    } else {
        return 0;
    };
    let len = span >> 32;
    if len > URL_LIMIT {
        return 0;
    }
    let bytes = assets::resolve(ui, points(span), len, dst);
    if bytes > URL_LIMIT || (post && (bytes < 8 || !eq(dst, 8, ptr!(b"https://\0")))) {
        return 0;
    }
    bytes
}

// An explicit button wins. Enter in a field uses the first submitter in
// that form, for both destination selection and the encoded name/value.
fn submitter(d: u64, source: u64) -> u64 {
    if get(source + KIND) == SEND {
        return source;
    }
    let mut i = 0u64;
    while i < get(d + USED) {
        let r = slot(d, i);
        if get(r + GROUP) == get(source + GROUP) && get(r + KIND) == SEND {
            return r;
        }
        i = i + 1;
    }
    0
}
fn destination(ui: &App, d: u64, source: u64, dst: u64) -> u64 {
    let submit = submitter(d, source);
    let action = if submit == 0 {
        0
    } else {
        get(submit + ACTION_SPAN)
    };
    target(
        ui,
        get(source + GROUP),
        get(source + END),
        dst,
        get(source + POST) != 0,
        action,
    )
}
fn short(r: u64, minimum: u64) -> bool {
    let n = get(r + LENGTH);
    if minimum == 0 || n == 0 {
        return false;
    }
    // HTML length is measured in UTF-16 code units. The input buffer
    // stores UTF-8. Count leading bytes and supplementary characters.
    let mut units = 0u64;
    let mut i = 0u64;
    while i < n {
        let c = byte(r + VALUE + i);
        if c < 128 || c >= 192 {
            units = units + if c >= 240 { 2 } else { 1 };
        }
        i = i + 1;
    }
    units < minimum
}
fn collect(ui: &App, d: u64, chosen: u64, q: &mut Query) -> bool {
    let source = slot(d, chosen);
    let group = get(source + GROUP);
    let mut i = 0u64;
    let submit = submitter(d, source);
    while i < get(d + USED) {
        let r = slot(d, i);
        if get(r + GROUP) == group {
            let kind = get(r + KIND);
            if get(d + INCOMPLETE) & (1u64 << i) != 0
                || kind == BLOCKED
                || kind == 0
                || (!q.post && (get(r + POST) != 0 || kind == HIDDEN || kind == PASSWORD))
                || (q.post && get(r + POST) == 0)
            {
                return false;
            }
            let checked = get(r + CHECK) != 0;
            let constraints = get(r + REQUIRED);
            if short(r, constraints >> 1)
                || (constraints & 1 != 0
                    && (((text_field(kind) || kind == SELECT) && get(r + LENGTH) == 0)
                        || (kind == TICK && !checked)
                        || (kind == RADIO && !selected(d, r))))
            {
                set(d + ERROR, 3);
                set(d + INVALID, i + 1);
                set(d + FOCUS, i + 1);
                if get(r + TOP_Y) == 0 {
                    set(ui.s + SCROLL, min(get(ui.s + LAST), get(r + ROW)));
                }
                return false;
            }
            if get(r + KEY_LEN) > 0
                && (text_field(kind)
                    || (kind == SELECT && checked)
                    || kind == HIDDEN
                    || (choice(kind) && checked)
                    || r == submit)
            {
                q.append(r);
            }
        }
        i = i + 1;
    }
    if q.full {
        set(d + ERROR, 2);
    }
    !q.full
}

pub(super) fn preview(ui: &App, d: u64, chosen: u64, rows: u64) {
    let source = slot(d, chosen);
    let dst = d + TARGET;
    set(d + FOCUS, chosen + 1);
    set(d + ERROR, 1);
    set(d + INVALID, chosen + 1);
    if get(d + OVERFLOW) != 0 || get(ui.s + STATUS_CODE) != 200 {
        return;
    }
    let post = get(source + POST) != 0;
    let bytes = destination(ui, d, source, dst);
    if bytes == 0 {
        return;
    }
    let mut q = Query {
        p: if post { 0 } else { dst },
        n: 0,
        full: false,
        first: true,
        post,
    };
    if !post {
        // GET replaces an existing query. POST keeps the action intact.
        while q.n < bytes && byte(dst + q.n) != 63 && byte(dst + q.n) != 35 {
            q.n = q.n + 1;
        }
    }
    if !collect(ui, d, chosen, &mut q) {
        tabs::erase(dst, URL_LIMIT);
        return;
    }
    if !post && q.n > div(ui.w - 60, 12) * rows {
        set(d + ERROR, 2);
        tabs::erase(dst, URL_LIMIT);
        return;
    }
    set(d + FOCUS, 0);
    set(d + ERROR, 0);
    if post {
        set(d + URL_BYTES, bytes);
        set(d + SHOWN, 0);
        set(d + PENDING, chosen + 1);
    } else {
        address(ui, dst, q.n);
        set(ui.s + EDIT, 2);
        tabs::erase(dst, URL_LIMIT);
    }
}

fn verified(ui: &App, d: u64, r: u64, tmp: u64) -> bool {
    if get(r + POST) == 0 || get(d + OVERFLOW) != 0 || get(ui.s + EDIT) != 0 {
        return false;
    }
    let n = destination(ui, d, r, tmp);
    if n == 0 || n != get(d + URL_BYTES) {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if byte(tmp + i) != byte(d + TARGET + i) {
            return false;
        }
        i = i + 1;
    }
    true
}

pub(super) fn send(ui: &App, d: u64) {
    let selected = get(d + PENDING);
    let body = ui.d + WEB_POST_PAGE * 4096;
    if selected == 0 || selected > get(d + USED) || get(d + SHOWN) == 0 {
        return;
    }
    let ready = verified(ui, d, slot(d, selected - 1), body);
    tabs::erase(body, WEB_POST_LIMIT);
    let mut q = Query {
        p: body,
        n: 0,
        first: true,
        full: false,
        post: true,
    };
    if !ready || !collect(ui, d, selected - 1, &mut q) {
        tabs::erase(body, WEB_POST_LIMIT);
        leave(ui);
        return;
    }
    let n = get(d + URL_BYTES);
    address(ui, d + TARGET, n);
    leave(ui);
    post(ui, n, q.n);
}
