//! LumaScript runs in the isolated planner, never in the desktop. This
//! view receives only validated display fields and sends fixed requests
//! by script name. No label supplied by the script becomes a command.
use super::*;
use crate::script_abi as ls;
use crate::script_window::pixels;

const STUDIO: u64 = 15;
const RUNNER: u64 = 16;
const RESULT: u64 = 17;
const RETRY: u64 = 18;
const LIBRARY: u64 = 19;
const DESCRIBE: u64 = 20;
const REVISE: u64 = 21;
const CONFIRM_RESET: u64 = 22;
const EXTEND: u64 = 23;
const COPY_PREVIEW: u64 = 24;
const REVISE_COPY: u64 = 25;

// Share the template's option space while describing an idea. There is
// room for a 12-byte stem, the description and the saved chat at +320.
const IDEA: u64 = CONTENT + 16;
const IDEA_MAX: u64 = 99; // 128 - "fly script make " - 12 - one space
const CHANGE_MAX: u64 = IDEA_MAX - 2; // "extend" uses two more bytes

const COUNTER: u64 = 0;
const REMINDER: u64 = 1;
const REPORT: u64 = 2;

const CREATE: u64 = 1;
const RUN: u64 = 2;
const EDIT: u64 = 3;
const SCHEDULE: u64 = 4;
const PRESS: u64 = 5;
const MAKE: u64 = 6;
const RESET: u64 = 7;
const WINDOW: u64 = 8;
const APPLY: u64 = 9;
const CHANGE: u64 = 10;

fn template(ui: &App, which: u64) {
    set(ui.s + FORM_GOAL, which);
    if which < REPORT {
        option(
            ui,
            0,
            if which == COUNTER {
                ptr!(b"1\0")
            } else {
                ptr!(b"25\0")
            },
        );
    } else {
        let n = min(get(ui.d + SUMMARY + 32), 15);
        copy(ui.s + OPTION, ui.d + SUMMARY + 40, n);
        set(ui.s + LENGTH + 8, n);
        focus(ui, 0);
    }
}

pub(super) fn open(ui: &App) {
    clear(ui.s + LENGTH, 264 - LENGTH);
    set(ui.s + VIEW, STUDIO);
    template(ui, COUNTER);
}

fn reply(ui: &App, previous: u64) {
    if previous == 0 {
        // A direct chat request also opens the graphical controls. Save the
        // reply as part of the chat so the user can return to it later.
        set(ui.s + 32, ui.a);
        set(ui.s + 40, 0);
        set(ui.s + 48, 1);
        if ui.b == ls::WINDOW {
            return;
        }
        enter(ui);
    }
    if ui.b == ls::STUDIO || previous < STUDIO {
        open(ui);
    }
    if ui.b == ls::LIBRARY {
        set(ui.s + EXTRAS, 0);
        set(ui.s + VIEW, LIBRARY);
    } else if ui.b == ls::PRESENT || ui.b == ls::WINDOW || ui.b == ls::PREVIEW {
        if ui.b == ls::PREVIEW {
            if previous != EXTEND {
                begin_description(ui, EXTEND);
            }
            set(ui.s + RECEIPT_SIZE, ui.a);
            set(ui.s + VIEW, COPY_PREVIEW);
        } else {
            if previous == DESCRIBE || previous == COPY_PREVIEW {
                end_description(ui);
            }
            set(
                ui.s + VIEW,
                if ui.b == ls::WINDOW { STUDIO } else { RUNNER },
            );
        }
        let p = ui.d + 12288 + ls::NAME;
        let n = min(string(p), 12);
        copy(ui.s + CONTENT, p, n);
        set(ui.s + LENGTH, n);
        focus(ui, 0);
    } else if ui.b != ls::STUDIO {
        set(
            ui.s + VIEW,
            if previous == DESCRIBE {
                REVISE
            } else if previous == EXTEND || previous == COPY_PREVIEW {
                REVISE_COPY
            } else if ui.b == ls::RETRY && previous == RUNNER {
                RETRY
            } else {
                RESULT
            },
        );
        set(ui.s + RECEIPT_SIZE, ui.a);
    }
}

pub(super) fn handle(ui: &App, view: u64) -> bool {
    if ui.ev == REPLY
        && (view >= STUDIO
            || ui.b == ls::PRESENT
            || ui.b == ls::STUDIO
            || ui.b == ls::LIBRARY
            || ui.b == ls::WINDOW
            || ui.b == ls::PREVIEW)
    {
        reply(ui, view);
        return true;
    }
    if view < STUDIO {
        return false;
    }
    if ui.key(20) {
        leave(ui);
        return true;
    }
    let status = view == RESULT || view == RETRY || view == REVISE || view == REVISE_COPY;
    if ui.key(27) || ui.hit(ui.w - 162, 65, 138, 38) || (status && ui.key(13)) {
        if view == STUDIO {
            tab(ui, AGENDA);
        } else if view == DESCRIBE || view == EXTEND {
            end_description(ui);
            set(ui.s + VIEW, STUDIO);
        } else if view == REVISE || view == REVISE_COPY || view == COPY_PREVIEW {
            set(ui.s + VIEW, if view == REVISE { DESCRIBE } else { EXTEND });
            focus(ui, 1);
        } else if view == RETRY || view == CONFIRM_RESET {
            set(ui.s + VIEW, RUNNER);
        } else {
            set(ui.s + VIEW, STUDIO);
        }
        return true;
    }
    if ui.ev == DRAW {
        set(ui.d + WELCOME, 0);
        ui.icon(24, 64, 40, FLY_ICON);
        ui.title(76, 73, WHITE, desktop::SCRIPT_NAME.addr());
        ui.button(ui.w - 162, 64, 138, desktop::FLY_BACK.addr(), false);
        if view == RUNNER && get(ui.d + 12288 + ls::KIND) == ls::APP {
            ui.button(ui.w - 318, 64, 146, desktop::SCRIPT_WINDOW.addr(), false);
        } else if view == RUNNER || view == CONFIRM_RESET {
            let mut file = Buffer::new(ui);
            file.bytes(ui.s + CONTENT, get(ui.s + LENGTH));
            file.word(ptr!(b".md\0"));
            caption(ui, 260, 78, ui.w - 436, file.p, file.n, SOFT);
        }
    }
    if view == STUDIO {
        form(ui);
    } else if view == DESCRIBE || view == EXTEND {
        describe(ui, view == EXTEND);
    } else if view == COPY_PREVIEW {
        preview_copy(ui);
    } else if view == CONFIRM_RESET {
        confirm_reset(ui);
    } else if view == LIBRARY {
        library(ui);
    } else if view == RUNNER {
        runner(ui);
    } else if ui.ev == DRAW {
        ui.panel(24, 122, ui.w - 48, ui.h - 146, 18, INK);
        let n = get(ui.s + RECEIPT_SIZE);
        if n > 0 && n <= 256 {
            ui.wrap(46, 147, ui.d + 16384, n, div(ui.h - 183, 22));
        } else {
            ui.label(46, 147, SOFT, desktop::REPHRASE_QUESTION.addr());
        }
    }
    true
}

// Only an explicit click or typed list request fetches this snapshot.
// Each selected stem goes through the normal run/preview path again.
fn library(ui: &App) {
    let data = ui.d + 12288;
    let count = min(get(data + ls::COUNT), ls::MAX_ITEMS);
    let pages = div(count + 5, 6);
    let page = get(ui.s + EXTRAS);
    if page > 0 && (ui.hit(ui.w - 184, 119, 40, 34) || ui.key(140)) {
        set(ui.s + EXTRAS, page - 1);
        return;
    }
    if page + 1 < pages && (ui.hit(ui.w - 64, 119, 40, 34) || ui.key(142)) {
        set(ui.s + EXTRAS, page + 1);
        return;
    }
    if ui.ev == DRAW {
        ui.strong(26, 129, WHITE, desktop::SCRIPT_LIBRARY.addr());
        if count == 0 {
            ui.panel(24, 165, ui.w - 48, ui.h - 189, 16, INK);
            ui.center(
                30,
                (ui.h >> 1) + 60,
                ui.w - 60,
                SOFT,
                desktop::SCRIPT_EMPTY.addr(),
            );
        }
        if pages > 1 {
            let mut info = Buffer::new(ui);
            info.num(page + 1);
            info.word(ptr!(b" / \0"));
            info.num(pages);
            ui.words(CENTER, ui.w - 144, 129, WHITE, info.p, info.n, 80);
            if page > 0 {
                pill(ui, ui.w - 184, 119, 40, ptr!(b"<\0"), false);
            }
            if page + 1 < pages {
                pill(ui, ui.w - 64, 119, 40, ptr!(b">\0"), false);
            }
        }
    }
    let w = div(ui.w - 60, 2);
    let h = div(ui.h - 209, 3);
    let mut i = 0u64;
    while i < 6 && page * 6 + i < count {
        let p = data + ls::ITEMS + (page * 6 + i) * ls::ITEM_SIZE;
        let x = 24 + (i & 1) * (w + 12);
        let y = 165 + (i >> 1) * (h + 10);
        let n = min(string(p), 12);
        if ui.hit(x, y, w, h) {
            copy(ui.s + CONTENT, p, n);
            set(ui.s + LENGTH, n);
            focus(ui, 0);
            send(ui, RUN, 0);
            return;
        }
        if ui.ev == DRAW {
            let mid = y + (h >> 1);
            let app = get(p + 16) != ls::AUTOMATION;
            ui.control(x, y, w, h, 16, INK);
            ui.icon(x + 14, mid - 18, 36, if app { LUMA } else { FLY_ICON });
            ui.words(CAPTION, x + 61, mid - 19, WHITE, p, n, 0);
            ui.small(
                x + 61,
                mid + 6,
                PEACH,
                if app {
                    desktop::SCRIPT_APP.addr()
                } else {
                    desktop::SCRIPT_AUTOMATION.addr()
                },
            );
        }
        i = i + 1;
    }
}

fn valid(ui: &App, field: u64) -> bool {
    let n = get(ui.s + LENGTH + field * 8);
    let p = ui.s + if field == 0 { CONTENT } else { OPTION };
    let choice = get(ui.s + FORM_GOAL);
    if n == 0 || n > if field == 0 { 12 } else { 15 } {
        return false;
    }
    let number = field == 1 && choice < REPORT;
    let mut value = 0u64;
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        if c >= 48 && c <= 57 {
            value = value * 10 + c - 48;
        } else if number || !(c >= 65 && c <= 90 || c >= 97 && c <= 122 || c == 95 || c == 45) {
            return false;
        }
        i = i + 1;
    }
    !number || value >= 1 && value <= if choice == COUNTER { 999 } else { 1440 }
}

fn send(ui: &App, action: u64, button: u64) {
    if !valid(ui, 0) || (action == CREATE && !valid(ui, 1)) {
        focus(ui, if valid(ui, 0) { 1 } else { 0 });
        return;
    }
    let mut cmd = Buffer::new(ui);
    cmd.word(match action {
        CREATE => ptr!(b"fly script new \0"),
        MAKE => ptr!(b"fly script make \0"),
        CHANGE => ptr!(b"fly script extend \0"),
        APPLY => ptr!(b"fly script apply \0"),
        WINDOW => ptr!(b"fly script open \0"),
        RESET => ptr!(b"fly script reset \0"),
        EDIT => ptr!(b"fly script edit \0"),
        SCHEDULE => ptr!(b"fly script start \0"),
        PRESS => ptr!(b"fly script press \0"),
        _ => ptr!(b"fly script run \0"),
    });
    cmd.bytes(ui.s + CONTENT, get(ui.s + LENGTH));
    if action == CREATE {
        cmd.word(match get(ui.s + FORM_GOAL) {
            COUNTER => ptr!(b" counter \0"),
            REMINDER => ptr!(b" reminder \0"),
            REPORT => ptr!(b" review \0"),
            _ => ptr!(b" handoff \0"),
        });
        cmd.bytes(ui.s + OPTION, get(ui.s + LENGTH + 8));
    } else if action == MAKE || action == CHANGE {
        cmd.push(32);
        cmd.bytes(ui.s + IDEA, get(ui.s + LENGTH + 8));
    } else if action == APPLY {
        cmd.push(32);
        cmd.num(get(ui.d + 12288 + ls::PREVIEW_ID));
    } else if action == PRESS {
        cmd.push(32);
        cmd.num(button);
    }
    cmd.send(ui);
}

fn card(ui: &App, i: u64, x: u64, y: u64, w: u64, h: u64) {
    let selected = i == get(ui.s + FORM_GOAL);
    if selected {
        ui.panel(x - 1, y - 1, w + 2, h + 2, 16, MINT);
    }
    ui.control(x, y, w, h, 15, if selected { 0xe2f5ef } else { INK });
    let large = h >= 62;
    let mid = y + (h >> 1);
    let size = if large { 36u64 } else { 26u64 };
    ui.icon(
        x + 14,
        mid - (size >> 1),
        size,
        match i {
            COUNTER => LUMA,
            REMINDER => FLY_ICON,
            REPORT => NOTES,
            _ => FILES,
        },
    );
    ui.strong(
        x + 27 + size,
        mid - if large { 20 } else { 7 },
        if selected { PEACH } else { WHITE },
        match i {
            COUNTER => desktop::SCRIPT_COUNTER.addr(),
            REMINDER => desktop::FLOW_REMINDER.addr(),
            REPORT => desktop::FLOW_REVIEW.addr(),
            _ => desktop::FLOW_HANDOFF.addr(),
        },
    );
    if large {
        ui.small(
            x + 27 + size,
            mid + 7,
            SOFT,
            match i {
                COUNTER => desktop::SCRIPT_COUNTER_HINT.addr(),
                REMINDER => desktop::SCRIPT_REMINDER_HINT.addr(),
                REPORT => desktop::SCRIPT_REVIEW_HINT.addr(),
                _ => desktop::SCRIPT_HANDOFF_HINT.addr(),
            },
        );
    }
}

fn form(ui: &App) {
    if ui.hit(ui.w - 200, 114, 176, 36) || ui.key(134) {
        begin_description(ui, DESCRIBE);
        return;
    }
    if ui.hit(ui.w - 356, 114, 146, 36) {
        begin_description(ui, EXTEND);
        return;
    }
    if ui.hit(ui.w - 318, 64, 146, 40) {
        let mut cmd = Buffer::new(ui);
        cmd.word(ptr!(b"fly script list\0"));
        cmd.send(ui);
        return;
    }
    if ui.ev == DRAW {
        ui.button(ui.w - 318, 64, 146, desktop::SCRIPT_LIBRARY.addr(), false);
    }
    let foot = ui.h - 64;
    let w = div(ui.w - 60, 2);
    let top = 161u64;
    let h = div(ui.h - top - 186, 2);
    let choice = get(ui.s + FORM_GOAL);
    if ui.ev == DRAW {
        ui.strong(26, 125, WHITE, desktop::SCRIPT_CHOOSE.addr());
        pill(
            ui,
            ui.w - 356,
            114,
            146,
            desktop::SCRIPT_EXTEND.addr(),
            false,
        );
        pill(ui, ui.w - 200, 114, 176, desktop::SCRIPT_AI.addr(), true);
    }
    let mut i = 0u64;
    while i < 4 {
        let x = 24 + (i & 1) * (w + 12);
        let y = top + (i >> 1) * (h + 10);
        if ui.hit(x, y, w, h) {
            if choice != i {
                template(ui, i);
            }
            return;
        }
        if ui.ev == DRAW {
            card(ui, i, x, y, w, h);
        }
        i = i + 1;
    }
    let name = valid(ui, 0);
    let aux = valid(ui, 1);
    let button = div(ui.w - 68, 3);
    if ui.hit(24, foot, button, 40) {
        send(ui, EDIT, 0);
        return;
    }
    if ui.hit(34 + button, foot, button, 40) {
        send(ui, RUN, 0);
        return;
    }
    if ui.key(13) || ui.hit(44 + 2 * button, foot, button, 40) {
        send(ui, CREATE, 0);
        return;
    }
    if ui.ev == DRAW {
        ui.button(24, foot, button, desktop::SCRIPT_EDIT.addr(), false);
        ui.button(
            34 + button,
            foot,
            button,
            desktop::SCRIPT_OPEN.addr(),
            false,
        );
        ui.button(
            44 + 2 * button,
            foot,
            button,
            desktop::SCRIPT_CREATE.addr(),
            name && aux,
        );
    }
    let field = get(ui.s + FIELD);
    let mut editor = Editor::new(
        ui,
        if field == 0 {
            13
        } else if choice < REPORT {
            5
        } else {
            16
        },
    );
    editor.data = ui.s + if field == 0 { CONTENT } else { OPTION };
    if ui.ev == KEY && editor.edit(ui.a) {
        set(ui.s + LENGTH + field * 8, editor.len);
    }
    i = 0;
    while i < 2 {
        let x = 24 + i * (w + 12);
        let y = foot - 67;
        let len = get(ui.s + LENGTH + i * 8);
        let bad = len != 0 && !(if i == 0 { name } else { aux });
        if ui.hit(x, y, w, 44) {
            if field != i {
                focus(ui, i);
                return;
            }
            editor.click(if ui.a > x + 12 { ui.a - x - 12 } else { 0 }, 0, 1);
        } else if ui.ev == DRAW {
            let title = if i == 0 {
                if bad {
                    desktop::SCRIPT_RULE.addr()
                } else {
                    desktop::SCRIPT_FILE.addr()
                }
            } else if choice == COUNTER {
                desktop::SCRIPT_STEP.addr()
            } else if choice == REMINDER {
                desktop::SCRIPT_MINUTES.addr()
            } else if bad {
                desktop::FLOW_PROJECT_RULE.addr()
            } else {
                desktop::FLOW_PROJECT.addr()
            };
            if bad {
                ui.small(x + 1, y - 23, DANGER, title);
            } else {
                ui.strong(x + 1, y - 23, WHITE, title);
            }
            ui.panel(
                x - 1,
                y - 1,
                w + 2,
                46,
                13,
                if bad {
                    DANGER
                } else if field == i {
                    MINT
                } else {
                    LINE
                },
            );
            ui.control(x, y, w, 44, 12, INK);
            if i == 0 {
                ui.label(x + w - 48, y + 15, SOFT, ptr!(b".md\0"));
            } else if len == 0 && field != i {
                ui.label(x + 12, y + 15, SOFT, desktop::FLOW_EXAMPLE.addr());
            }
            if field == i {
                editor.paint(ui, x + 12, y + 15, 1);
            } else {
                let p = ui.s + if i == 0 { CONTENT } else { OPTION };
                ui.words(CAPTION, x + 12, y + 15, WHITE, p, len, 0);
            }
        }
        i = i + 1;
    }
    editor.persist(ui);
}

fn begin_description(ui: &App, view: u64) {
    clear(ui.s + IDEA, 104);
    set(ui.s + EXTRAS, 0);
    set(ui.s + LENGTH + 8, 0);
    set(ui.s + VIEW, view);
    focus(ui, 1);
}

fn end_description(ui: &App) {
    clear(ui.s + IDEA, 104);
    template(ui, get(ui.s + FORM_GOAL));
}

fn has_idea(ui: &App, n: u64) -> bool {
    if n > IDEA_MAX {
        return false;
    }
    let mut i = 0u64;
    let mut visible = false;
    while i < n {
        let c = byte(ui.s + IDEA + i);
        if c < 32 || c > 126 {
            return false;
        }
        visible = visible || c != 32;
        i = i + 1;
    }
    visible
}

// Examples only fill the editor. They take exactly the same route as
// hand-written descriptions when the user explicitly submits the form.
fn describe(ui: &App, extend: bool) {
    let limit = if extend { CHANGE_MAX } else { IDEA_MAX };
    let field = get(ui.s + FIELD);
    let foot = ui.h - 64;
    let name_y = foot - 67;
    let examples = name_y - 82;
    let top = 184u64;
    let height = examples - top - 12;
    let rows = div(height - 20, 23);
    let n = get(ui.s + LENGTH + 8);
    let name = get(ui.s + LENGTH);
    let overflow = get(ui.s + EXTRAS) != 0;
    let ready = !overflow && n <= limit && has_idea(ui, n);
    let valid_name = valid(ui, 0);
    let bad = name != 0 && !valid_name;
    let w = ui.w - 48;
    let column = div(ui.w - 172, 3);
    if ui.key(13) && field == 1 {
        if ready {
            focus(ui, 0);
        }
        return;
    }
    if ui.hit(ui.w - 224, foot, 200, 40) || ui.key(13) {
        if ready {
            send(ui, if extend { CHANGE } else { MAKE }, 0);
        } else {
            focus(ui, 1);
        }
        return;
    }
    let mut i = 0u64;
    while i < 3 {
        let x = 124 + i * (column + 12);
        if ui.hit(x, examples, column, 36) {
            let p = if extend {
                match i {
                    0 => desktop::SCRIPT_ADD_LIST.addr(),
                    1 => desktop::SCRIPT_ADD_COUNTER.addr(),
                    _ => desktop::SCRIPT_ADD_FIELD.addr(),
                }
            } else {
                match i {
                    0 => desktop::SCRIPT_WATER.addr(),
                    1 => desktop::SCRIPT_SHOPPING.addr(),
                    _ => desktop::SCRIPT_BREAKS.addr(),
                }
            };
            let len = string(p);
            if len <= limit {
                copy(ui.s + IDEA, p, len);
                set(ui.s + LENGTH + 8, len);
                set(ui.s + EXTRAS, 0);
                focus(ui, 1);
            }
            return;
        }
        if ui.ev == DRAW {
            pill(
                ui,
                x,
                examples,
                column,
                if extend {
                    match i {
                        0 => desktop::SCRIPT_LIST.addr(),
                        1 => desktop::SCRIPT_COUNTER.addr(),
                        _ => desktop::SCRIPT_FIELD.addr(),
                    }
                } else {
                    match i {
                        0 => desktop::SCRIPT_SAMPLE_APP.addr(),
                        1 => desktop::SCRIPT_SAMPLE_LIST.addr(),
                        _ => desktop::SCRIPT_SAMPLE_TASK.addr(),
                    }
                },
                false,
            );
        }
        i = i + 1;
    }
    let mut editor = Editor::new(ui, if field == 1 { limit } else { 13 });
    editor.data = ui.s + if field == 1 { IDEA } else { CONTENT };
    // Never submit a description that the editor silently truncated.
    if ui.ev == KEY && field == 1 && n == limit && ui.a >= 32 && ui.a < 127 {
        set(ui.s + EXTRAS, 1);
        return;
    }
    if ui.ev == KEY && editor.edit(ui.a) {
        set(ui.s + LENGTH + field * 8, editor.len);
        if field == 1 {
            set(ui.s + EXTRAS, 0);
        }
    }
    if ui.hit(24, top, w, height) || ui.hit(24, name_y, w, 44) {
        let next = if ui.b >= name_y { 0u64 } else { 1u64 };
        if field != next {
            focus(ui, next);
            return;
        }
        let y = if next == 0 { name_y + 15 } else { top + 15 };
        editor.click(
            if ui.a > 36 { ui.a - 36 } else { 0 },
            if ui.b > y { ui.b - y } else { 0 },
            if next == 0 { 1 } else { rows },
        );
    }
    if ui.ev == DRAW {
        ui.strong(
            26,
            123,
            WHITE,
            if extend {
                desktop::SCRIPT_CHANGE.addr()
            } else {
                desktop::SCRIPT_PROMPT.addr()
            },
        );
        if overflow {
            ui.small(
                26,
                153,
                DANGER,
                if extend {
                    desktop::SCRIPT_COPY_SHORTEN.addr()
                } else {
                    desktop::SCRIPT_SHORTEN.addr()
                },
            );
        } else {
            ui.small(26, 153, SOFT, desktop::SCRIPT_HINT.addr());
        }
        ui.small(26, examples + 11, SOFT, desktop::SCRIPT_EXAMPLES.addr());
        ui.panel(ui.w - 188, 118, 164, 28, 13, 0xe2f5ef);
        ui.center(ui.w - 188, 125, 164, PEACH, desktop::SCRIPT_LOCAL.addr());
        ui.panel(
            23,
            top - 1,
            w + 2,
            height + 2,
            15,
            if overflow {
                DANGER
            } else if field == 1 {
                MINT
            } else {
                LINE
            },
        );
        ui.control(24, top, w, height, 14, INK);
        if field == 1 {
            editor.paint(ui, 36, top + 15, rows);
        } else {
            ui.wrap(36, top + 15, ui.s + IDEA, n, rows);
        }
        let mut count = Buffer::new(ui);
        count.num(n);
        count.word(ptr!(b" / \0"));
        count.num(limit);
        ui.words(
            CENTER,
            ui.w - 114,
            152,
            if n == limit { GOLD } else { SOFT },
            count.p,
            count.n,
            88,
        );
        if bad {
            ui.small(26, name_y - 23, DANGER, desktop::SCRIPT_RULE.addr());
        } else {
            ui.strong(
                26,
                name_y - 23,
                WHITE,
                if extend {
                    desktop::SCRIPT_ORIGINAL.addr()
                } else {
                    desktop::SCRIPT_FILE.addr()
                },
            );
        }
        ui.panel(
            23,
            name_y - 1,
            w + 2,
            46,
            13,
            if bad {
                DANGER
            } else if field == 0 {
                MINT
            } else {
                LINE
            },
        );
        ui.control(24, name_y, w, 44, 12, INK);
        ui.label(ui.w - 72, name_y + 15, SOFT, ptr!(b".md\0"));
        if field == 0 {
            editor.paint(ui, 36, name_y + 15, 1);
        } else {
            ui.words(CAPTION, 36, name_y + 15, WHITE, ui.s + CONTENT, name, 0);
        }
        ui.small(
            26,
            foot + 14,
            SOFT,
            if extend {
                desktop::SCRIPT_PRESERVE.addr()
            } else {
                desktop::SCRIPT_PREVIEW_HINT.addr()
            },
        );
        ui.button(
            ui.w - 224,
            foot,
            200,
            if extend {
                desktop::SCRIPT_COPY_PREVIEW.addr()
            } else {
                desktop::SCRIPT_CREATE.addr()
            },
            ready && valid_name,
        );
    }
    editor.persist(ui);
}

fn preview_copy(ui: &App) {
    let data = ui.d + 12288;
    let foot = ui.h - 64;
    // Keep approval out of the preview button's hit area. A held Enter or
    // a double click on Preview must never create a file.
    if ui.hit(24, foot, 202, 40) {
        send(ui, APPLY, 0);
    } else if ui.ev == DRAW {
        let w = div(ui.w - 88, 2);
        let mut i = 0u64;
        while i < 2 {
            let x = 24 + i * (w + 40);
            let p = data + if i == 0 { ls::NAME } else { ls::TARGET };
            let mut file = Buffer::new(ui);
            file.bytes(p, min(string(p), 12));
            file.word(ptr!(b".md\0"));
            ui.panel(x, 122, w, 80, 16, if i == 0 { INK } else { 0xe2f5ef });
            ui.small(
                x + 16,
                138,
                SOFT,
                if i == 0 {
                    desktop::SCRIPT_ORIGINAL.addr()
                } else {
                    desktop::SCRIPT_NEW_COPY.addr()
                },
            );
            caption(
                ui,
                x + 16,
                164,
                w - 24,
                file.p,
                file.n,
                if i == 0 { WHITE } else { PEACH },
            );
            i = i + 1;
        }
        ui.center(24 + w, 155, 40, PEACH, desktop::QUICK_START_ARROW.addr());
        let mut top = 218u64;
        let prompt = min(get(ui.s + LENGTH + 8), CHANGE_MAX);
        if prompt > 0 {
            let h = if prompt <= 32 { 76 } else { 100 };
            ui.panel(24, top, ui.w - 48, h, 16, 0xd4eae9);
            ui.small(44, top + 16, SOFT, desktop::YOUR_MESSAGE.addr());
            ui.wrap(44, top + 40, ui.s + IDEA, prompt, 2);
            top = top + h + 12;
        }
        ui.panel(24, top, ui.w - 48, foot - top - 16, 18, INK);
        ui.icon(42, top + 10, 28, FLY_ICON);
        ui.strong(80, top + 17, PEACH, desktop::FLY_NAME.addr());
        // The first and last lines describe the destination and CLI
        // command. The cards and approval button already show those.
        let p = ui.d + 16384;
        let n = min(get(ui.s + RECEIPT_SIZE), 256);
        let mut start = 0u64;
        while start < n && byte(p + start) != 10 {
            start = start + 1;
        }
        let mut end = n;
        while end > start && byte(p + end - 1) != 10 {
            end = end - 1;
        }
        if end > start + 1 {
            ui.wrap(
                44,
                top + 50,
                p + start + 1,
                end - start - 1,
                div(foot - top - 68, 22),
            );
        } else {
            ui.wrap(44, top + 50, p, n, div(foot - top - 68, 22));
        }
        ui.button(24, foot, 202, desktop::SCRIPT_COPY_APPLY.addr(), true);
        ui.small(244, foot + 14, SOFT, desktop::SCRIPT_PRESERVE.addr());
    }
}

fn confirm_reset(ui: &App) {
    let y = (ui.h >> 1) + 60;
    let w = div(ui.w - 108, 2);
    // Keep approval away from the original button. Repeated clicks and
    // an Enter key still held down must never confirm a reset.
    if ui.hit(48, y, w, 40) {
        send(ui, RESET, 0);
    } else if ui.hit(60 + w, y, w, 40) {
        set(ui.s + VIEW, RUNNER);
    } else if ui.ev == DRAW {
        ui.panel(24, 118, ui.w - 48, ui.h - 142, 18, INK);
        ui.center(
            30,
            y - 116,
            ui.w - 60,
            WHITE,
            desktop::SCRIPT_RESET_CHECK.addr(),
        );
        ui.center(
            30,
            y - 82,
            ui.w - 60,
            SOFT,
            desktop::SCRIPT_RESET_HINT.addr(),
        );
        ui.control(48, y, w, 40, 12, DANGER);
        ui.center(48, y + 13, w, INK, desktop::SCRIPT_RESET.addr());
        ui.button(60 + w, y, w, desktop::SCRIPT_CANCEL.addr(), false);
    }
}

fn runner(ui: &App) {
    let desc = ui.d + 12288;
    let foot = ui.h - 64;
    let app = get(desc + ls::KIND) == ls::APP;
    if app && ui.hit(ui.w - 318, 64, 146, 40) {
        send(ui, WINDOW, 0);
        return;
    }
    let wide = div(ui.w - 60, 2);
    if ui.hit(24, foot, wide, 40) {
        send(ui, EDIT, 0);
        return;
    }
    if ui.hit(36 + wide, foot, wide, 40) {
        if app {
            set(ui.s + VIEW, CONFIRM_RESET);
        } else {
            send(ui, SCHEDULE, 0);
        }
        return;
    }
    if ui.ev == DRAW {
        ui.panel(24, 118, ui.w - 48, foot - 136, 18, INK);
        ui.button(24, foot, wide, desktop::SCRIPT_EDIT.addr(), false);
        ui.button(
            36 + wide,
            foot,
            wide,
            if app {
                desktop::SCRIPT_RESET.addr()
            } else {
                desktop::SCRIPT_START.addr()
            },
            !app,
        );
    }
    if app {
        if ui.ev == DRAW {
            ui.center(
                44,
                foot - 108,
                ui.w - 88,
                SOFT,
                if get(desc + ls::ROLLOVER) == 1 {
                    desktop::SCRIPT_AUTO_DAILY.addr()
                } else {
                    desktop::SCRIPT_AUTO.addr()
                },
            );
        }
        buttons(ui, desc, foot);
    } else if ui.ev == DRAW {
        schedule(ui, desc, foot);
    }
}

fn buttons(ui: &App, desc: u64, foot: u64) {
    let count = min(get(desc + ls::COUNT), 3);
    if count == 0 {
        return;
    }
    let w = div(ui.w - 76, count) - 10;
    let y = foot - 74;
    let mut i = 0u64;
    while i < count {
        let x = 43 + i * (w + 10);
        let label = desc + ls::BUTTONS + i * ls::STRIDE;
        if ui.hit(x, y, w, 40) || ui.key(49 + i) {
            send(ui, PRESS, i + 1);
            return;
        }
        if ui.ev == DRAW {
            if pixels(label) + 16 <= w {
                ui.button(x, y, w, label, i == 0);
            } else {
                ui.control(x, y, w, 40, 12, if i == 0 { PEACH } else { LIT });
                caption(
                    ui,
                    x + 12,
                    y + 13,
                    w - 24,
                    label,
                    string(label),
                    if i == 0 { INK } else { WHITE },
                );
            }
        }
        i = i + 1;
    }
    if ui.ev != DRAW {
        return;
    }
    let middle = (118 + y) >> 1;
    let spacing = min((ui.h - 390) >> 2, 34);
    let title = desc + ls::TITLE;
    let width = pixels(title);
    let top = middle - 53 - spacing;
    if width * 2 <= ui.w - 88 && ui.h >= 440 {
        ui.title((ui.w >> 1) - width, top, WHITE, title);
    } else {
        ui.center(44, top, ui.w - 88, WHITE, title);
    }
    ui.center(44, middle - 28, ui.w - 88, SOFT, desc + ls::LABEL);
    let value = if get(desc + ls::TYPE) == ls::TEXT {
        desc + ls::DISPLAY
    } else {
        let mut number = Buffer::new(ui);
        number.num(get(desc + ls::VALUE));
        number.push(0);
        number.p
    };
    let width = pixels(value);
    if width * 2 <= ui.w - 88 {
        ui.title((ui.w >> 1) - width, middle - 4, PEACH, value);
    } else {
        ui.center(44, middle + 4, ui.w - 88, PEACH, value);
    }
    let message = desc + ls::MESSAGE;
    if byte(message) != 0 {
        let w = min(pixels(message) + 30, ui.w - 80);
        let x = (ui.w - w) >> 1;
        let y = middle + 32 + (spacing >> 1);
        ui.panel(x, y - 4, w, 24, 10, 0xe2f5ef);
        ui.center(x, y, w, PEACH, message);
    }
}

// Show the exact cadence and action before scheduling. Never round a
// 61-second interval up to two minutes or accept Enter as confirmation.
fn schedule(ui: &App, desc: u64, foot: u64) {
    let middle = (118 + foot - 18) >> 1;
    let spacing = min((ui.h - 390) >> 2, 32);
    let y = middle - 75 - spacing;
    ui.center(44, y, ui.w - 88, PEACH, desktop::SCRIPT_PREVIEW.addr());
    ui.center(44, y + 24, ui.w - 88, WHITE, desc + ls::TITLE);
    let mut timing = Buffer::new(ui);
    let seconds = get(desc + ls::TIME);
    let timer = get(desc + ls::TIMER);
    if timer == ls::ONCE || timer == ls::EVERY {
        timing.word(if timer == ls::ONCE {
            desktop::FLY_IN.addr()
        } else {
            desktop::FLY_EVERY.addr()
        });
        if div(seconds, 60) * 60 != seconds {
            timing.num(seconds);
            timing.push(115);
        } else {
            timing.duration(seconds);
        }
    } else {
        timing.word(if timer == ls::DAILY {
            desktop::FLY_TIME_DAILY.addr()
        } else {
            desktop::FLY_WEEKDAYS.addr()
        });
        timing.push(32);
        let hours = div(seconds, 3600);
        timing.pair(hours);
        timing.push(58);
        timing.pair(div(seconds, 60) - hours * 60);
    }
    timing.push(0);
    let width = min(pixels(timing.p) + 48, ui.w - 80);
    let x = (ui.w - width) >> 1;
    ui.panel(x, middle - 25, width, 34, 15, 0xe2f5ef);
    ui.center(x, middle - 15, width, PEACH, timing.p);
    let label = match get(desc + ls::ACTION) {
        ls::REMIND => desktop::FLOW_REMINDER.addr(),
        ls::REVIEW => desktop::FLOW_REVIEW.addr(),
        _ => desktop::FLOW_HANDOFF.addr(),
    };
    let top = middle + 22 + (spacing >> 1);
    ui.center(44, top, ui.w - 88, SOFT, label);
    let target = desc + ls::TARGET;
    if pixels(target) <= ui.w - 88 {
        ui.center(44, top + 23, ui.w - 88, WHITE, target);
    } else {
        // A reminder may contain 48 ASCII characters. No line can exceed
        // 32 characters at the minimum width. Prefer a word boundary near
        // the middle, but keep the message complete even without spaces.
        let n = min(string(target), 48);
        let mut cut = n >> 1;
        let mut i = 0u64;
        while i <= 8 && i <= cut && cut + i < n {
            if byte(target + cut - i) == 32 {
                cut = cut - i;
                break;
            }
            if byte(target + cut + i) == 32 {
                cut = cut + i;
                break;
            }
            i = i + 1;
        }
        ui.words(CENTER, 44, top + 23, WHITE, target, cut, ui.w - 88);
        ui.words(
            CENTER,
            44,
            top + 45,
            WHITE,
            target + cut,
            n - cut,
            ui.w - 88,
        );
    }
    if get(desc + ls::ACTION) != ls::REMIND && ui.h >= 460 {
        ui.center(44, top + 61, ui.w - 88, SOFT, desktop::FLOW_LIMIT.addr());
    }
}
