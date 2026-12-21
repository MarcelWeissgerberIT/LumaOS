//! Read-only block preview for the current note. Only glyphs and panels
//! leave this app. Links, HTML and code are never opened or evaluated.
use super::*;

pub fn matches(name: u64) -> bool {
    let n = min(string(name), 15);
    n >= 3
        && byte(name + n - 3) == 46
        && (byte(name + n - 2) | 32) == 109
        && (byte(name + n - 1) | 32) == 100
}

// All six new plan templates have a title and three empty sections.
// Put typing under the second one (next steps). Never reposition a
// populated document, or depend on the language active when it opens.
pub fn initial_cursor(e: &Editor, fallback: u64) -> u64 {
    let end = e.data + e.len;
    let mut p = e.data;
    let mut steps = 0u64;
    let mut section = 0u64;
    while section < 4 {
        let marks = if section == 0 { 1u64 } else { 2u64 };
        if run(p, end, 35) != p + marks || p + marks >= end || byte(p + marks) != 32 {
            return fallback;
        }
        while p < end && byte(p) != 10 {
            p = p + 1;
        }
        if p == end {
            return fallback;
        }
        p = p + 1;
        if section == 2 {
            steps = p - e.data;
        }
        if section < 3 {
            if p == end || byte(p) != 10 {
                return fallback;
            }
            p = p + 1;
        }
        section = section + 1;
    }
    if p == end {
        steps
    } else {
        fallback
    }
}

const BULLET: u64 = 1;
const TODO: u64 = 2;
const DONE: u64 = 3;
const QUOTE: u64 = 4;
const LEFT: u64 = 44;
const TOP: u64 = 110;
const STEP: u64 = 28;
const SCROLL: u64 = 48;
const LIMIT: u64 = 56;

// Reserve space for both the title and footer, even at minimum window size.
fn height(ui: &App) -> u64 {
    ui.h - 204
}

pub fn scroll(ui: &App) {
    let offset = get(ui.s + SCROLL);
    let limit = get(ui.s + LIMIT);
    let h = height(ui);
    let step = if ui.key(140) || ui.key(142) {
        h - 36
    } else {
        STEP
    };
    if ui.key(141) || ui.key(140) {
        set(ui.s + SCROLL, offset - min(step, offset));
    } else if ui.key(143) || ui.key(142) {
        set(ui.s + SCROLL, min(offset + step, limit));
    } else if ui.hit(ui.w - 46, TOP, 22, h) {
        let y = ui.b - TOP;
        set(
            ui.s + SCROLL,
            min(div(limit * (y - min(y, 10)), h - 20), limit),
        );
    }
}

fn spaces(mut p: u64, end: u64) -> u64 {
    while p < end && (byte(p) == 32 || byte(p) == 9) {
        p = p + 1;
    }
    p
}

fn run(mut p: u64, end: u64, c: u64) -> u64 {
    while p < end && byte(p) == c {
        p = p + 1;
    }
    p
}

// Decode the literal punctuation used by project reports into a single
// temporary row, after block recognition. Escapes cannot introduce syntax.
fn literal(p: u64, end: u64) -> u64 {
    let c = byte(p);
    if c == 92 && p + 1 < end {
        let next = byte(p + 1);
        if (next >= 33 && next <= 47)
            || (next >= 58 && next <= 64)
            || (next >= 91 && next <= 96)
            || (next >= 123 && next <= 126)
        {
            return next | (2 << 8);
        }
    }
    if c == 38 && p + 4 <= end && byte(p + 2) == 116 && byte(p + 3) == 59 {
        if byte(p + 1) == 108 {
            return 60 | (4 << 8);
        }
        if byte(p + 1) == 103 {
            return 62 | (4 << 8);
        }
    }
    c | (1 << 8)
}

struct Row {
    next: u64,
    bytes: u64,
}
fn wrap(mut p: u64, end: u64, style: u64, width: u64, out: u64) -> Row {
    let mut px = 0u64;
    let mut n = 0u64;
    let mut gap = 0u64;
    let mut at = 0u64;
    while p < end {
        let ch = utf8::decode(p, end - p);
        let token = if style == LABEL || ch.len > 1 {
            byte(p) | (ch.len << 8)
        } else {
            literal(p, end)
        };
        let code = if ch.len > 1 { ch.code } else { token & 255 };
        let advance = widths::advance(code);
        px = px
            + match style {
                LABEL => 12 * utf8::cells(code),
                HEADING => 2 * advance,
                STRONG => advance + 2,
                _ => advance,
            };
        if px > width || n + ch.len > TEXT_BYTES {
            if gap > 0 && code != 32 {
                return Row {
                    next: spaces(at, end),
                    bytes: gap,
                };
            }
            break;
        }
        if code == 32 && style != LABEL {
            gap = n;
            at = p;
        }
        put(out + n, if code == 9 { 32 } else { token & 255 });
        let mut i = 1u64;
        while i < ch.len {
            put(out + n + i, byte(p + i));
            i = i + 1;
        }
        p = p + (token >> 8);
        n = n + ch.len;
    }
    Row {
        next: if style == LABEL { p } else { spaces(p, end) },
        bytes: n,
    }
}

fn decoration(ui: &App, y: u64, mark: u64) {
    match mark {
        BULLET => ui.panel(LEFT + 5, y + 10, 8, 8, 4, MINT),
        TODO => {
            ui.panel(LEFT, y + 5, 18, 18, 5, SOFT);
            ui.panel(LEFT + 2, y + 7, 14, 14, 3, INK);
        }
        DONE => {
            ui.panel(LEFT, y + 5, 18, 18, 5, MINT);
            ui.center(LEFT, y + 6, 18, INK, ptr!(b"x\0"));
        }
        QUOTE => ui.panel(LEFT, y + 1, 4, 26, 2, MINT),
        _ => {}
    }
}

fn layout(ui: &App, e: &Editor, offset: u64) -> u64 {
    let mut p = e.data;
    let end = p + e.len;
    let mut fence = 0u64;
    let mut count = 0u64;
    let mut y = 0u64;
    let out = ui.s + 256;
    while p < end {
        let start = p;
        while p < end && byte(p) != 10 && byte(p) != 13 {
            p = p + 1;
        }
        let last = p;
        if p < end && byte(p) == 13 {
            p = p + 1;
        }
        if p < end && byte(p) == 10 {
            p = p + 1;
        }
        let mut i = spaces(start, last);
        let c = if i < last { byte(i) } else { 0 };
        if i - start <= 3 && (c == 96 || c == 126) {
            let at = run(i, last, c);
            if fence == 0 && at - i >= 3 {
                fence = c;
                count = at - i;
                continue;
            }
            if fence == c && at - i >= count && spaces(at, last) == last {
                fence = 0;
                continue;
            }
        }
        let mut style = CAPTION;
        let mut mark = 0u64;
        if fence != 0 {
            style = LABEL;
            i = start;
        } else if i == last {
            y = y + 10;
            continue;
        } else if c == 35 {
            let at = run(i, last, c);
            if at - i <= 6 && spaces(at, last) > at {
                style = if at - i == 1 { HEADING } else { STRONG };
                i = spaces(at, last);
            }
        } else if c == 62 {
            mark = QUOTE;
            i = spaces(i + 1, last);
        } else if (c == 45 || c == 42 || c == 43) && spaces(i + 1, last) > i + 1 {
            mark = BULLET;
            i = spaces(i + 1, last);
            if i + 3 <= last
                && byte(i) == 91
                && byte(i + 2) == 93
                && (i + 3 == last || spaces(i + 3, last) > i + 3)
            {
                let state = byte(i + 1);
                if state == 32 || (state | 32) == 120 {
                    mark = if state == 32 { TODO } else { DONE };
                    i = spaces(i + 3, last);
                }
            }
        }
        let indent = if style == LABEL {
            12
        } else if mark != 0 {
            30
        } else {
            0
        };
        let pitch = if style == HEADING { 38 } else { STEP };
        let color = if style == HEADING || style == STRONG {
            PEACH
        } else if mark == DONE || mark == QUOTE {
            SOFT
        } else {
            WHITE
        };
        loop {
            let row = wrap(i, last, style, ui.w - 2 * (LEFT + indent), out);
            if y >= offset && y + pitch <= offset + height(ui) {
                let top = TOP + y - offset;
                if style == LABEL {
                    ui.panel(LEFT, top, ui.w - 2 * LEFT, pitch, 0, LIT);
                } else {
                    decoration(ui, top, mark);
                }
                ui.words(style, LEFT + indent, top + 6, color, out, row.bytes, 0);
            }
            y = y + pitch;
            if row.next >= last {
                break;
            }
            i = row.next;
            if mark != QUOTE {
                mark = 0;
            }
        }
    }
    y
}

pub fn paint(ui: &App, e: &Editor) {
    let offset = get(ui.s + SCROLL);
    let h = height(ui);
    let before = get(ui.d + NPAINT);
    let total = layout(ui, e, offset);
    let limit = total - min(total, h);
    set(ui.s + LIMIT, limit);
    if offset > limit {
        // The text reflowed after a resize. Repeat only the preview commands.
        set(ui.s + SCROLL, limit);
        set(ui.d + NPAINT, before);
        layout(ui, e, limit);
    }
    if limit > 0 {
        let thumb = h - min(h - div(h * h, total), h - 20);
        let y = div(min(offset, limit) * (h - thumb), limit);
        ui.panel(ui.w - 36, TOP, 4, h, 2, LIT);
        ui.panel(ui.w - 36, TOP + y, 4, thumb, 2, MINT);
    }
}
