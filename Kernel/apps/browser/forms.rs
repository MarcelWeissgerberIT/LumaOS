//! Native form controls live outside the DOM. GET uses the existing link
//! preview. POST has its own confirmation with no form values in the URL.
use super::*;
#[path = "forms/button.rs"]
mod button;
#[path = "forms/dialog.rs"]
mod dialog;
#[path = "forms/fields.rs"]
mod fields;
#[path = "forms/query.rs"]
mod query;
#[path = "forms/select.rs"]
mod select;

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
const PENDING: u64 = 40; // Chosen control plus one, only during POST review.
const URL_BYTES: u64 = 48;
const SHOWN: u64 = 56;
const MASK: u64 = 64; // ASCII asterisks, never raw password bytes.

// LEFT_X ends at 352. The 96 bytes after the bit mask hold one button label.
const INCOMPLETE: u64 = 352;
const BUTTON_LABEL: u64 = 360;
const TARGET: u64 = 512;

const ID: u64 = 0;
const GROUP: u64 = 8;
const END: u64 = 16;
const KIND: u64 = 24;
const KEY_LEN: u64 = 32;
const LENGTH: u64 = 40;
const CHECK: u64 = 48;
const CARET_AT: u64 = 56;
const REQUIRED: u64 = 64; // bit 0: required, higher bits: minlength
const TOP_Y: u64 = 72;
const WIDTH: u64 = 80;
const MAX_LEN: u64 = 88;
const LABEL_LEN: u64 = 96;
const ROW: u64 = 104;
const POST: u64 = 112;
// A hidden value and a submitter's action are mutually exclusive. Both
// refer to the current immutable HTML, never a user-edited value.
const HIDDEN_SPAN: u64 = 120;
const ACTION_SPAN: u64 = HIDDEN_SPAN;
const KEY_NAME: u64 = 128; // 64 bytes
const VALUE: u64 = 192; // 160 bytes
const HINT: u64 = 352; // 96 bytes

const TEXT: u64 = 1;
const TICK: u64 = 2;
const SEND: u64 = 3;
const RESET: u64 = 4;
const BLOCKED: u64 = 5;
const RADIO: u64 = 6;
const PASSWORD: u64 = 7;
const HIDDEN: u64 = 8;
const READ_ONLY: u64 = 9;
const SELECT: u64 = 10;

fn tab(ui: &App, idx: u64) -> u64 {
    ui.d + BASE + idx * SPAN
}
fn active(ui: &App) -> u64 {
    tab(ui, tabs::index(ui))
}
pub(super) fn focused(ui: &App) -> bool {
    get(active(ui) + FOCUS) != 0
}
fn slot(d: u64, index: u64) -> u64 {
    d + FIRST + index * STRIDE
}
pub(super) fn reset(ui: &App) {
    tabs::erase(active(ui), SPAN);
}
// Ordinary search drafts remain per tab. Credentials and POST drafts must
// never survive a tab switch, a disconnected session or a dismissed dialog.
pub(super) fn leave(ui: &App) {
    let d = active(ui);
    let mut i = 0u64;
    while i < CONTROLS {
        let r = slot(d, i);
        if get(r + POST) != 0 {
            tabs::erase(r, STRIDE);
        }
        i = i + 1;
    }
    tabs::erase(d + FOCUS, FIRST - FOCUS);
}
pub(super) fn close(ui: &App, idx: u64, count: u64) {
    let first = tab(ui, idx);
    let last = tab(ui, count - 1);
    tabs::move64(first, first + SPAN, last - first);
    tabs::erase(last, SPAN);
}

pub(super) fn hidden_attribute(attrs: u64, stop: u64) -> bool {
    attribute(attrs, stop, ptr!(b"hidden\0")) != 0
}

// Unlike a URL attribute, empty and boolean attributes must be distinguishable
// from missing ones. Store a bounded source span with a non-zero low word.
pub(super) fn attribute(mut p: u64, end: u64, key: u64) -> u64 {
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
fn text_field(kind: u64) -> bool {
    kind == TEXT || kind == PASSWORD || kind == READ_ONLY
}
fn password_hint(span: u64) -> bool {
    let mut p = points(span);
    let end = p + (span >> 32);
    while p < end {
        let start = p;
        while p < end && !space(byte(p)) {
            p = p + 1;
        }
        if eq(start, p - start, ptr!(b"current-password\0"))
            || eq(start, p - start, ptr!(b"new-password\0"))
            || eq(start, p - start, ptr!(b"one-time-code\0"))
        {
            return true;
        }
        p = p + 1;
    }
    false
}
fn control_kind(attrs: u64, stop: u64, button: bool, post: bool) -> u64 {
    if attribute(attrs, stop, ptr!(b"disabled\0")) != 0 {
        return 0;
    }
    let kind = attribute(attrs, stop, ptr!(b"type\0"));
    let hidden = !button && is(kind, ptr!(b"hidden\0"));
    if (hidden && !post) || (!hidden && hidden_attribute(attrs, stop)) {
        return 0;
    }
    // A submitter may only replace the path of a verified POST. Validate
    // both destinations when drawing, then resolve the chosen path again
    // for the browser-owned preview and immediately before transmission.
    if attribute(attrs, stop, ptr!(b"form\0")) != 0
        || attribute(attrs, stop, ptr!(b"formmethod\0")) != 0
        || (attribute(attrs, stop, ptr!(b"formaction\0")) != 0
            && (!post || !(is(kind, ptr!(b"submit\0")) || (button && kind == 0))))
        || attribute(attrs, stop, ptr!(b"formenctype\0")) != 0
    {
        return BLOCKED;
    }
    if hidden {
        return HIDDEN;
    }
    let readonly = attribute(attrs, stop, ptr!(b"readonly\0")) != 0;
    let hint = attribute(attrs, stop, ptr!(b"autocomplete\0"));
    let name = attribute(attrs, stop, ptr!(b"name\0"));
    if !button
        && (is(kind, ptr!(b"password\0"))
            || password_hint(hint)
            || is(name, ptr!(b"password\0"))
            || is(name, ptr!(b"passwd\0"))
            || is(name, ptr!(b"pwd\0")))
    {
        return if post && !readonly { PASSWORD } else { BLOCKED };
    }
    if readonly {
        return if !button
            && post
            && (kind == 0 || is(kind, ptr!(b"text\0")) || is(kind, ptr!(b"email\0")))
        {
            READ_ONLY
        } else {
            BLOCKED
        };
    }
    if !button
        && (is(kind, ptr!(b"email\0")) || is(kind, ptr!(b"tel\0")) || is(hint, ptr!(b"username\0")))
    {
        return if post { TEXT } else { BLOCKED };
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
    if kind == HIDDEN {
        set(r + KEY_LEN, key);
        set(r + HIDDEN_SPAN, value);
        return key <= 64;
    }
    if kind == SEND {
        set(
            r + ACTION_SPAN,
            attribute(attrs, stop, ptr!(b"formaction\0")),
        );
    }
    // A password always starts empty, including after a reset.
    let mut len = if kind == PASSWORD {
        0u64
    } else {
        plain(r + VALUE, 160, value)
    };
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
    if hint == 0 && text_field(kind) {
        hint = attribute(attrs, stop, ptr!(b"placeholder\0"));
    }
    if hint == 0 {
        hint = attribute(attrs, stop, ptr!(b"aria-label\0"));
    }
    if hint == 0 && kind == TEXT {
        hint = attribute(attrs, stop, ptr!(b"title\0"));
    }
    if hint == 0 && kind != PASSWORD {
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
    if kind == TEXT || kind == PASSWORD {
        let span = attribute(attrs, stop, ptr!(b"minlength\0"));
        let mut p = points(span);
        let mut min_len = 0u64;
        while p < points(span) + (span >> 32) {
            let b = byte(p);
            if b < 48 || b > 57 {
                return false;
            }
            min_len = min_len * 10 + b - 48;
            if min_len > 160 {
                return false;
            }
            p = p + 1;
        }
        set(r + REQUIRED, get(r + REQUIRED) | (min_len << 1));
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
    first: u64,
    draw: bool,
    blocked: bool,
    post: bool,
    checked: bool,
    scanned: u64,
    pub(super) option: u64, // Zero outside a select, one before its first option.
    pending_button: bool,
    pending_row: u64,
    pending_style: u64,
    pending_size: u64,
}
impl Scope {
    pub(super) fn new(ui: &App, mode: u64, rows: u64) -> Self {
        let d = active(ui);
        let draw = mode == 0 && rows != 0;
        if draw {
            set(d + USED, 0);
            set(d + OVERFLOW, 0);
            set(d + INCOMPLETE, 0);
        }
        Self {
            d,
            group: 0,
            stop: 0,
            count: 0,
            first: 0,
            draw,
            blocked: false,
            post: false,
            checked: false,
            scanned: 0,
            option: 0,
            pending_button: false,
            pending_row: 0,
            pending_style: 0,
            pending_size: 0,
        }
    }
    pub(super) fn finish(&mut self, ui: &App, line: &Layout) {
        if self.pending_button && self.draw {
            fields::draw(
                ui,
                line,
                self.d,
                self.count - 1,
                self.pending_row,
                self.pending_style,
                self.pending_size,
                0,
            );
        }
        self.pending_button = false;
    }
    // Unsupported controls invalidate exactly the enclosing form. Include
    // earlier controls, even a submitter before an unsupported selector.
    fn incomplete(&mut self) {
        self.blocked = true;
        if self.draw {
            let mask = (1u64 << self.count) - (1u64 << self.first);
            set(self.d + INCOMPLETE, get(self.d + INCOMPLETE) | mask);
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
        // Unsupported or standalone selections keep the read-only label.
        // Never skip nested controls unless a complete flat list validates.
        let select = eq(start, n, ptr!(b"select\0"));
        if self.option != 0 {
            if closing && select {
                let mut i = points(self.option);
                let last = i + (self.option >> 32);
                while i < last {
                    let c = next_text(i, last);
                    line.push(ui, c.code);
                    i = i + c.len;
                }
                self.option = 0;
                return 0;
            }
            if !closing
                && eq(start, n, ptr!(b"option\0"))
                && !hidden_attribute(attrs, stop)
                && (attribute(attrs, stop, ptr!(b"selected\0")) != 0
                    || self.option == 1 && attribute(attrs, stop, ptr!(b"disabled\0")) == 0)
            {
                let label = attribute(attrs, stop, ptr!(b"label\0"));
                if label != 0 {
                    self.option = label;
                } else {
                    let mut last = p;
                    while last < end && byte(last) != 60 {
                        last = last + 1;
                    }
                    self.option = p | ((last - p) << 32);
                }
            }
            return p;
        }
        let mut options = 0u64;
        if select && !closing && attribute(attrs, stop, ptr!(b"multiple\0")) == 0 {
            let size = attribute(attrs, stop, ptr!(b"size\0"));
            if size == 0 || is(size, ptr!(b"1\0")) {
                if self.group != 0 && self.scanned < 64 && stop - attrs <= 4096 {
                    options = select::read(p, end, 0, 0);
                }
                if options == 0 {
                    self.option = 1;
                }
            }
        }
        // A span can wrap an inline control. Other boundaries, including
        // form changes, line breaks and table cells, end a potential pair.
        if self.pending_button
            && !eq(start, n, ptr!(b"span\0"))
            && !eq(start, n, ptr!(b"button\0"))
            && !eq(start, n, ptr!(b"input\0"))
        {
            self.finish(ui, line);
        }
        if eq(start, n, ptr!(b"form\0")) {
            if !closing && self.group != 0 && self.draw {
                set(self.d + OVERFLOW, 1);
            }
            self.first = self.count;
            self.group = if closing { 0 } else { attrs };
            self.stop = stop;
            let method = attribute(attrs, stop, ptr!(b"method\0"));
            self.post = is(method, ptr!(b"post\0"));
            self.checked = false;
            let enctype = attribute(attrs, stop, ptr!(b"enctype\0"));
            self.blocked = method != 0 && !self.post && !is(method, ptr!(b"get\0"))
                || self.post
                    && enctype != 0
                    && !is(enctype, ptr!(b"application/x-www-form-urlencoded\0"))
                || get(ui.s + STATUS_CODE) != 200
                || hidden_attribute(attrs, stop);
            return 0; // keep the enclosing element on the ordinary CSS stack
        }
        if self.group == 0 || closing {
            return 0;
        }
        let button = eq(start, n, ptr!(b"button\0"));
        if options == 0 && !button && !eq(start, n, ptr!(b"input\0")) {
            if select
                || eq(start, n, ptr!(b"textarea\0"))
                || eq(start, n, ptr!(b"fieldset\0"))
                    && attribute(attrs, stop, ptr!(b"disabled\0")) != 0
            {
                self.incomplete();
            }
            return 0;
        }
        // Bound attribute scans and selector matching even on pages with
        // thousands of disabled, hidden or otherwise unusable controls.
        if self.scanned >= 64 || stop - attrs > 4096 {
            self.incomplete();
            return p;
        }
        self.scanned = self.scanned + 1;
        let mut label = 0u64;
        if self.draw && self.post && !self.blocked && !self.checked {
            // Refuse to collect a password before evaluating the action.
            self.checked = true;
            self.blocked = query::target(ui, self.group, self.stop, self.d + TARGET, true, 0) == 0;
            tabs::erase(self.d + TARGET, URL_LIMIT);
        }
        let mut kind = control_kind(attrs, stop, button, self.post);
        if kind == SEND && self.post && self.draw && !self.blocked {
            let action = attribute(attrs, stop, ptr!(b"formaction\0"));
            if action != 0 {
                if query::target(ui, self.group, self.stop, self.d + TARGET, true, action) == 0 {
                    kind = BLOCKED;
                }
                tabs::erase(self.d + TARGET, URL_LIMIT);
            }
        }
        let first_option = p;
        if options != 0 {
            p = options;
            if kind == TEXT {
                kind = SELECT;
            } else if kind != 0 {
                kind = BLOCKED;
            }
        }
        let hidden = kind == HIDDEN;
        if button {
            let dst = self.d + BUTTON_LABEL;
            let info = button::read(p, end, dst);
            if info == 0 {
                self.incomplete();
                kind = BLOCKED;
            } else {
                p = points(info);
                if info >> 32 > 0 {
                    label = dst | ((info >> 32) << 32);
                }
            }
        } else if choice(kind) {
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
            if label != 0 {
                p = last;
            }
        }
        if kind == 0 || (!hidden && line.style & css::HIDDEN != 0) {
            return p;
        }
        if !hidden {
            line.flush(ui);
        }
        if self.count >= CONTROLS {
            self.incomplete();
            return p;
        }
        let mut style = 0u64;
        let mut size = 0u64;
        if !hidden {
            style = css::leaf(ui, line, start, n, attrs, stop);
            if style & css::HIDDEN != 0 {
                return p;
            }
            if line.depth < 24 {
                size = fields::metrics();
            }
        }
        // Only pair consecutive submit/reset controls separated by whitespace.
        // No lookahead into unparsed markup. Measurement and paint use the
        // same rule, even when a particular submitted value fails validation.
        let candidate = css::alignment(style) == css::CENTER
            && (kind == SEND || kind == RESET)
            && line.available(ui) >= 448;
        let paired = candidate && self.pending_button && line.row == self.pending_row + 2;
        if !paired {
            self.finish(ui, line);
            if !hidden && !candidate {
                line.form_row = 0;
                if text_field(kind) && css::alignment(style) == css::CENTER && line.card == 0 {
                    let width = fields::width(size, line.available(ui));
                    line.form_row = (line.row + 1) | (width << 32);
                }
            }
        }
        if self.draw {
            let r = slot(self.d, self.count);
            if self.blocked || label >> 32 > 96 {
                kind = BLOCKED;
            }
            // A reflow can move a different field into this slot. A
            // network change can also enable or disable the same field.
            if get(r + ID) != attrs
                || (kind == BLOCKED && get(r + KIND) != BLOCKED)
                || (kind != BLOCKED && get(r + KIND) == BLOCKED)
            {
                if get(r + ID) != attrs && get(self.d + FOCUS) == self.count + 1 {
                    set(self.d + FOCUS, 0);
                }
                tabs::erase(r, STRIDE);
                set(r + ID, attrs);
                set(r + GROUP, self.group);
                set(r + POST, if self.post { 1 } else { 0 });
                set(r + END, self.stop);
                if kind != BLOCKED && !init(r, attrs, stop, kind, label) {
                    kind = BLOCKED;
                }
                if kind == SELECT && select::read(first_option, options, r, 0) == 0 {
                    kind = BLOCKED;
                }
                set(r + KIND, kind);
                if kind == RADIO && get(r + CHECK) != 0 && selected(self.d, r) {
                    set(r + CHECK, 0);
                }
            }
            set(self.d + USED, self.count + 1);
        }
        if paired {
            if self.draw {
                fields::draw(
                    ui,
                    line,
                    self.d,
                    self.count - 1,
                    self.pending_row,
                    self.pending_style,
                    self.pending_size,
                    1,
                );
                fields::draw(
                    ui,
                    line,
                    self.d,
                    self.count,
                    self.pending_row,
                    style,
                    size,
                    2,
                );
            }
            self.pending_button = false;
        } else if !hidden {
            if candidate {
                self.pending_button = true;
                self.pending_row = line.row;
                self.pending_style = style;
                self.pending_size = size;
            } else if self.draw {
                fields::draw(ui, line, self.d, self.count, line.row, style, size, 0);
            }
            line.row = line.row + 2;
        }
        self.count = self.count + 1;
        p
    }
}
pub(super) fn handle(ui: &App, rows: u64) -> bool {
    let d = active(ui);
    if get(d + PENDING) != 0 {
        return dialog::handle(ui, d);
    }
    fields::handle(ui, d, rows)
}
pub(super) fn confirm(ui: &App, rows: u64) -> bool {
    dialog::draw(ui, active(ui), rows)
}
pub(super) fn reviewing(ui: &App) -> bool {
    get(active(ui) + PENDING) != 0
}
