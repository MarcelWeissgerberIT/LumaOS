//! Luma Code shares the Notes draft, save path and dirty bit. Only EL1
//! resolves the current document, owns the repository and can run a script.
use super::*;

const SOURCE: u64 = 1;
// Page 1 after the editor and Markdown preview state.
const VIEW: u64 = 64;
const HINT: u64 = 72;
const SELECTED: u64 = 80;
const FIRST: u64 = 88;
const FAILED: u64 = 96;
const LATEST: u64 = 104;
const MESSAGE: u64 = 512; // page 0, NUL followed by zeroes
const RESULTS: u64 = 16384; // page 4
const SAVE_FIRST: u64 = 1;
const ENTER_MESSAGE: u64 = 2;
const RESTORED: u64 = 3;
const SAVED: u64 = 4;
const SAVE_ERROR: u64 = 5;

// Color a leading LumaScript statement without evaluating any source.
// One extra drawing command per logical line at most, even at full size.
pub(super) fn keyword(p: u64, n: u64) -> u64 {
    let mut len = 0u64;
    while len < n && len <= 10 && byte(p + len) >= 97 && byte(p + len) <= 122 {
        len = len + 1;
    }
    if len == 0 || len > 10 || (len < n && byte(p + len) != 32 && byte(p + len) != 9) {
        return 0;
    }
    let mut words = ptr!(b"app window automation state field list show when button reset daily weekdays every in remind review handoff\0");
    while byte(words) != 0 {
        let mut i = 0u64;
        while i < len && byte(words + i) == byte(p + i) {
            i = i + 1;
        }
        if i == len && (byte(words + i) == 0 || byte(words + i) == 32) {
            return len;
        }
        while byte(words) != 0 && byte(words) != 32 {
            words = words + 1;
        }
        if byte(words) != 0 {
            words = words + 1;
        }
    }
    0
}

pub(super) fn reset(ui: &App) {
    set(ui.s + VIEW, 0);
    set(ui.s + HINT, 0);
    set(ui.s + FAILED, 0);
    set(ui.s + SELECTED, 0);
    set(ui.s + FIRST, 0);
    set(ui.s + LATEST, 0);
    clear_message(ui);
}

fn clear_message(ui: &App) {
    let mut i = 0u64;
    while i <= 64 {
        put(ui.d + MESSAGE + i, 0);
        i = i + 1;
    }
}

fn action(ui: &App, e: &Editor, op: u64, arg: u64) {
    // Restore would overwrite the user's current draft. It needs the
    // same protection as Run and Commit even if a different tab is open.
    if e.dirty && (op == CODE_RUN || op == GIT_COMMIT || op == GIT_RESTORE) {
        set(ui.s + HINT, SAVE_FIRST);
        return;
    }
    set(ui.s + HINT, 0);
    ui.request(op, arg, e.len);
}

fn reply(ui: &App, e: &mut Editor) {
    let op = ui.b;
    let ok = ui.a == 1;
    set(ui.s + HINT, 0);
    if op < CODE_RUN || op > GIT_RESTORE {
        if ok {
            e.dirty = false;
        }
        set(ui.s + 32, if ok { 0 } else { 1 });
        if get(ui.s + VIEW) != SOURCE {
            set(ui.s + HINT, if ok { SAVED } else { SAVE_ERROR });
        }
        return;
    }
    if op == GIT_RESTORE && ok {
        // The restored bytes are already on page 2. They remain a draft
        // until an explicit save, even when identical to the last commit.
        let len = min(get(ui.d + 504), 4096);
        set(ui.s, len);
        set(ui.s + 8, len);
        set(ui.s + 24, 0);
        *e = Editor::new(ui, 4096);
        e.dirty = true;
        set(ui.s + 32, 0);
        set(ui.s + VIEW, SOURCE);
        set(ui.s + HINT, RESTORED);
        return;
    }
    if op == GIT_COMMIT && ok {
        clear_message(ui);
    }
    set(ui.s + FIRST, 0);
    set(ui.s + SELECTED, 0);
    set(ui.s + FAILED, if ok { 0 } else { 1 });
    set(ui.s + VIEW, op);
    if op == GIT_LOG && ok && revision(ui, 0) > get(ui.s + LATEST) {
        set(ui.s + LATEST, revision(ui, 0));
    }
}

fn tab(ui: &App, x: u64, width: u64, label: u64, active: bool) {
    ui.control(x, 60, width, 32, 10, if active { PEACH } else { LIT });
    ui.center(x, 69, width, if active { INK } else { WHITE }, label);
}

fn toolbar(ui: &App, view: u64) {
    tab(ui, 24, 104, desktop::CODE_NOTES.addr(), false);
    ui.strong(135, 69, WHITE, desktop::CODE_NAME.addr());
    tab(
        ui,
        ui.w - 334,
        116,
        desktop::CODE_SOURCE.addr(),
        view == SOURCE,
    );
    tab(
        ui,
        ui.w - 212,
        80,
        desktop::CODE_GIT.addr(),
        view >= GIT_STATUS,
    );
    tab(
        ui,
        ui.w - 126,
        102,
        desktop::CODE_RUN.addr(),
        view == CODE_RUN,
    );
}

fn hint(ui: &App) -> u64 {
    match get(ui.s + HINT) {
        SAVE_FIRST => desktop::CODE_FIRST.addr(),
        ENTER_MESSAGE => desktop::CODE_REQUIRED.addr(),
        RESTORED => desktop::CODE_RESTORED.addr(),
        SAVED => desktop::NOTES_SAVED.addr(),
        SAVE_ERROR => desktop::NOTES_SAVE_FAILED.addr(),
        _ => 0,
    }
}

fn source(ui: &App, e: &mut Editor) {
    e.code_width(ui);
    let rows = div(ui.h - 222, 23);
    let foot = ui.h - 64;
    if ui.hit(ui.w - 184, foot, 160, 40) {
        action(ui, e, SAVE, 0);
    } else if ui.ev == KEY {
        if e.edit(ui.a) {
            set(ui.s + HINT, 0);
        }
    } else if ui.hit(26, 142, ui.w - 52, rows * 23) {
        e.click(ui.a - min(ui.a, 90), ui.b - min(ui.b, 146), rows);
    } else if ui.ev == DRAW {
        ui.panel(24, 100, ui.w - 48, ui.h - 180, 14, INK);
        ui.strong(38, 111, WHITE, ui.d + NAME);
        ui.panel(36, 132, ui.w - 72, 1, 0, LINE);
        ui.panel(79, 137, 1, ui.h - 226, 0, LINE);
        e.paint_code(ui, rows);
        let notice = hint(ui);
        let status = if notice != 0 {
            notice
        } else if get(ui.s + 32) != 0 {
            desktop::NOTES_SAVE_FAILED.addr()
        } else if e.dirty {
            desktop::NOTES_UNSAVED.addr()
        } else if get(ui.d + ONLINE) == 0 {
            desktop::NOTES_MEMORY_ONLY.addr()
        } else {
            desktop::NOTES_SAVED.addr()
        };
        let alert = notice != 0 || get(ui.s + 32) != 0 || e.dirty;
        let color = if alert { 0x984409 } else { MINT };
        ui.panel(28, foot + 16, 8, 8, 4, color);
        ui.label(46, foot + 13, color, status);
        ui.button(ui.w - 184, foot, 160, desktop::NOTES_SAVE.addr(), true);
    }
}

fn line(ui: &App, row: u64) -> u64 {
    ui.d + RESULTS + row * 64
}

fn revision(ui: &App, row: u64) -> u64 {
    if row >= 10 {
        return 0;
    }
    let p = line(ui, row);
    let mut i = 0u64;
    let mut n = 0u64;
    while i < 2 && byte(p + i) >= 48 && byte(p + i) <= 57 {
        n = n * 10 + byte(p + i) - 48;
        i = i + 1;
    }
    if n <= 32 && byte(p + i) == 32 {
        n
    } else {
        0
    }
}

fn message(ui: &App, e: &Editor) {
    let p = ui.d + MESSAGE;
    let n = min(string(p), 64);
    let foot = ui.h - 64;
    if ui.key(13) || ui.hit(ui.w - 184, foot, 160, 40) {
        let mut i = 0u64;
        while i < n && byte(p + i) == 32 {
            i = i + 1;
        }
        if i == n {
            set(ui.s + HINT, ENTER_MESSAGE);
        } else {
            action(ui, e, GIT_COMMIT, 0);
        }
    } else if ui.ev == KEY {
        if ui.key(8) && n > 0 {
            put(p + n - 1, 0);
        } else if ui.a >= 32 && ui.a <= 126 && n < 64 {
            put(p + n, ui.a);
            put(p + n + 1, 0);
        }
        set(ui.s + HINT, 0);
    } else if ui.ev == DRAW {
        ui.panel(24, foot, ui.w - 220, 40, 12, INK);
        let mut start = n;
        let mut used = 0u64;
        while start > 0 {
            let advance = widths::advance(byte(p + start - 1));
            if used + advance > ui.w - 252 {
                break;
            }
            used = used + advance;
            start = start - 1;
        }
        if n == 0 {
            ui.label(41, foot + 13, SOFT, desktop::CODE_MESSAGE.addr());
        } else {
            ui.words(CAPTION, 38, foot + 13, WHITE, p + start, n - start, 0);
        }
        if get(ui.d + ACTIVE) != 0 {
            ui.panel(37 + used, foot + 11, 2, 18, 0, PEACH);
        }
        ui.button(ui.w - 184, foot, 160, desktop::CODE_COMMIT.addr(), true);
    }
}

fn git_tabs(ui: &App, e: &Editor, view: u64) {
    let mut i = 0u64;
    let width = (ui.w - 48) >> 2;
    while i < 4 {
        let x = 24 + i * width;
        let op = match i {
            0 => GIT_STATUS,
            1 => GIT_DIFF,
            2 => GIT_LOG,
            _ => GIT_EXPORT,
        };
        if ui.hit(x, 102, width, 34) {
            action(ui, e, op, 0);
            return;
        }
        if ui.ev == DRAW {
            let active = view == op || (i == 0 && (view == GIT_COMMIT || view == GIT_RESTORE));
            let title = match i {
                0 => desktop::CODE_STATUS.addr(),
                1 => desktop::CODE_DIFF.addr(),
                2 => desktop::CODE_LOG.addr(),
                _ => desktop::CODE_EXPORT.addr(),
            };
            ui.control(x, 102, width - 3, 34, 10, if active { INK } else { LIT });
            ui.center(x, 112, width - 3, if active { MINT } else { SOFT }, title);
            if active {
                ui.panel(x + 24, 133, width - 51, 3, 1, MINT);
            }
        }
        i = i + 1;
    }
}

fn history(ui: &App, e: &Editor, first: u64, count: u64) {
    let selected = get(ui.s + SELECTED);
    let foot = ui.h - 64;
    if ui.hit(32, 174, ui.w - 64, count * 20) {
        let row = first + div(ui.b - 174, 20);
        set(ui.s + SELECTED, revision(ui, row));
        set(ui.s + HINT, 0);
    } else if selected != 0 && ui.hit(ui.w - 184, foot, 160, 40) {
        action(ui, e, GIT_RESTORE, selected);
    } else if ui.ev == DRAW {
        if selected == 0 {
            ui.label(28, foot + 13, SOFT, desktop::CODE_SELECT.addr());
        } else {
            let p = line(ui, revision(ui, 0) - selected);
            ui.strong(30, foot + 13, WHITE, ui.d + NAME);
            ui.words(
                CAPTION,
                230,
                foot + 13,
                MINT,
                p + if selected >= 10 { 3 } else { 2 },
                8,
                0,
            );
        }
        ui.button(
            ui.w - 184,
            foot,
            160,
            desktop::CODE_RESTORE.addr(),
            selected != 0,
        );
    }
}

fn results(ui: &App, e: &Editor, view: u64) {
    let failed = get(ui.s + FAILED) != 0;
    let log = view == GIT_LOG && !failed && revision(ui, 0) != 0;
    let run = view == CODE_RUN;
    if !run {
        git_tabs(ui, e, view);
    }
    let mut end = 0u64;
    while end < 10 && byte(line(ui, end)) != 0 {
        end = end + 1;
    }
    let base = if log || end == 0 { 0 } else { 1 };
    let rows = div(ui.h - 254, 20);
    let hidden = end - base - min(rows, end - base);
    let offset = min(get(ui.s + FIRST), hidden);
    let first = base + offset;
    let count = min(rows, end - first);
    let prev = log && revision(ui, 0) < get(ui.s + LATEST);
    let next = log && end > 0 && revision(ui, end - 1) > 1;
    let up = offset > 0 || prev;
    let down = offset < hidden || next;
    if up && (ui.key(141) || ui.hit(ui.w - 108, 143, 36, 28)) {
        if offset > 0 {
            set(ui.s + FIRST, offset - 1);
        } else {
            action(
                ui,
                e,
                GIT_LOG,
                min(revision(ui, 0) + 10, get(ui.s + LATEST)),
            );
        }
        return;
    }
    if down && (ui.key(143) || ui.hit(ui.w - 68, 143, 36, 28)) {
        if offset < hidden {
            set(ui.s + FIRST, offset + 1);
        } else {
            action(ui, e, GIT_LOG, revision(ui, end - 1) - 1);
        }
        return;
    }
    if ui.ev == DRAW {
        ui.panel(24, 141, ui.w - 48, ui.h - 221, 12, INK);
        let notice = hint(ui);
        let title = if notice != 0 {
            notice
        } else if log {
            ui.d + NAME
        } else {
            line(ui, 0)
        };
        let color = if get(ui.s + HINT) == SAVED {
            MINT
        } else if failed || notice != 0 {
            0x984409
        } else {
            MINT
        };
        ui.small(38, 151, color, title);
        if up {
            ui.control(ui.w - 108, 143, 36, 28, 8, LIT);
            ui.center(ui.w - 108, 150, 36, WHITE, ptr!(b"^\0"));
        }
        if down {
            ui.control(ui.w - 68, 143, 36, 28, 8, LIT);
            ui.center(ui.w - 68, 150, 36, WHITE, ptr!(b"v\0"));
        }
        let mut i = 0u64;
        while i < count {
            let row = first + i;
            let p = line(ui, row);
            let y = 174 + i * 20;
            let plus = view == GIT_DIFF && byte(p) == 43;
            let minus = view == GIT_DIFF && byte(p) == 45;
            let selected =
                log && get(ui.s + SELECTED) != 0 && revision(ui, row) == get(ui.s + SELECTED);
            if selected || plus || minus {
                ui.panel(
                    32,
                    y,
                    ui.w - 64,
                    20,
                    6,
                    if minus { 0xffece6 } else { 0xe2f5ee },
                );
            }
            let color = if minus {
                0x91331a
            } else if selected || plus {
                MINT
            } else {
                WHITE
            };
            if log {
                let id = revision(ui, row);
                let hash = p + if id >= 10 { 3 } else { 2 };
                ui.words(SMALL, 42, y + 4, SOFT, p, if id >= 10 { 2 } else { 1 }, 0);
                ui.words(SMALL, 73, y + 4, MINT, hash, 8, 0);
                ui.label(160, y + 3, color, hash + 9);
            } else {
                ui.label(40, y + 3, color, p);
            }
            i = i + 1;
        }
    }
    if log {
        history(ui, e, first, count);
    } else if run {
        if ui.ev == DRAW {
            ui.strong(26, 111, WHITE, desktop::CODE_OUTPUT.addr());
            ui.button(
                ui.w - 184,
                ui.h - 64,
                160,
                desktop::CODE_SOURCE.addr(),
                true,
            );
        } else if ui.hit(ui.w - 184, ui.h - 64, 160, 40) {
            set(ui.s + VIEW, SOURCE);
        }
    } else {
        message(ui, e);
    }
}

pub(super) fn handle(ui: &App, e: &mut Editor) -> bool {
    let view = get(ui.s + VIEW);
    if ui.key(5) || (view == 0 && ui.hit(ui.w - 254, 60, 86, 32)) {
        set(ui.s + 40, 0);
        set(ui.s + VIEW, SOURCE);
        set(ui.s + HINT, 0);
        return true;
    }
    if view == 0 {
        return false;
    }
    if ui.ev == DRAW {
        toolbar(ui, view);
    }
    if ui.ev == REPLY {
        reply(ui, e);
    } else if ui.key(19) && (view == SOURCE || e.dirty) {
        action(ui, e, SAVE, 0);
    } else if ui.hit(24, 60, 104, 32) {
        set(ui.s + VIEW, 0);
    } else if ui.hit(ui.w - 334, 60, 116, 32) {
        set(ui.s + VIEW, SOURCE);
        set(ui.s + HINT, 0);
    } else if ui.hit(ui.w - 212, 60, 80, 32) {
        action(ui, e, GIT_STATUS, 0);
    } else if ui.hit(ui.w - 126, 60, 102, 32) {
        action(ui, e, CODE_RUN, 0);
    } else if view == SOURCE {
        source(ui, e);
    } else {
        results(ui, e, view);
    }
    true
}
