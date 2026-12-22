//! Drawing and hit testing use the same visible rectangles. Text editing
//! moves and deletes whole UTF-8 characters, including prefilled values.
use super::*;

// Sixteen left edges in the space between the password mask and URL buffer.
const LEFT_X: u64 = 224;
const CAUTION: u64 = 0xab442a;

fn error(d: u64, i: u64) -> u64 {
    if get(d + INVALID) == i + 1 {
        get(d + ERROR)
    } else {
        0
    }
}
fn caption(r: u64, kind: u64) -> u64 {
    if get(r + LABEL_LEN) != 0 {
        return r + HINT;
    }
    match kind {
        TICK | RADIO => web::FORM_CHECK.addr(),
        SEND => web::FORM_SEND.addr(),
        RESET => web::FORM_RESET.addr(),
        _ => r + HINT,
    }
}
fn caption_size(r: u64, p: u64) -> u64 {
    if p == r + HINT {
        get(r + LABEL_LEN)
    } else {
        string(p)
    }
}
// Cursor geometry and hit testing use the mask too. Never pass a password
// pointer to a paint command or measure the shapes of the underlying text.
fn display(d: u64, r: u64) -> u64 {
    if get(r + KIND) != PASSWORD {
        return r + VALUE;
    }
    let mut i = 0u64;
    while i < get(r + LENGTH) {
        put(d + MASK + i, 42);
        i = i + 1;
    }
    d + MASK
}
fn show_text(ui: &App, d: u64, r: u64, x: u64, y: u64, w: u64, focus: bool, required: bool) {
    let edge = if required {
        CAUTION
    } else if focus {
        MINT
    } else {
        LINE
    };
    ui.control(x, y, w, 38, 10, edge);
    ui.panel(
        x + 1,
        y + 1,
        w - 2,
        36,
        9,
        if focus { INK } else { 0xf6f9fa },
    );
    let value = display(d, r);
    let n = get(r + LENGTH);
    let at = get(r + CARET_AT);
    let first = if focus {
        from_end(value, at, w - 30)
    } else {
        0
    };
    let text = value + first;
    if n == 0 {
        let p = if required {
            web::FORM_REQUIRED.addr()
        } else if get(r + KIND) == PASSWORD && get(r + LABEL_LEN) == 0 {
            web::FORM_PASSWORD.addr()
        } else {
            r + HINT
        };
        ui.words(
            CAPTION,
            x + 14,
            y + 11,
            if required { CAUTION } else { SOFT },
            p,
            fit(p, caption_size(r, p), w - 30),
            0,
        );
    } else {
        ui.words(
            CAPTION,
            x + 14,
            y + 11,
            WHITE,
            text,
            fit(text, n - first, w - 30),
            0,
        );
    }
    if focus {
        ui.panel(x + 13 + measure(text, at - first), y + 9, 2, 20, 1, MINT);
    }
}
pub(super) fn draw(ui: &App, line: &Layout, d: u64, i: u64, row: u64, align: u64, side: u64) {
    let r = slot(d, i);
    set(r + TOP_Y, 0);
    set(r + ROW, row);
    if row < line.skip
        || row - line.skip + 1 >= line.rows
        || get(ui.d + NPAINT) + 6 > ui.command_limit
    {
        return;
    }
    let y = TOP + (row - line.skip) * STEP;
    let max_w = if side == 0 { ui.w - 60 } else { 218 };
    let mut w = min(448, max_w);
    let mut x = if side == 1 {
        (ui.w - 448) >> 1
    } else if side == 2 {
        (ui.w >> 1) + 6
    } else {
        css::left(ui, align, w)
    };
    let kind = get(r + KIND);
    let issue = error(d, i);
    if kind == BLOCKED || issue == 1 || issue == 2 {
        let p = if issue == 2 {
            web::FORM_LONG.addr()
        } else {
            web::FORM_BLOCKED.addr()
        };
        w = max_w;
        if side == 0 {
            x = css::left(ui, align, w);
        }
        ui.panel(x, y, w, 36, 10, 0xffeee6);
        ui.words(
            CAPTION,
            x + 13,
            y + 11,
            CAUTION,
            p,
            fit(p, string(p), w - 24),
            0,
        );
    } else {
        let focus = get(d + FOCUS) == i + 1;
        if text_field(kind) {
            show_text(ui, d, r, x, y, w, focus, issue == 3);
        } else {
            let p = caption(r, kind);
            let len = fit(p, caption_size(r, p), max_w - 46);
            let width = measure(p, len);
            if choice(kind) {
                let on = get(r + CHECK) != 0;
                let edge = if issue == 3 {
                    CAUTION
                } else if on || focus {
                    MINT
                } else {
                    SOFT
                };
                w = width + 42;
                x = css::left(ui, align, w);
                let radius = if kind == RADIO { 11u64 } else { 6 };
                ui.control(x, y + 8, 22, 22, radius, edge);
                ui.panel(x + 2, y + 10, 18, 18, radius - 2, INK);
                if on {
                    ui.panel(x + 5, y + 13, 12, 12, radius - 5, MINT);
                }
                ui.words(
                    CAPTION,
                    x + 33,
                    y + 11,
                    if issue == 3 { CAUTION } else { WHITE },
                    p,
                    len,
                    0,
                );
            } else {
                if side == 0 {
                    w = if width < 78 { 120 } else { width + 42 };
                    x = css::left(ui, align, w);
                }
                ui.control(x, y, w, 38, 11, if kind == SEND { PEACH } else { LIT });
                ui.words(
                    CENTER,
                    x,
                    y + 11,
                    if kind == SEND { INK } else { WHITE },
                    p,
                    len,
                    w,
                );
            }
        }
    }
    set(d + LEFT_X + i * 8, x);
    set(r + WIDTH, w);
    set(r + TOP_Y, y);
}

fn caret(d: u64, r: u64, origin: u64, x: u64, focused: bool) {
    let p = display(d, r);
    let n = get(r + LENGTH);
    let width = get(r + WIDTH) - 30;
    let mut i = if focused {
        from_end(p, get(r + CARET_AT), width)
    } else {
        0
    };
    let stop = i + fit(p + i, n - i, width);
    let mut left = origin + 14;
    while i < stop {
        let ch = utf8::decode(p + i, stop - i);
        let advance = widths::advance(ch.code);
        if x < left + (advance >> 1) {
            break;
        }
        left = left + advance;
        i = i + ch.len;
    }
    set(r + CARET_AT, i);
}

fn edit(r: u64, key: u64) {
    let value = r + VALUE;
    let mut pos = get(r + CARET_AT);
    let mut n = get(r + LENGTH);
    if key == 140 && pos > 0 {
        pos = utf8::previous(value, pos);
    } else if key == 142 && pos < n {
        pos = pos + utf8::decode(value + pos, n - pos).len;
    } else if (key == 8 && pos > 0) || (key == 127 && pos < n) {
        if key == 8 {
            pos = utf8::previous(value, pos);
        }
        let len = utf8::decode(value + pos, n - pos).len;
        n = n - len;
        copy(value + pos, value + pos + len, n - pos);
        let mut i = 0u64;
        while i < len {
            put(value + n + i, 0);
            i = i + 1;
        }
    } else if key >= 32 && key < 127 && n < get(r + MAX_LEN) {
        let mut i = n;
        while i > pos {
            put(value + i, byte(value + i - 1));
            i = i - 1;
        }
        put(value + pos, key);
        pos = pos + 1;
        n = n + 1;
    }
    set(r + LENGTH, n);
    set(r + CARET_AT, pos);
}
fn click(ui: &App, d: u64, rows: u64) -> bool {
    let prev = get(d + FOCUS);
    set(d + FOCUS, 0);
    set(d + ERROR, 0);
    let mode = get(ui.s + EDIT);
    if mode >= 2 && mode <= 4 {
        let p = ui.d + FIELD;
        let n = get(ui.s + EDIT_LEN);
        if fit(p, n, ui.w - 332) < n {
            return false;
        }
    }
    let mut i = 0u64;
    while i < get(d + USED) {
        let r = slot(d, i);
        let y = get(r + TOP_Y);
        let x = get(d + LEFT_X + i * 8);
        if y != 0 && ui.hit(x, y, get(r + WIDTH), 38) {
            let kind = get(r + KIND);
            restore_address(ui);
            find::cancel(ui);
            if kind == BLOCKED {
                // A click on a blocked password or POST field must never
                // redirect subsequent typing to the address bar.
                set(d + FOCUS, i + 1);
            } else if text_field(kind) {
                set(d + FOCUS, i + 1);
                caret(d, r, x, ui.a, prev == i + 1);
            } else if choice(kind) {
                set(d + FOCUS, i + 1);
                choose(d, r);
            } else if kind == RESET {
                let group = get(r + GROUP);
                let mut j = 0u64;
                while j < get(d + USED) {
                    let s = slot(d, j);
                    if get(s + GROUP) == group {
                        tabs::erase(s, STRIDE);
                    }
                    j = j + 1;
                }
            } else if kind == SEND {
                query::preview(ui, d, i, rows);
            }
            return true;
        }
        i = i + 1;
    }
    false
}
pub(super) fn handle(ui: &App, d: u64, rows: u64) -> bool {
    if ui.ev == CLICK {
        return click(ui, d, rows);
    }
    let f = get(d + FOCUS);
    if ui.ev != KEY || f == 0 || f > get(d + USED) {
        return false;
    }
    if get(ui.s + EDIT) != 0
        || find::active(ui)
        || ui.key(19)
        || ui.key(11)
        || ui.key(6)
        || ui.key(12)
        || ui.key(134)
        || ui.key(135)
    {
        set(d + FOCUS, 0);
        return false;
    }
    let r = slot(d, f - 1);
    let key = ui.a;
    if key == 13 {
        if get(r + KIND) == BLOCKED {
            return true;
        }
        query::preview(ui, d, f - 1, rows);
        return true;
    }
    if (key >= 32 && key <= 127) || key == 8 || key == 140 || key == 142 {
        set(d + ERROR, 0);
        if choice(get(r + KIND)) {
            if key == 32 {
                choose(d, r);
            }
        } else if text_field(get(r + KIND)) {
            edit(r, key);
        }
        return true;
    }
    false
}
