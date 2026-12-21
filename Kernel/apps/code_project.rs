//! Project navigator and creation form. The kernel supplies a bounded
//! listing for this document. Only the displayed opaque ID is sent back.
use super::*;

const FORM: u64 = 120;
const FOCUS: u64 = 128; // 0 edits the name, 1..=8 select a file.
const TYPED: u64 = 136;
const OVERFLOW: u64 = 152;
const BAD_NAME: u64 = 6;
const REJECTED: u64 = 7;

pub(super) fn clear(ui: &App) {
    set(ui.s + FORM, 0);
    set(ui.s + FOCUS, 0);
    set(ui.s + TYPED, 0);
    set(ui.s + TYPED + 8, 0);
    set(ui.s + OVERFLOW, 0);
}

fn folder(ui: &App) -> bool {
    byte(ui.d + CODE_FOLDER) != 0
}

pub(super) fn reply(ui: &App, op: u64, ok: bool) {
    if ok && op != CODE_PROJECT_LIST {
        // LOAD has replaced the shared source buffer. No old editor state
        // or pending commit message may carry over to this file.
        set(ui.s + VIEW, SOURCE);
        return;
    }
    set(ui.s + VIEW, CODE_PROJECT_LIST);
    if op == CODE_PROJECT_LIST {
        clear(ui);
        set(
            ui.s + FORM,
            if ok && folder(ui) {
                CODE_FILE_NEW
            } else {
                CODE_PROJECT_NEW
            },
        );
    }
    if !ok {
        set(ui.s + HINT, REJECTED);
    }
}

pub(super) fn breadcrumb(ui: &App) {
    let scope = if folder(ui) {
        ui.d + CODE_FOLDER
    } else {
        desktop::CODE_NAME.addr()
    };
    let parent = script_window::pixels(scope);
    let name = ui.d + NAME;
    let width = script_window::pixels(name);
    let mut x = 38u64;
    // The logical line/column display owns the rightmost 238 pixels.
    if parent + width + 334 <= ui.w {
        ui.label(x, 111, SOFT, scope);
        ui.label(x + parent + 10, 111, SOFT, ptr!(b"/\0"));
        x = x + parent + 30;
    }
    ui.strong(x, 111, WHITE, name);
}

fn entry(ui: &App, row: u64) -> u64 {
    ui.d + CODE_FILES + CODE_FILE_STRIDE * row
}

fn current(ui: &App, name: u64) -> bool {
    let mut i = 0u64;
    while i < 16 && byte(name + i) == byte(ui.d + NAME + i) {
        if byte(name + i) == 0 {
            return true;
        }
        i = i + 1;
    }
    false
}

fn open(ui: &App, e: &Editor, row: u64) {
    let p = entry(ui, row);
    if current(ui, p) {
        set(ui.s + VIEW, SOURCE);
        set(ui.s + HINT, 0);
    } else {
        action(ui, e, CODE_FILE_OPEN, get(p + 16));
    }
}

// Bound localized help and longer service diagnostics without slicing
// a multi-byte character. The card reserves two rows for this text.
fn explain(ui: &App, x: u64, y: u64, width: u64, p: u64, color: u64) {
    let n = string(p);
    let mut start = 0u64;
    let mut row = 0u64;
    while row < 2 && start < n {
        let mut i = start;
        let mut gap = start;
        let mut used = 0u64;
        while i < n {
            let c = utf8::decode(p + i, n - i);
            if c.code == 32 {
                gap = i;
            }
            used = used + widths::advance(c.code);
            if used > width {
                break;
            }
            i = i + c.len;
        }
        if i < n && gap > start {
            i = gap;
        }
        ui.words(CAPTION, x, y + row * 20, color, p + start, i - start, 0);
        start = if i < n && byte(p + i) == 32 { i + 1 } else { i };
        row = row + 1;
    }
}

fn list(ui: &App, e: &Editor, x: u64, width: u64, total: u64) {
    let step = min(36, div(ui.h - 183, CODE_FILE_LIMIT));
    let focus = get(ui.s + FOCUS);
    let mut i = 0u64;
    while i < total {
        let y = 148 + step * i;
        let p = entry(ui, i);
        if ui.hit(x + 8, y, width - 16, step - 2) {
            open(ui, e, i);
            return;
        }
        if ui.ev == DRAW {
            let selected = focus == i + 1;
            let active = current(ui, p);
            let tint = if selected {
                PEACH
            } else if active {
                0xd9f4ed
            } else {
                INK
            };
            let color = if selected {
                INK
            } else if active {
                MINT
            } else {
                WHITE
            };
            ui.control(x + 8, y, width - 16, step - 2, 8, tint);
            let middle = y + (step >> 1);
            ui.panel(
                x + 17,
                middle - 4,
                7,
                7,
                3,
                if selected || active { color } else { LINE },
            );
            // Long names may contain fifteen wide Latin capitals.
            if script_window::pixels(p) <= width - 49 {
                ui.label(x + 33, middle - 8, color, p);
            } else {
                ui.small(x + 33, middle - 7, color, p);
            }
        }
        i = i + 1;
    }
}

fn valid_name(p: u64, n: u64) -> bool {
    if n == 0 || byte(p + n - 1) == 46 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        if !((c >= 48 && c <= 57)
            || ((c | 32) >= 97 && (c | 32) <= 122)
            || (i > 0 && (c == 45 || c == 46 || c == 95)))
        {
            return false;
        }
        i = i + 1;
    }
    true
}

fn edit(ui: &App, e: &Editor, total: u64, submit: bool) {
    let focus = min(get(ui.s + FOCUS), total);
    let p = ui.s + TYPED;
    let n = min(string(p), 15);
    if ui.key(141) && total != 0 {
        set(ui.s + FOCUS, if focus == 0 { total } else { focus - 1 });
    } else if ui.key(143) && total != 0 {
        set(ui.s + FOCUS, if focus == total { 0 } else { focus + 1 });
    } else if ui.key(13) && focus > 0 {
        open(ui, e, focus - 1);
    } else if submit || ui.key(13) {
        if !valid_name(p, n) || get(ui.s + OVERFLOW) != 0 {
            set(ui.s + HINT, BAD_NAME);
            return;
        }
        set(ui.d + CODE_INPUT_NAME, get(p));
        set(ui.d + CODE_INPUT_NAME + 8, get(p + 8));
        action(ui, e, get(ui.s + FORM), 0);
    } else if ui.key(8) {
        set(ui.s + OVERFLOW, 0);
        set(ui.s + FOCUS, 0);
        set(ui.s + HINT, 0);
        if n > 0 {
            put(p + n - 1, 0);
        }
    } else if ui.ev == KEY && ui.a >= 32 && ui.a <= 126 {
        set(ui.s + FOCUS, 0);
        if n == 15 {
            // Never silently submit a truncated name.
            set(ui.s + OVERFLOW, 1);
            set(ui.s + HINT, BAD_NAME);
        } else {
            put(p + n, ui.a);
            put(p + n + 1, 0);
            set(ui.s + HINT, 0);
        }
    }
}

fn form(ui: &App, e: &Editor, x: u64, w: u64, total: u64) {
    let file = get(ui.s + FORM) == CODE_FILE_NEW;
    let left = w >> 1;
    let bottom = ui.h - 84;
    if folder(ui) && ui.hit(x, 115, w, 34) {
        let mode = if ui.a < x + left {
            CODE_FILE_NEW
        } else {
            CODE_PROJECT_NEW
        };
        if mode != get(ui.s + FORM) {
            clear(ui);
            set(ui.s + FORM, mode);
            set(ui.s + HINT, 0);
        }
        return;
    }
    if ui.hit(x, 190, w, 40) {
        set(ui.s + FOCUS, 0);
        return;
    }
    if ui.ev != DRAW {
        edit(ui, e, total, ui.hit(x, bottom, w, 40));
        return;
    }
    if folder(ui) {
        ui.control(x, 115, left - 3, 34, 10, if file { PEACH } else { LIT });
        ui.control(
            x + left + 3,
            115,
            w - left - 3,
            34,
            10,
            if file { LIT } else { PEACH },
        );
        ui.center(
            x,
            125,
            left - 3,
            if file { INK } else { WHITE },
            desktop::IDE_ADD_FILE.addr(),
        );
        ui.center(
            x + left + 3,
            125,
            w - left - 3,
            if file { WHITE } else { INK },
            desktop::IDE_NEW_PROJECT.addr(),
        );
    } else {
        ui.strong(x, 125, WHITE, desktop::IDE_NEW_PROJECT.addr());
    }
    let field = if file {
        desktop::IDE_FILE_NAME.addr()
    } else {
        desktop::IDE_NAME.addr()
    };
    ui.small(x, 166, SOFT, field);
    let p = ui.s + TYPED;
    let active = get(ui.s + FOCUS) == 0 && get(ui.d + ACTIVE) != 0;
    ui.panel(x, 190, w, 40, 11, if active { MINT } else { LINE });
    ui.panel(x + 1, 191, w - 2, 38, 10, INK);
    ui.label(x + 12, 203, WHITE, p);
    if active {
        ui.panel(x + 12 + script_window::pixels(p), 201, 2, 18, 0, PEACH);
    }
    let flag = get(ui.s + HINT);
    let notice = hint(ui);
    let text = if flag == BAD_NAME {
        desktop::IDE_LIMIT.addr()
    } else if flag == REJECTED {
        if byte(line(ui, 0)) != 0 {
            line(ui, 0)
        } else {
            desktop::IDE_PROJECT_ERROR.addr()
        }
    } else if notice != 0 {
        notice
    } else if file && total == CODE_FILE_LIMIT {
        desktop::IDE_PROJECT_FULL.addr()
    } else if file {
        desktop::IDE_FILE_HINT.addr()
    } else {
        desktop::IDE_MAIN_HINT.addr()
    };
    let color = if flag == SAVED {
        MINT
    } else if flag != 0 {
        0x984409
    } else {
        SOFT
    };
    explain(ui, x, 246, w, text, color);
    ui.button(x, bottom, w, desktop::IDE_CREATE.addr(), true);
}

pub(super) fn show(ui: &App, e: &Editor) {
    let width = min(ui.w - 48, 746);
    let x = (ui.w - width) >> 1;
    let rail = 228u64;
    let has = folder(ui);
    let total = if has {
        min(get(ui.d + CODE_FILE_COUNT), CODE_FILE_LIMIT)
    } else {
        0
    };
    if ui.ev == DRAW {
        ui.panel(x, 100, width, ui.h - 124, 15, INK);
        ui.panel(x + rail, 114, 1, ui.h - 152, 0, LINE);
        if has {
            ui.strong(x + 16, 117, WHITE, ui.d + CODE_FOLDER);
            ui.panel(x + 16, 140, rail - 32, 1, 0, LINE);
        } else {
            ui.icon(x + 20, 127, 44, FILES);
            ui.strong(x + 20, 189, WHITE, desktop::CODE_NAME.addr());
            explain(
                ui,
                x + 20,
                220,
                rail - 40,
                desktop::IDE_OPEN_HINT.addr(),
                SOFT,
            );
            ui.button(
                x + 20,
                ui.h - 84,
                rail - 40,
                desktop::APP_FILES.addr(),
                false,
            );
        }
    }
    if has {
        list(ui, e, x, rail, total);
    } else if ui.hit(x + 20, ui.h - 84, rail - 40, 40) {
        ui.request(LAUNCH, FILES, 0);
        return;
    }
    form(ui, e, x + rail + 18, width - rail - 36, total);
}
