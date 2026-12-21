//! One EL0 instance per window. The kernel supplies a validated view on
//! page 3. Only slot numbers, button numbers and a bounded form can leave
//! the window. Neither the file name nor any displayed text is executable.
use super::*;
use crate::script_abi as ls;

// Private page 1. The first 32 bytes belong to Editor. Drafts are separate
// from page 2 because EL1 clears the transfer buffer after every request.
const FOCUS: u64 = 32;
const OVERFLOW: u64 = 40;
const FIRST: u64 = 48;
const PENDING: u64 = 56;
const ERROR: u64 = 64;
const DRAFTS: u64 = 72;
const SCRATCH: u64 = DRAFTS + ls::INPUT_BYTES;
const DANGER: u64 = 0xa53c2b;
const PALE: u64 = 0xe2f5ef;
const NO_FIELD: u64 = 4;
const TOP: u64 = 116;

fn descriptor(ui: &App) -> u64 {
    ui.d + 12288
}

fn variable(ui: &App, i: u64) -> u64 {
    descriptor(ui) + ls::VARS + i * ls::VAR_SIZE
}

fn value(ui: &App, i: u64) -> u64 {
    descriptor(ui) + ls::VALUES + i * ls::SLOT
}

fn draft(ui: &App, i: u64) -> u64 {
    ui.s + DRAFTS + i * ls::SLOT
}

pub(super) fn number(p: u64, n: u64) -> u64 {
    let q = div(n, 10);
    let at = if q == 0 { 0 } else { number(p, q) };
    put(p + at, 48 + n - 10 * q);
    at + 1
}

pub(super) fn pixels(p: u64) -> u64 {
    let n = string(p);
    let mut i = 0u64;
    let mut width = 0u64;
    while i < n {
        let c = utf8::decode(p + i, n - i);
        width = width + widths::advance(c.code);
        i = i + c.len;
    }
    width
}

// Long labels must not draw over an adjacent control. Truncate only at
// complete code points. Values and keyboard input always fit in full.
fn clipped(ui: &App, x: u64, y: u64, width: u64, color: u64, p: u64) {
    if pixels(p) <= width {
        ui.label(x, y, color, p);
        return;
    }
    let n = string(p);
    let mut i = 0u64;
    let mut used = 0u64;
    while i < n {
        let c = utf8::decode(p + i, n - i);
        let step = widths::advance(c.code);
        if used + step + 14 > width {
            break;
        }
        used = used + step;
        i = i + c.len;
    }
    ui.words(CAPTION, x, y, color, p, i, 0);
    ui.label(x + used, y, color, ptr!(b"...\0"));
}

fn focus(ui: &App, i: u64) {
    let n = if i < NO_FIELD { get(draft(ui, i)) } else { 0 };
    set(ui.s + FOCUS, i);
    set(ui.s, n);
    set(ui.s + 8, n);
    set(ui.s + 24, 0);
}

fn load_fields(ui: &App, count: u64) {
    let mut j = 0u64;
    while j < ls::INPUT_BYTES {
        set(ui.s + DRAFTS + j, 0);
        j = j + 8;
    }
    let mut active = NO_FIELD;
    let mut i = 0u64;
    while i < count {
        let v = variable(ui, i);
        if get(v + ls::VAR_VIEW) == ls::FIELD {
            if active == NO_FIELD || get(ui.s + FOCUS) == i {
                active = i;
            }
            let p = draft(ui, i);
            let source = value(ui, i);
            if get(v + ls::VAR_TYPE) == ls::INT {
                set(p, number(p + 8, get(source)));
            } else {
                let n = min(string(source), 24);
                set(p, n);
                j = 0;
                while j < n {
                    put(p + 8 + j, byte(source + j));
                    j = j + 1;
                }
            }
        }
        i = i + 1;
    }
    set(ui.s + OVERFLOW, 0);
    set(ui.s + 16, 0);
    set(ui.d + UNSAVED, 0);
    focus(ui, active);
}

fn invalid(ui: &App, i: u64) -> bool {
    get(ui.s + OVERFLOW) & (1u64 << i) != 0
        || (get(variable(ui, i) + ls::VAR_TYPE) == ls::INT && get(draft(ui, i)) == 0)
}

fn submit(ui: &App, op: u64, arg: u64, count: u64) {
    let mut size = 0u64;
    if count > 0 && (op == ls::ACT_BUTTON || op == ls::ACT_SAVE) {
        let mut i = 0u64;
        while i < count {
            if get(variable(ui, i) + ls::VAR_VIEW) == ls::FIELD && invalid(ui, i) {
                focus(ui, i);
                return;
            }
            i = i + 1;
        }
        while size < ls::INPUT_BYTES {
            set(ui.d + 8192 + size, get(ui.s + DRAFTS + size));
            size = size + 8;
        }
        if op == ls::ACT_BUTTON
            && get(descriptor(ui) + ls::KEYS + (arg - 1) * ls::KEY_SIZE + ls::KEY_OP) == ls::APPEND
        {
            set(ui.s + FIRST, ls::MAX_ROWS);
        }
    }
    set(ui.s + PENDING, op);
    ui.request(op, arg, size);
}

fn edit(ui: &App, i: u64, x: u64, y: u64, w: u64) {
    let p = draft(ui, i);
    let numeric = get(variable(ui, i) + ls::VAR_TYPE) == ls::INT;
    let hit = ui.hit(x, y, w, 40);
    if hit {
        focus(ui, i);
    }
    let selected = get(ui.s + FOCUS) == i;
    if ui.ev == DRAW {
        let border = if invalid(ui, i) {
            DANGER
        } else if selected && get(ui.d + ACTIVE) != 0 {
            MINT
        } else {
            LINE
        };
        ui.panel(x - 1, y - 1, w + 2, 42, 12, border);
        ui.control(x, y, w, 40, 11, INK);
    }
    if !selected {
        if ui.ev == DRAW {
            ui.words(CAPTION, x + 12, y + 13, WHITE, p + 8, get(p), 0);
        }
        return;
    }
    let limit = if numeric { 6 } else { 24 };
    let mut editor = Editor::new(ui, limit);
    editor.data = p + 8;
    if hit {
        editor.click(if ui.a > x + 12 { ui.a - x - 12 } else { 0 }, 0, 1);
    } else if ui.ev == KEY {
        let bit = 1u64 << i;
        let errors = get(ui.s + OVERFLOW);
        if ui.a >= 32 && ui.a < 127 && (editor.len == limit || numeric && (ui.a < 48 || ui.a > 57))
        {
            // A refused keystroke must never silently change the submitted value.
            set(ui.s + OVERFLOW, errors | bit);
        } else if ui.a != 13 && editor.edit(ui.a) {
            set(p, editor.len);
            set(ui.s + OVERFLOW, errors - (errors & bit));
        }
    } else if ui.ev == DRAW {
        editor.paint(ui, x + 12, y + 13, 1);
    }
    editor.persist(ui);
}

// Enter appends only when the association is unambiguous. Multi-field
// forms always have an explicit Save action and arrow-key navigation.
fn enter(ui: &App, count: u64, keys: u64) {
    let mut i = 0u64;
    let mut fields = 0u64;
    while i < count {
        if get(variable(ui, i) + ls::VAR_VIEW) == ls::FIELD {
            fields = fields + 1;
        }
        i = i + 1;
    }
    let mut append = 0u64;
    i = 0;
    while i < keys {
        if get(descriptor(ui) + ls::KEYS + i * ls::KEY_SIZE + ls::KEY_OP) == ls::APPEND {
            if append > 0 {
                append = 0;
                break;
            }
            append = i + 1;
        }
        i = i + 1;
    }
    if fields == 1 && append > 0 {
        submit(ui, ls::ACT_BUTTON, append, count);
    } else {
        submit(ui, ls::ACT_SAVE, 0, count);
    }
}

fn toolbar(ui: &App, count: u64, keys: u64) -> bool {
    let active = get(ui.s + FOCUS);
    let form = active < NO_FIELD;
    let x = ui.w - 422;
    if ui.hit(x, 64, 108, 40) {
        submit(ui, ls::ACT_SOURCE, 0, count);
    } else if ui.hit(x + 116, 64, if form { 164 } else { 282 }, 40) {
        set(ui.d + MODAL, 1);
    } else if form && (ui.hit(ui.w - 134, 64, 110, 40) || ui.key(19)) {
        submit(ui, ls::ACT_SAVE, 0, count);
    } else if form && ui.key(13) {
        enter(ui, count, keys);
    } else if form && (ui.key(141) || ui.key(143)) {
        let mut i = active;
        loop {
            i = if ui.key(143) {
                if i + 1 == count {
                    0
                } else {
                    i + 1
                }
            } else if i == 0 {
                count - 1
            } else {
                i - 1
            };
            if get(variable(ui, i) + ls::VAR_VIEW) == ls::FIELD {
                focus(ui, i);
                break;
            }
        }
    } else {
        if ui.ev == DRAW {
            let name = descriptor(ui) + ls::NAME;
            let file = ui.s + SCRATCH;
            let len = min(string(name), 12);
            let mut j = 0u64;
            while j < len {
                put(file + j, byte(name + j));
                j = j + 1;
            }
            set(file + len, 0x646d2e); // .md
            if get(descriptor(ui) + ls::DATABASE) == 1 {
                clipped(ui, 26, 66, x - 36, WHITE, file);
                ui.small(26, 88, PEACH, ptr!(b"LumaDB\0"));
            } else {
                clipped(ui, 26, 77, x - 36, SOFT, file);
            }
            ui.button(x, 64, 108, desktop::SCRIPT_EDIT.addr(), false);
            ui.button(
                x + 116,
                64,
                if form { 164 } else { 282 },
                desktop::SCRIPT_RESET.addr(),
                false,
            );
            if form {
                ui.button(ui.w - 134, 64, 110, desktop::NOTES_SAVE.addr(), keys == 0);
            }
        }
        return false;
    }
    true
}

fn actions(ui: &App, count: u64, keys: u64) -> bool {
    let data = descriptor(ui);
    let y = ui.h - 64;
    let mut i = 0u64;
    while i < keys {
        let w = div(ui.w - 38, keys) - 10;
        let x = 24 + i * (w + 10);
        let key = data + ls::KEYS + i * ls::KEY_SIZE;
        if ui.hit(x, y, w, 40) || (get(ui.s + FOCUS) == NO_FIELD && ui.key(49 + i)) {
            submit(ui, ls::ACT_BUTTON, i + 1, count);
            return true;
        }
        if ui.ev == DRAW {
            let label = if count == 0 {
                data + ls::BUTTONS + i * ls::STRIDE
            } else {
                key + ls::KEY_LABEL
            };
            if pixels(label) + 16 <= w {
                ui.button(x, y, w, label, i == 0);
            } else {
                ui.control(x, y, w, 40, 12, if i == 0 { PEACH } else { LIT });
                clipped(
                    ui,
                    x + 10,
                    y + 13,
                    w - 20,
                    if i == 0 { INK } else { WHITE },
                    label,
                );
            }
        }
        i = i + 1;
    }
    false
}

fn status(ui: &App, bottom: u64) {
    let data = descriptor(ui);
    let active = get(ui.s + FOCUS);
    let y = bottom + 13;
    let msg = data + ls::MESSAGE;
    let mut color = SOFT;
    let label = if active < NO_FIELD && invalid(ui, active) {
        color = DANGER;
        if get(variable(ui, active) + ls::VAR_TYPE) == ls::INT {
            desktop::SCRIPT_NUMBER_LIMIT.addr()
        } else {
            desktop::SCRIPT_FIELD_LIMIT.addr()
        }
    } else if get(ui.s + 16) != 0 {
        desktop::NOTES_UNSAVED.addr()
    } else if byte(msg) != 0 {
        color = PEACH;
        msg
    } else if get(data + ls::ROLLOVER) != 0 {
        desktop::SCRIPT_AUTO_DAILY.addr()
    } else {
        desktop::SCRIPT_AUTO.addr()
    };
    ui.center(24, y, ui.w - 48, color, label);
}

fn readout(ui: &App, count: u64, bottom: u64) {
    let data = descriptor(ui);
    let center = (TOP + bottom) >> 1;
    let label = if count == 0 {
        data + ls::LABEL
    } else {
        variable(ui, 0) + ls::VAR_LABEL
    };
    let kind = if count == 0 {
        data + ls::TYPE
    } else {
        variable(ui, 0) + ls::VAR_TYPE
    };
    let display = if get(kind) == ls::TEXT {
        if count == 0 {
            data + ls::DISPLAY
        } else {
            value(ui, 0)
        }
    } else {
        let p = ui.s + SCRATCH;
        let n = if count == 0 {
            data + ls::VALUE
        } else {
            value(ui, 0)
        };
        let len = number(p, get(n));
        put(p + len, 0);
        p
    };
    ui.panel(24, TOP, ui.w - 48, bottom - TOP, 18, INK);
    ui.center(36, center - 42, ui.w - 72, SOFT, label);
    let w = pixels(display);
    if 2 * w <= ui.w - 72 {
        ui.title((ui.w >> 1) - w, center - 8, PEACH, display);
    } else {
        ui.center(36, center, ui.w - 72, PEACH, display);
    }
}

fn scalar(ui: &App, i: u64, top: u64, h: u64) {
    let v = variable(ui, i);
    let field = get(v + ls::VAR_VIEW) == ls::FIELD;
    // At 560 px this leaves 360 px for the input, including two 12 px
    // insets and up to 24 glyphs of the widest ASCII character.
    let x = min(ui.w - 384, 264);
    let mid = top + (h >> 1);
    if ui.ev == DRAW {
        if !field {
            ui.panel(24, top + 5, ui.w - 48, h - 10, 14, INK);
            let p = value(ui, i);
            if get(v + ls::VAR_TYPE) == ls::INT {
                let n = number(ui.s + SCRATCH, get(p));
                ui.words(CAPTION, x + 12, mid - 7, PEACH, ui.s + SCRATCH, n, 0);
            } else {
                ui.label(x + 12, mid - 7, PEACH, p);
            }
        }
        clipped(ui, 38, mid - 7, x - 50, WHITE, v + ls::VAR_LABEL);
    }
    if field {
        edit(ui, i, x, mid - 20, ui.w - x - 24);
    }
}

fn rows(ui: &App, index: u64, top: u64, h: u64, count: u64) {
    let n = min(get(value(ui, index)), ls::MAX_ROWS);
    let visible = min(div(h - 50, 32), ls::MAX_ROWS);
    let last = if n > visible { n - visible } else { 0 };
    let first = min(get(ui.s + FIRST), last);
    set(ui.s + FIRST, first);
    let nav = ui.w - 124;
    if first > 0 && ui.hit(nav, top + 7, 40, 30) {
        set(
            ui.s + FIRST,
            if first > visible { first - visible } else { 0 },
        );
        return;
    }
    if first < last && ui.hit(nav + 48, top + 7, 40, 30) {
        set(ui.s + FIRST, min(first + visible, last));
        return;
    }
    if ui.ev == DRAW {
        ui.panel(24, top, ui.w - 48, h, 16, INK);
        clipped(
            ui,
            42,
            top + 15,
            nav - 130,
            WHITE,
            variable(ui, index) + ls::VAR_LABEL,
        );
        let p = ui.s + SCRATCH;
        put(p, 48 + n);
        put(p + 1, 32);
        put(p + 2, 47);
        put(p + 3, 32);
        put(p + 4, 48 + ls::MAX_ROWS);
        let badge = if last == 0 { ui.w - 105 } else { nav - 76 };
        ui.panel(badge, top + 9, 64, 26, 12, PALE);
        ui.words(CENTER, badge, top + 15, PEACH, p, 5, 64);
        if first > 0 {
            ui.control(nav, top + 7, 40, 30, 10, LIT);
            ui.center(nav, top + 15, 40, WHITE, ptr!(b"<\0"));
        }
        if first < last {
            ui.control(nav + 48, top + 7, 40, 30, 10, LIT);
            ui.center(nav + 48, top + 15, 40, WHITE, ptr!(b">\0"));
        }
        ui.panel(42, top + 43, ui.w - 84, 1, 0, LINE);
        if n == 0 {
            ui.center(
                42,
                top + 14 + (h >> 1),
                ui.w - 84,
                SOFT,
                desktop::SCRIPT_ROWS_EMPTY.addr(),
            );
        }
    }
    let stride = min(div(h - 50, visible), 44);
    let mut j = 0u64;
    while j < visible && first + j < n {
        let mid = top + 46 + j * stride + (stride >> 1);
        let row = first + j;
        if ui.hit(ui.w - 140, mid - 14, 102, 28) {
            submit(ui, ls::ACT_REMOVE, row + 1, count);
            return;
        }
        if ui.ev == DRAW {
            let p = ui.s + SCRATCH;
            put(p, 49 + row);
            ui.words(CAPTION, 42, mid - 7, SOFT, p, 1, 0);
            ui.label(
                70,
                mid - 7,
                WHITE,
                descriptor(ui) + ls::ENTRIES + row * ls::SLOT,
            );
            ui.control(ui.w - 140, mid - 14, 102, 28, 10, LIT);
            ui.center(ui.w - 140, mid - 7, 102, SOFT, desktop::FLY_REMOVE.addr());
        }
        j = j + 1;
    }
}

fn modal(ui: &App, count: u64) {
    let n = get(ui.s + ERROR);
    let close = get(ui.d + MODAL) == ls::ACT_CLOSE;
    let y = ui.h - 116;
    let w = (ui.w - 108) >> 1;
    if ui.key(27) || ui.hit(60 + w, y, w, 40) || (n > 0 && ui.key(13)) {
        set(ui.s + ERROR, 0);
        set(ui.d + MODAL, 0);
    } else if n == 0 && ui.hit(48, y, w, 40) {
        if close {
            ui.request(ls::ACT_CLOSE, 0, 0);
        } else {
            set(ui.d + MODAL, 0);
            submit(ui, ls::ACT_RESET, 0, count);
        }
    } else if ui.ev == DRAW {
        ui.panel(24, 72, ui.w - 48, ui.h - 100, 18, INK);
        if n > 0 {
            ui.wrap(48, 112, ui.d + 16384, n, div(y - 136, 22));
            ui.button(60 + w, y, w, desktop::FLY_BACK.addr(), false);
        } else {
            ui.center(
                36,
                (ui.h >> 1) - 58,
                ui.w - 72,
                WHITE,
                if close {
                    desktop::NOTES_UNSAVED.addr()
                } else {
                    desktop::SCRIPT_RESET_ALL.addr()
                },
            );
            ui.center(
                36,
                (ui.h >> 1) - 24,
                ui.w - 72,
                SOFT,
                if close {
                    desktop::SCRIPT_CLOSE_CHECK.addr()
                } else {
                    desktop::SCRIPT_RESET_VALUES.addr()
                },
            );
            ui.control(48, y, w, 40, 12, DANGER);
            ui.center(
                48,
                y + 13,
                w,
                INK,
                if close {
                    desktop::SCRIPT_DISCARD.addr()
                } else {
                    desktop::SCRIPT_RESET.addr()
                },
            );
            ui.button(60 + w, y, w, desktop::SCRIPT_CANCEL.addr(), false);
        }
    }
}

pub(super) fn handle(ui: &App) {
    let data = descriptor(ui);
    let rich = get(data + ls::KIND) == ls::RICH;
    let count = if rich {
        min(get(data + ls::VAR_COUNT), 4)
    } else {
        0
    };
    let keys = min(get(data + ls::COUNT), if rich { 4 } else { 3 });
    if ui.ev == LOAD {
        set(ui.s + FOCUS, NO_FIELD);
        set(ui.s + FIRST, 0);
        set(ui.s + PENDING, 0);
        set(ui.s + ERROR, 0);
        set(ui.d + MODAL, 0);
        load_fields(ui, count);
    } else if ui.ev == SHOW_INFO {
        set(ui.s + ERROR, 0);
        set(ui.d + MODAL, ls::ACT_CLOSE);
    } else if ui.ev == REPLY {
        let op = get(ui.s + PENDING);
        set(ui.s + PENDING, 0);
        set(ui.s + ERROR, min(ui.a, 256));
        if ui.a != 0 {
            set(ui.d + MODAL, 1);
        } else if op != ls::ACT_REMOVE && op != ls::ACT_SOURCE {
            // Removing a row never submits (or discards) an unfinished draft.
            load_fields(ui, count);
        }
    } else if ui.h >= 524 {
        if get(ui.d + MODAL) != 0 {
            modal(ui, count);
            return;
        }
        if toolbar(ui, count, keys) || actions(ui, count, keys) {
            return;
        }
        let bottom = ui.h - if keys == 0 { 60 } else { 104 };
        if ui.ev == DRAW {
            status(ui, bottom);
        }
        if count == 0 || count == 1 && get(variable(ui, 0) + ls::VAR_VIEW) == ls::SHOW {
            if ui.ev == DRAW {
                readout(ui, count, bottom);
            }
            return;
        }
        let mut list = NO_FIELD;
        let mut i = 0u64;
        while i < count {
            if get(variable(ui, i) + ls::VAR_VIEW) == ls::ROWS {
                list = i;
            }
            i = i + 1;
        }
        let stride = if list < NO_FIELD {
            56
        } else {
            min(div(bottom - TOP, count), 88)
        };
        let mut y = TOP;
        i = 0;
        while i < count {
            if i != list {
                scalar(ui, i, y, stride);
                y = y + stride;
            }
            i = i + 1;
        }
        if list < NO_FIELD {
            rows(ui, list, y + 8, bottom - y - 8, count);
        }
    }
}
