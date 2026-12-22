//! Zunder runs in EL0. Pages 32 through 287 hold the active document.
//! Visible lines store only offsets into that document.
//! F7 enables classic scripts. F8 requests images on the same origin.
use super::*;
use crate::text::web;
#[path = "browser/assets.rs"]
mod assets;
#[path = "browser/controls.rs"]
mod controls;
#[path = "browser/css.rs"]
mod css;
#[path = "browser/find.rs"]
mod find;
#[path = "browser/forms.rs"]
mod forms;
#[path = "browser/image.rs"]
mod image;
#[path = "browser/inline.rs"]
mod inline;
#[path = "javascript.rs"]
mod javascript;
#[path = "browser/layout.rs"]
mod layout;
#[path = "browser/review.rs"]
mod review;
#[path = "browser/start.rs"]
mod start;
#[path = "browser/tabs.rs"]
mod tabs;
use controls::*;

// Transient feedback beside the shared address controls.
const COOKIES_CLEARED: u64 = 344;
const EDIT_LEN: u64 = 0;
const SIZE: u64 = 8;
const STATUS_CODE: u64 = 16;
const SCROLL: u64 = 24;
const LAST: u64 = 32;
// 0 loaded address, 1 input, 2 link, 3 back, 4 forward, 5 selected.
const EDIT: u64 = 40;
const CURRENT: u64 = 48;
const DEPTH: u64 = 56;
const BACK: u64 = 64;
const HISTORY: u64 = 72;
const AHEAD: u64 = 160;
const FUTURE: u64 = 168;
const CARET: u64 = 216;
// Only the active document needs hit targets. Reserve 128 rows in
// page 8 after the tab header, clear them on every layout. A 2912px
// portrait scanout can show 112 rows, exceeding page 1's old 32 slots.
const ROWS: u64 = 7 * 4096 + 512; // relative to ui.s (page 1)
const ROW_X: u64 = ROWS + 128 * 8;
const LINE_BUF: u64 = 1024;
const TOP: u64 = 154;
const STEP: u64 = 24;
const FIELD: u64 = 8192;
const BODY: u64 = WEB_BODY_PAGE * 4096;

fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        put(dst + i, byte(src + i));
        i = i + 1;
    }
}
fn eq(src: u64, n: u64, word: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        let c = byte(src + i);
        if byte(word + i) == 0 || byte(word + i) != if c >= 65 && c <= 90 { c + 32 } else { c } {
            return false;
        }
        i = i + 1;
    }
    byte(word + i) == 0
}
fn space(c: u64) -> bool {
    c <= 32
}
fn quote(c: u64) -> bool {
    c == 34 || c == 39
}

// Parse quoted or unquoted attributes. The end of the tag is exclusive.
fn attr(body: u64, mut p: u64, end: u64, name: u64) -> u64 {
    while p < end {
        while p < end && space(byte(p)) {
            p = p + 1;
        }
        let key = p;
        while p < end && !space(byte(p)) && byte(p) != 61 {
            p = p + 1;
        }
        let link = eq(key, p - key, name);
        while p < end && space(byte(p)) {
            p = p + 1;
        }
        if p < end && byte(p) == 61 {
            p = p + 1;
            while p < end && space(byte(p)) {
                p = p + 1;
            }
            let q = if p < end && quote(byte(p)) {
                let c = byte(p);
                p = p + 1;
                c
            } else {
                0u64
            };
            let start = p;
            while p < end && if q > 0 { byte(p) != q } else { !space(byte(p)) } {
                p = p + 1;
            }
            if link && p > start && p - start <= URL_LIMIT && (q == 0 || p < end) {
                return ((p - start) << 20) | (start - body);
            }
            if q != 0 && p < end {
                p = p + 1;
            }
        }
        if p == key {
            break;
        }
    }
    0
}

// Use the same character widths for wrapping, links, selection and the caret.
// Text in a drawing command must fit in one IPC page.
fn measure(p: u64, n: u64) -> u64 {
    let mut i = 0u64;
    let mut width = 0u64;
    while i < n {
        let ch = utf8::decode(p + i, n - i);
        width = width + widths::advance(ch.code);
        i = i + ch.len;
    }
    width
}
fn fit(p: u64, n: u64, area: u64) -> u64 {
    let mut i = 0u64;
    let mut width = 0u64;
    while i < n && i < TEXT_BYTES {
        let ch = utf8::decode(p + i, n - i);
        width = width + widths::advance(ch.code);
        if width > area || i + ch.len > TEXT_BYTES {
            break;
        }
        i = i + ch.len;
    }
    i
}
fn from_end(p: u64, end: u64, area: u64) -> u64 {
    let mut i = end;
    let mut width = 0u64;
    while i > 0 && end - i < TEXT_BYTES {
        let prev = utf8::previous(p, i);
        width = width + widths::advance(utf8::decode(p + prev, i - prev).code);
        if width > area || end - prev > TEXT_BYTES {
            break;
        }
        i = prev;
    }
    i
}

struct Layout {
    row: u64,
    margin: u64,
    right: u64,
    native: bool,
    width: u64,
    used: u64,
    rows: u64,
    skip: u64,
    n: u64,
    word: u64,
    heading: u64,
    link: u64,
    gap: bool,
    mode: u64,
    style: u64,
    depth: u64,
    cursor: u64,
    flow: u64,
    card: u64,
    origin: u64,
    shift: u64,
    runs: u64,
    extent: u64,
    align: u64,
    edges: u64,
    inset: u64,
    cell: u64,
    form_row: u64,
    resume: u64,
    space_before: bool,
}
impl Layout {
    fn emit(&mut self, ui: &App, n: u64) {
        if n == 0 && self.runs == 0 {
            self.row = self.row + 1;
        } else {
            self.fragment(ui, n);
            self.commit(ui);
        }
    }
    fn flush(&mut self, ui: &App) {
        self.split(ui);
        self.commit(ui);
        self.inset = 0;
        self.gap = false;
        self.space_before = false;
    }
    fn push(&mut self, ui: &App, c: u64) {
        if self.style & css::HIDDEN != 0 {
            return;
        }
        if self.mode == 5 && self.card == 0 {
            if self.flow != 0 && !space(c) {
                layout::unsupported(self);
            }
            return;
        }
        let size = encoded_size(c);
        if self.style & css::PRE != 0 {
            if c == 10 {
                self.emit(ui, self.n);
                self.used = 0;
                self.n = 0;
                self.word = 0;
                return;
            }
            if c == 13 {
                return;
            }
            let step = 12 * utf8::cells(c);
            if self.used + step > self.width || self.n + size > TEXT_BYTES {
                self.flush(ui);
            }
            encode(ui.s + LINE_BUF + self.n, if c < 32 { 32 } else { c });
            self.n = self.n + size;
            self.used = self.used + step;
            return;
        }
        if space(c) {
            self.gap = self.n > 0 || self.runs > 0;
            return;
        }
        if self.gap && self.n == 0 {
            self.space_before = self.runs != 0;
            self.gap = false;
        }
        let visible = if c != 127 { c } else { 63 };
        let advance = widths::advance(visible);
        if self.gap
            && (self.n + 1 + size > TEXT_BYTES
                || self.used + widths::advance(32) + advance > self.width)
        {
            self.flush(ui);
        }
        if self.gap {
            put(ui.s + LINE_BUF + self.n, 32);
            self.n = self.n + 1;
            self.word = self.n;
            self.used = self.used + widths::advance(32);
            self.gap = false;
        }
        if self.n + size > TEXT_BYTES || self.used + advance > self.width {
            if self.word > 0 {
                self.emit(ui, self.word - 1);
                self.n = self.n - self.word;
                copy(ui.s + LINE_BUF, ui.s + LINE_BUF + self.word, self.n);
                self.used = measure(ui.s + LINE_BUF, self.n);
                self.word = 0;
            }
            if self.n + size > TEXT_BYTES || self.used + advance > self.width {
                self.flush(ui);
            }
        }
        encode(ui.s + LINE_BUF + self.n, visible);
        self.used = self.used + advance;
        self.n = self.n + size;
    }
}
// The HTML parser handles entities as scalars. A display record carries UTF-8 bytes.
fn encoded_size(c: u64) -> u64 {
    if c < 128 {
        1
    } else if c < 2048 {
        2
    } else if c < 65536 {
        3
    } else {
        4
    }
}
fn encode(p: u64, c: u64) {
    if c < 128 {
        put(p, c);
        return;
    }
    let mut i = encoded_size(c) - 1;
    let mut bits = c;
    let lead = if i == 1 {
        192u64
    } else if i == 2 {
        224u64
    } else {
        240u64
    };
    while i > 0 {
        put(p + i, 128 | (bits & 63));
        bits = bits >> 6;
        i = i - 1;
    }
    put(p, lead | bits);
}
fn next_text(p: u64, end: u64) -> utf8::Scalar {
    if byte(p) == 38 {
        let e = entity(p, end);
        if e != 0 {
            return utf8::Scalar {
                code: e & 0x1fffff,
                len: 1 + (e >> 32),
            };
        }
    }
    utf8::decode(p, end - p)
}
fn entity(p: u64, end: u64) -> u64 {
    let mut i = p + 1;
    // A numeric reference may encode a full Unicode scalar. Bound the
    // scan, require the semicolon and reject invalid scalar values.
    if i < end && byte(i) == 35 {
        i = i + 1;
        let mut radix = 10u64;
        if i < end && (byte(i) | 32) == 120 {
            radix = 16;
            i = i + 1;
        }
        let mut value = 0u64;
        while i < end && i - p <= 11 && byte(i) != 59 {
            let b = byte(i);
            let digit = if b >= 48 && b <= 57 {
                b - 48
            } else if radix == 16 && (b | 32) >= 97 && (b | 32) <= 102 {
                (b | 32) - 87
            } else {
                return 0;
            };
            value = value * radix + digit;
            if value > 0x10ffff {
                return 0;
            }
            i = i + 1;
        }
        if i >= end || byte(i) != 59 || value == 0 || (value >= 0xd800 && value <= 0xdfff) {
            return 0;
        }
        return ((i - p) << 32) | value;
    }
    while i < end && i - p <= 6 && byte(i) != 59 {
        i = i + 1;
    }
    if i >= end || byte(i) != 59 {
        return 0;
    }
    let n = i - p - 1;
    let c = if n == 4 && eq(p + 2, 3, ptr!(b"uml\0")) {
        match byte(p + 1) {
            65 => 196u64,
            79 => 214,
            85 => 220,
            97 => 228,
            111 => 246,
            117 => 252,
            _ => return 0,
        }
    } else if eq(p + 1, n, ptr!(b"copy\0")) {
        169
    } else if eq(p + 1, n, ptr!(b"szlig\0")) {
        223
    } else if eq(p + 1, n, ptr!(b"amp\0")) {
        38u64
    } else if eq(p + 1, n, ptr!(b"lt\0")) {
        60
    } else if eq(p + 1, n, ptr!(b"gt\0")) {
        62
    } else if eq(p + 1, n, ptr!(b"quot\0")) {
        34
    } else if eq(p + 1, n, ptr!(b"nbsp\0")) {
        32
    } else if eq(p + 1, n, ptr!(b"apos\0")) {
        39
    } else {
        return 0;
    };
    ((i - p) << 32) | c
}

fn layout(ui: &App, skip: u64, rows: u64, mode: u64) -> u64 {
    if mode == 0 || mode == 3 {
        layout::prepare(ui, skip, rows, mode);
    }
    walk(ui, skip, rows, mode)
}
fn walk(ui: &App, skip: u64, rows: u64, mode: u64) -> u64 {
    let body = ui.d + BODY;
    let end = body + min(get(ui.s + SIZE), DOCUMENT_LIMIT);
    let mut p = body;
    let mut hide = 0u64;
    let local = get(ui.s + STATUS_CODE) == LOCAL_PAGE;
    let margin = if local {
        if ui.w >= 700 {
            56u64
        } else {
            38u64
        }
    } else {
        30u64
    };
    let mut form = forms::Scope::new(ui, mode, rows);
    let mut line = Layout {
        row: 0,
        margin,
        right: margin,
        native: local,
        width: ui.w - margin * 2,
        used: 0,
        rows,
        skip,
        n: 0,
        word: 0,
        heading: 0,
        link: 0,
        gap: false,
        mode,
        style: 0,
        depth: 0,
        cursor: layout::cursor(mode),
        flow: 0,
        card: 0,
        origin: 0,
        shift: 0,
        runs: 0,
        extent: 0,
        align: 0,
        edges: 0,
        inset: 0,
        cell: 0,
        form_row: 0,
        resume: 0,
        space_before: false,
    };
    let mut i = 0u64;
    while i < rows {
        set(ui.s + ROWS + i * 8, 0);
        i = i + 1;
    }
    css::start_tree(ui);
    while p < end {
        let mut c = byte(p);
        if c == 60 && p + 1 < end && !space(byte(p + 1)) {
            if end - p >= 4 && eq(p, 4, ptr!(b"<!--\0")) {
                p = p + 4;
                while p + 2 < end && !eq(p, 3, ptr!(b"-->\0")) {
                    p = p + 1;
                }
                p = min(end, p + 3);
                continue;
            }
            p = p + 1;
            let close = byte(p) == 47;
            if close {
                p = p + 1;
            }
            let start = p;
            while p < end && !space(byte(p)) && byte(p) != 62 && byte(p) != 47 {
                p = p + 1;
            }
            let n = p - start;
            let attrs = p;
            let mut q = 0u64;
            while p < end {
                let b = byte(p);
                if q == 0 && b == 62 {
                    break;
                }
                if q == 0 && quote(b) {
                    q = b;
                } else if q == b {
                    q = 0;
                }
                p = p + 1;
            }
            if p == end {
                break;
            }
            let stop = p;
            p = p + 1;
            // Drawing and the small DOM share one token stream.
            // Script sources are always raw text ranges.
            if !close {
                if hide == 0 && n > 0 && byte(start) != 33 && byte(start) != 63 {
                    css::child(ui, line.depth);
                }
                let script = eq(start, n, ptr!(b"script\0"));
                let raw = if script {
                    ptr!(b"script\0")
                } else if eq(start, n, ptr!(b"style\0")) {
                    ptr!(b"style\0")
                } else if eq(start, n, ptr!(b"title\0")) {
                    ptr!(b"title\0")
                } else if eq(start, n, ptr!(b"textarea\0")) {
                    ptr!(b"textarea\0")
                } else if eq(start, n, ptr!(b"noscript\0")) {
                    ptr!(b"noscript\0")
                } else if eq(start, n, ptr!(b"iframe\0")) {
                    ptr!(b"iframe\0")
                } else if eq(start, n, ptr!(b"template\0")) {
                    ptr!(b"template\0")
                } else if eq(start, n, ptr!(b"xmp\0")) {
                    ptr!(b"xmp\0")
                } else if eq(start, n, ptr!(b"noembed\0")) {
                    ptr!(b"noembed\0")
                } else if eq(start, n, ptr!(b"noframes\0")) {
                    ptr!(b"noframes\0")
                } else {
                    0u64
                };
                if eq(start, n, ptr!(b"plaintext\0")) {
                    break;
                }
                if raw != 0 {
                    let last = javascript::close(p, end, raw, n);
                    if last == end {
                        break;
                    }
                    if mode == 2 {
                        if eq(start, n, ptr!(b"title\0")) {
                            tabs::title(ui, p, last);
                        }
                        if eq(start, n, ptr!(b"style\0")) {
                            css::sheet(ui, p, last);
                        }
                    }
                    if mode == 4 && script {
                        assets::discover(ui, 2, attrs, stop);
                    }
                    if mode == 1 && script {
                        javascript::script(ui, attrs, stop, p, last);
                    }
                    p = last + 2 + n;
                    while p < end && byte(p) != 62 {
                        p = p + 1;
                    }
                    p = min(end, p + 1);
                    continue;
                }
            }
            if !close && (mode == 2 || mode == 4) && eq(start, n, ptr!(b"link\0")) {
                assets::stylesheet(ui, attrs, stop, mode);
                continue;
            }
            if mode == 7 {
                if !close {
                    css::classes(ui, start, attrs, stop);
                }
                continue;
            }
            if mode == 4 {
                if !close && eq(start, n, ptr!(b"img\0")) {
                    assets::discover(ui, 1, attrs, stop);
                }
                continue;
            }
            if mode == 2 {
                if !close {
                    layout::inline(ui, attrs, stop);
                }
                continue;
            }
            if eq(start, n, ptr!(b"head\0")) {
                hide = if close { 0 } else { 1 };
            } else if hide != 0 {
                continue;
            } else {
                // Replaced elements never share the floated text column.
                if line.cell != 0
                    && !eq(start, n, ptr!(b"a\0"))
                    && !eq(start, n, ptr!(b"span\0"))
                    && !eq(start, n, ptr!(b"br\0"))
                {
                    line.end_cell(ui);
                }
                let after = form.tag(ui, &mut line, start, n, attrs, stop, close, p, end);
                if after != 0 {
                    layout::unsupported(&line);
                    p = after;
                    continue;
                }
                if !close && eq(start, n, ptr!(b"img\0")) {
                    layout::unsupported(&line);
                    if mode != 5 && mode != 6 {
                        let style = css::leaf(ui, &line, start, n, attrs, stop);
                        assets::paint(ui, &mut line, attrs, stop, style);
                    }
                    continue;
                }
                let link = eq(start, n, ptr!(b"a\0"));
                let heading = n == 2
                    && (byte(start) | 32) == 104
                    && byte(start + 1) >= 49
                    && byte(start + 1) <= 54;
                let list = eq(start, n, ptr!(b"li\0"));
                let pre = eq(start, n, ptr!(b"pre\0"));
                let blockquote = eq(start, n, ptr!(b"blockquote\0"));
                let rule = eq(start, n, ptr!(b"hr\0"));
                let newline = eq(start, n, ptr!(b"br\0"));
                if !close && (rule || newline) && forms::hidden_attribute(attrs, stop) {
                    continue;
                }
                let button = eq(start, n, ptr!(b"button\0"));
                let block = heading
                    || list
                    || pre
                    || blockquote
                    || rule
                    || eq(start, n, ptr!(b"nav\0"))
                    || eq(start, n, ptr!(b"main\0"))
                    || eq(start, n, ptr!(b"aside\0"))
                    || eq(start, n, ptr!(b"form\0"))
                    || eq(start, n, ptr!(b"td\0"))
                    || eq(start, n, ptr!(b"p\0"))
                    || eq(start, n, ptr!(b"div\0"))
                    || eq(start, n, ptr!(b"center\0"))
                    || eq(start, n, ptr!(b"article\0"))
                    || eq(start, n, ptr!(b"tr\0"))
                    || eq(start, n, ptr!(b"section\0"))
                    || eq(start, n, ptr!(b"header\0"))
                    || eq(start, n, ptr!(b"footer\0"))
                    || newline
                    || eq(start, n, ptr!(b"select\0"))
                    || eq(start, n, ptr!(b"option\0"))
                    || button;
                let old_depth = line.depth;
                let mut next = line.style;
                if close {
                    let index = css::pop(ui, line.depth, start, n);
                    if index < line.depth {
                        next = css::style(ui, index);
                        line.depth = index;
                    }
                } else if line.depth < 24
                    && n > 0
                    && n <= 64
                    && !rule
                    && !newline
                    && !css::void_tag(start, n)
                    && !eq(start, n, ptr!(b"!doctype\0"))
                    && byte(stop - 1) != 47
                {
                    css::push(ui, line.depth, start, n, line.style);
                    line.depth = line.depth + 1;
                    next = css::apply(ui, start, n, attrs, stop, line.style, line.depth);
                    if blockquote {
                        next = next | css::BAR;
                    }
                }
                let node = if close { line.style } else { next };
                let natural_block = block && node & css::INLINE_BOX == 0;
                let boundary = layout::boundary(&line, old_depth, next);
                if natural_block
                    || node & css::BLOCK != 0
                    || boundary
                    || next & css::PRE != line.style & css::PRE
                {
                    let blank = line.n == 0 && line.runs == 0;
                    line.flush(ui);
                    if !close && newline && blank && line.style & css::HIDDEN == 0 {
                        line.row = line.row + 1;
                    }
                } else if link || next != line.style {
                    line.split(ui);
                }
                if !close
                    && line.depth > old_depth
                    && !link
                    && !button
                    && next & (css::INLINE_BOX | css::HIDDEN) == css::INLINE_BOX
                {
                    let e = inline::edges();
                    line.inset = min(128, line.inset + (e & 255) + ((e >> 16) & 255));
                }
                if line.depth > old_depth {
                    layout::enter_column(
                        ui,
                        &mut line,
                        old_depth,
                        !link && !button && (natural_block || next & css::BLOCK != 0),
                        next,
                    );
                }
                layout::transition(ui, &mut line, old_depth, start, next);
                if line.depth < old_depth {
                    layout::leave_column(&mut line);
                }
                line.style = next;
                if eq(start, n, ptr!(b"tr\0")) || eq(start, n, ptr!(b"table\0")) {
                    line.form_row = 0;
                } else if !close && eq(start, n, ptr!(b"td\0")) && line.form_row != 0 {
                    line.side_cell(ui, body, attrs, stop);
                }
                line.width = layout::width(ui, &line)
                    - if line.card == 0 && next & css::BAR != 0 {
                        18
                    } else {
                        0
                    };
                if link {
                    line.edges = if close || line.depth <= old_depth {
                        0
                    } else if layout::direct_item(&line, start) {
                        inline::CARD_LINK
                    } else {
                        inline::edges()
                    };
                    line.link = if close {
                        0
                    } else {
                        attr(body, attrs, stop, ptr!(b"href\0"))
                    };
                }
                if heading {
                    if !close
                        && line.card == 0
                        && (line.row > 0 || local)
                        && next & css::HIDDEN == 0
                    {
                        line.row = line.row + 1;
                    }
                    line.heading = if close {
                        0
                    } else if byte(start + 1) == 49 {
                        1
                    } else {
                        2
                    };
                }
                if next & css::HIDDEN != 0 {
                    continue;
                }
                if !close && list {
                    line.push(ui, 45);
                    line.push(ui, 32);
                }
                if rule && !close {
                    layout::unsupported(&line);
                    if line.row >= line.skip && line.row - line.skip < rows {
                        ui.panel(
                            line.margin,
                            TOP + (line.row - line.skip) * STEP + 7,
                            line.available(ui),
                            1,
                            0,
                            LINE,
                        );
                    }
                    line.row = line.row + 1;
                }
                if !close && line.link == 0 {
                    if mode == 1 {
                        javascript::element(ui, start, n, attrs, stop, p, end);
                    } else {
                        p = javascript::paint(ui, &mut line, p, start, attrs, stop);
                    }
                }
            }
            continue;
        }
        if hide == 0 && mode != 2 && mode != 4 && mode != 7 && form.option == 0 {
            let ch = next_text(p, end);
            c = ch.code;
            p = p + ch.len - 1;
            if c != 0 {
                line.push(ui, c);
            }
        }
        p = p + 1;
    }
    form.finish(ui, &line);
    line.end_cell(ui);
    line.row
}
fn address(ui: &App, p: u64, n: u64) {
    copy(ui.d + FIELD, p, n);
    set(ui.s + EDIT_LEN, n);
}
fn request(ui: &App, n: u64) {
    let local = n >= 7 && eq(ui.d + FIELD, 7, ptr!(b"luma://\0"));
    if !local && get(ui.d + NETWORK) == 4 {
        // Enabling the adapter never implicitly sends the address.
        set(ui.s + BACK, 0);
        return;
    }
    let ticket = if local { 0u64 } else { tabs::begin(ui) };
    set(ui.d + WEB_PROOF, get(ui.d + WEB_DOCS + tabs::index(ui) * 8));
    ui.request(FETCH, ticket, n);
}
// This path is only reached from an explicit confirmation, never
// from history, links, reload or scripts. The broker consumes page 30.
fn post(ui: &App, n: u64, body_len: u64) {
    let token = get(ui.d + WEB_DOCS + tabs::index(ui) * 8);
    if get(ui.d + TLS_OK) != 1
        || token == 0
        || !matches_network(ui)
        || n == 0
        || n > URL_LIMIT
        || body_len > WEB_POST_LIMIT
        || tabs::loading(ui)
    {
        tabs::erase(ui.d + WEB_POST_PAGE * 4096, WEB_POST_LIMIT);
        restore_address(ui);
        return;
    }
    set(ui.d + WEB_PROOF, token);
    set(ui.d + WEB_POST_LEN, body_len);
    let ticket = tabs::begin(ui);
    ui.request(WEB_POST, ticket, n);
}
fn matches_network(ui: &App) -> bool {
    get(ui.d + NETWORK) == 1 || get(ui.d + NETWORK) == 3
}

fn link(ui: &App, meta: u64) {
    let n = (meta >> 20) & 4095;
    let offset = meta & 0xfffff;
    if n == 0 || n > URL_LIMIT || n + offset > get(ui.s + SIZE) || n + offset > DOCUMENT_LIMIT {
        return;
    }
    let src = ui.d + BODY + offset;
    let dst = ui.d + FIELD + 3584;
    if n >= 7 && eq(src, 7, ptr!(b"luma://\0")) {
        address(ui, src, n);
        request(ui, n);
        return;
    }
    let base = ui.d + FIELD + URL_LIMIT;
    let mut len = 0u64;
    let active = min(get(ui.s + CURRENT), URL_LIMIT);
    while len < active && byte(base + len) != 35 {
        len = len + 1;
    }
    let mut prefix = 0u64;
    let mut i = 0u64;
    while i < n && byte(src + i) != 58 && byte(src + i) != 47 && byte(src + i) != 63 {
        i = i + 1;
    }
    if i == n || byte(src + i) != 58 {
        if get(ui.s + STATUS_CODE) < 100 || len < 8 || len > URL_LIMIT || byte(src) == 35 {
            return;
        }
        if byte(src) == 47 && n > 1 && byte(src + 1) == 47 {
            return;
        }
        if len >= 8 && eq(base, 8, ptr!(b"https://\0")) {
            prefix = 8;
        } else if eq(base, 7, ptr!(b"http://\0")) {
            prefix = 7;
        } else {
            return;
        }
        while prefix < len && byte(base + prefix) != 47 && byte(base + prefix) != 63 {
            prefix = prefix + 1;
        }
        let authority = prefix;
        if byte(src) != 47 {
            while prefix < len && byte(base + prefix) != 63 {
                prefix = prefix + 1;
            }
            if byte(src) != 63 {
                while prefix > authority && byte(base + prefix - 1) != 47 {
                    prefix = prefix - 1;
                }
            }
        }
        if prefix >= URL_LIMIT || prefix + n > URL_LIMIT {
            return;
        }
        copy(dst, base, prefix);
        if prefix == authority && byte(src) != 47 {
            if prefix + n == URL_LIMIT {
                return;
            }
            put(dst + prefix, 47);
            prefix = prefix + 1;
        }
    }
    i = 0;
    while i < n && byte(src + i) != 35 {
        let e = if byte(src + i) == 38 {
            entity(src + i, src + n)
        } else {
            0u64
        };
        let c = if e != 0 { e & 0x1fffff } else { byte(src + i) };
        if c <= 32 || c > 126 || prefix >= URL_LIMIT {
            return;
        }
        put(dst + prefix, c);
        prefix = prefix + 1;
        i = i + 1 + (e >> 32);
    }
    address(ui, dst, prefix);
    set(ui.s + EDIT, 2);
}

fn draw(ui: &App, rows: u64) {
    set(ui.d + WEB_FORM_FOCUS, 0);
    layout::begin_draw(ui);
    let s = ui.s;
    // Reserve drawing commands for protocol and network controls before
    // laying out an untrusted page with potentially many styled rows.
    set(
        ui.d + MODAL,
        if forms::reviewing(ui) || review::active(ui) {
            1
        } else {
            0
        },
    );
    if review::draw(ui) || forms::confirm(ui, rows) {
        return;
    }
    footer(ui, rows);
    if toolbar(ui, rows) {
        return;
    }
    let mut off = get(s + SCROLL);
    let resized = get(s + 128) != ui.w || get(s + 136) != ui.h;
    if resized && find::active(ui) {
        find::search(ui, rows);
        off = get(s + SCROLL);
    }
    if resized && off != 0 {
        let needed = layout(ui, 0, 0, 0);
        off = min(off, if needed > rows { needed - rows } else { 0 });
        set(s + SCROLL, off);
    }
    set(s + 128, ui.w);
    set(s + 136, ui.h);
    // A solid reading pane keeps the text legible over any wallpaper
    // behind the translucent window.
    ui.panel(18, 149, ui.w - 36, ui.h - 215, 8, INK);
    if start::visible(ui) {
        start::page(ui);
        return;
    }
    let total = layout(ui, off, rows, 0);
    if forms::focused(ui) && !tabs::loading(ui) {
        set(ui.d + WEB_FORM_FOCUS, 1);
    }
    if total == 0 {
        let code = get(s + STATUS_CODE);
        ui.title(
            43,
            188,
            WHITE,
            if code == 0 {
                web::NEW_TAB.addr()
            } else {
                web::PAGE_UNAVAILABLE.addr()
            },
        );
        ui.label(
            43,
            234,
            SOFT,
            match code {
                0 => web::OPEN_PAGE_TO_SEARCH.addr(),
                1 => web::RESTART_WITH_NETWORK.addr(),
                2 => web::CHECK_ADDRESS.addr(),
                3 => web::HOST_NOT_FOUND.addr(),
                4 => web::SERVER_NOT_RESPONDING.addr(),
                5 => web::INVALID_RESPONSE.addr(),
                6 => web::PAGE_TOO_LARGE.addr(),
                7 => web::UNSUPPORTED_FORMAT.addr(),
                10 => web::CHECK_CERTIFICATE.addr(),
                11 => web::SECURE_CONNECTION_FAILED.addr(),
                12 => web::ETHERNET_REQUIRED.addr(),
                13 => web::REDIRECT_BLOCKED.addr(),
                301 | 302 | 303 | 307 | 308 => web::REDIRECT_UNAVAILABLE.addr(),
                200 if get(s + SIZE) > 0 => web::PAGE_NO_LAYOUT.addr(),
                204 => web::PAGE_NO_CONTENT.addr(),
                401 => web::PAGE_SIGN_IN.addr(),
                403 => web::PAGE_DENIED.addr(),
                404 => web::PAGE_NOT_FOUND.addr(),
                429 => web::PAGE_RATE_LIMIT.addr(),
                _ if code >= 500 && code <= 599 => web::PAGE_SERVICE_ERROR.addr(),
                _ => web::NO_READABLE_CONTENT.addr(),
            },
        );
    }
    let last = if total > rows { total - rows } else { 0u64 };
    set(s + LAST, last);
    if last > 0 {
        let track = rows * STEP - 4;
        let mut size = div(track * rows, total);
        if size < 18 {
            size = 18;
        }
        ui.panel(ui.w - 14, TOP, 5, track, 2, LINE);
        ui.panel(
            ui.w - 14,
            TOP + div(min(off, last) * (track - size), last),
            5,
            size,
            2,
            MINT,
        );
    }
    scroll_position(ui, last);
}
pub fn update(ui: &App) {
    event(ui);
    if (ui.ev == KEY || ui.ev == CLICK || ui.ev == WEB_ARRIVED || ui.ev == WEB_AUTH_RESULT)
        && get(ui.d + OP) == 0
    {
        review::prepare(ui);
    }
}
fn event(ui: &App) {
    tabs::init(ui);
    if ui.ev == KEY || ui.ev == CLICK || ui.ev == LOAD || ui.ev == REPLY {
        set(ui.d + COOKIES_CLEARED, 0);
    }
    if ui.ev == WEB_CANCEL {
        tabs::cancel_all(ui);
        return;
    }
    if ui.ev == FLOW_TAB {
        // Save the previous tab including its address draft and find query.
        // A full browser never replaces a document to admit a workflow.
        if ui.a == 1 && tabs::room(ui) {
            tabs::shortcut(ui, true);
            ui.request(FLOW_TAB, 0, 0);
        } else if ui.a == 0 {
            tabs::shortcut(ui, false);
        }
        return;
    }
    let s = ui.s;
    let rows = div(ui.h - 60 - TOP, STEP);
    let off = get(s + SCROLL);
    let home_click = ui.ev == CLICK && start::visible(ui);
    if ui.ev == REPLY || ui.ev == LOAD {
        assets::reset(ui);
        forms::reset(ui);
        receive(ui);
        if ui.ev == REPLY && ui.b == WEB_REVIEW_CODE {
            review::oauth(ui);
        }
    } else if ui.ev == WEB_AUTH_RESULT {
        review::auth_result(ui);
    } else if ui.ev == WEB_ARRIVED {
        if get(ui.d + WEB_KIND) == WEB_FETCH_KIND {
            review::arrived(ui);
        } else {
            assets::arrived(ui);
        }
    } else if ui.ev == DRAW {
        draw(ui, rows);
    } else if ui.ev == WEB_SCROLL {
        if get(s + EDIT) == 0
            && !find::active(ui)
            && !forms::focused(ui)
            && !forms::reviewing(ui)
            && !review::active(ui)
            && !tabs::loading(ui)
            && !start::visible(ui)
        {
            let step = 3 * min(ui.b, 4);
            if ui.a == 1 {
                set(s + SCROLL, off - min(step, off));
            } else if ui.a == 2 {
                set(s + SCROLL, min(off + step, get(s + LAST)));
            }
        }
    } else if forms::reviewing(ui) {
        forms::handle(ui, rows);
    } else if ui.key(11) || (clear_hit(ui) && !review::active(ui)) {
        tabs::cancel_all(ui);
        set(ui.d + COOKIES_CLEARED, 1);
        ui.request(WEB_CLEAR, 0, 0);
    } else if review::active(ui) {
        review::handle(ui);
    } else if network_click(ui) {
        return;
    } else if tabs::loading(ui) {
        if !tabs::handle(ui) {
            loading_input(ui);
        }
    } else if (ui.key(19) || css_hit(ui)) && assets::has_css(ui) {
        assets::begin(ui, 3);
    } else if forms::handle(ui, rows)
        || find::handle(ui, rows)
        || tabs::handle(ui)
        || navigation(ui, rows)
    {
        return;
    } else if ui.key(135) {
        assets::begin(ui, 1);
    } else if ui.key(134) {
        assets::begin(ui, 2);
        set(s + SCROLL, 0);
    } else if ui.key(141) && off > 0 {
        set(s + SCROLL, off - 1);
    } else if ui.key(143) {
        set(s + SCROLL, min(off + 1, get(s + LAST)));
    } else if home_click {
        start::page(ui);
    } else if ui.ev == CLICK && ui.b >= TOP && ui.b < TOP + STEP * rows {
        if ui.a >= ui.w - 19 {
            set(
                s + SCROLL,
                div(get(s + LAST) * (ui.b - TOP), rows * STEP - 1),
            );
            return;
        }
        if layout::click(ui, off) {
            return;
        }
        let line = div(ui.b - TOP, STEP);
        let meta = get(s + ROWS + line * 8);
        let x = get(s + ROW_X + line * 8);
        if meta != 0 && ui.a >= x && ui.a < x + (meta >> 32) {
            if assets::click(ui, meta) {
                return;
            }
            if (meta & 0xffffffff) < 65536 {
                javascript::run(ui, meta & 65535);
            } else {
                link(ui, meta);
            }
        }
    }
}
