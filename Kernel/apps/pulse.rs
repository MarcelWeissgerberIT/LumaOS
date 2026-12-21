//! Live System view. Page zero contains counters from EL1. This view
//! never asks the user processes for their names, arguments or data.
use super::*;
#[path = "../pulse_layout.rs"]
mod layout;
use layout::{Button, Table, DETAILS, PAGE_AT};
use script_window::{number, pixels};

const ORANGE: u64 = 0x974414;
const RED: u64 = 0xa53c2b;

fn name(id: u64) -> u64 {
    match id {
        NOTES => desktop::APP_NOTES.addr(),
        SYSTEM_APP => desktop::APP_SYSTEM.addr(),
        HELP => desktop::APP_HELP.addr(),
        FILES => desktop::APP_FILES.addr(),
        LUMA => desktop::APP_LUMA.addr(),
        LM => desktop::PULSE_LM.addr(),
        7 => ptr!(b"Intent\0"),
        PLANNER => desktop::PULSE_PLAN.addr(),
        WEB_PROCESS => desktop::APP_WEB.addr(),
        SCRIPT_A_PROCESS => desktop::PULSE_A.addr(),
        SCRIPT_B_PROCESS => desktop::PULSE_B.addr(),
        _ => desktop::PULSE_EXTERNAL.addr(),
    }
}

fn model(id: u64) -> u64 {
    match id {
        1 => desktop::PULSE_LM.addr(),
        2 => ptr!(b"GGUF\0"),
        3 => desktop::FLY_NAME.addr(),
        4 => desktop::SCRIPT_NAME.addr(),
        _ => desktop::SCRIPT_LOCAL.addr(),
    }
}

// Temporary text goes into System's private page 1, beyond the tab,
// device summary and page selector. Each drawing call copies the text.
struct Line {
    p: u64,
    n: u64,
}
impl Line {
    fn new(ui: &App) -> Self {
        Self {
            p: ui.s + 128,
            n: 0,
        }
    }
    // A second, independent scratch string for numeric fields.
    fn field(ui: &App) -> Self {
        Self {
            p: ui.s + 256,
            n: 0,
        }
    }
    fn text(&mut self, src: u64) {
        let n = utf8::prefix(src, string(src), TEXT_BYTES - 1 - self.n);
        let mut i = 0u64;
        while i < n {
            put(self.p + self.n + i, byte(src + i));
            i = i + 1;
        }
        self.n = self.n + n;
    }
    fn add(&mut self, n: u64) {
        if self.n + 20 < TEXT_BYTES {
            self.n = self.n + number(self.p + self.n, n);
        }
    }
    fn sep(&mut self) {
        self.text(ptr!(b"  \xc2\xb7  \0"));
    }
    // Pack adjacent readings into a single draw command. Use the same
    // advances as CAPTION and round to the nearest space, not byte count.
    fn align(&mut self, edge: u64, field: u64) {
        let used = pixels(self.end()) + pixels(field);
        if edge > used {
            let space = widths::advance(32);
            let pad = div(edge - used + (space >> 1), space);
            let stop = min(self.n + pad, TEXT_BYTES - 1 - string(field));
            while self.n < stop {
                put(self.p + self.n, 32);
                self.n = self.n + 1;
            }
        }
        self.text(field);
    }
    fn end(&self) -> u64 {
        put(self.p + self.n, 0);
        self.p
    }
}

fn right(ui: &App, x: u64, y: u64, color: u64, text: u64) {
    ui.label(x - pixels(text), y, color, text);
}

// Eight digits fit even at the minimum width. Keep sub-millisecond
// activity visible without rounding a small positive duration to zero.
fn value(ui: &App, n: u64, elapsed: bool) -> u64 {
    let mut line = Line::field(ui);
    if elapsed && n > 0 && n < 1000 {
        if n < 100 {
            line.text(ptr!(b"<0.1\0"));
        } else {
            line.text(ptr!(b"0.\0"));
            line.add(div(n, 100));
        }
    } else {
        let units = if elapsed { div(n, 1000) } else { n };
        if units > 99999999 {
            line.text(ptr!(b">99M\0"));
        } else {
            line.add(units);
        }
    }
    line.end()
}

fn percent(ui: &App, tenths: u64) -> u64 {
    if get(ui.d + PULSE_WINDOW_US) == 0 {
        return ptr!(b"--\0");
    }
    let mut line = Line::field(ui);
    let whole = div(tenths, 10);
    let fraction = tenths - whole * 10;
    line.add(whole);
    if fraction != 0 {
        line.text(ptr!(b".\0"));
        line.add(fraction);
    }
    line.text(ptr!(b"%\0"));
    line.end()
}

fn cores(ui: &App, y: u64) {
    ui.panel(24, y, ui.w - 48, 46, 13, 0xf3f8fa);
    let span = (ui.w - 48) >> 2;
    let track = span - 24;
    let mut i = 0u64;
    while i < 4 {
        let x = 36 + i * span;
        let load = min(1000, get(ui.d + PULSE_CPU + i * 8));
        let mut line = Line::new(ui);
        line.text(ptr!(b"CPU \0"));
        line.add(i);
        line.align(track, percent(ui, load));
        ui.label(x, y + 8, WHITE, line.end());
        ui.panel(x, y + 31, track, 6, 3, 0xd5e4e9);
        if load > 0 {
            let fill = div(track * load + 999, 1000);
            let color = if load >= 900 { 0xce681b } else { 0x008778 };
            ui.panel(x, y + 31, fill, 6, min(3, fill >> 1), color);
        }
        i = i + 1;
    }
}

fn ai(ui: &App, x: u64, width: u64, height: u64) {
    let runs = get(ui.d + PULSE_RUNS);
    let at = x + 51;
    let y = 118 + ((height - 36) >> 1);
    ui.panel(x, 118, width, height, 14, 0xe7f0ff);
    ui.icon(x + 12, 118 + ((height - 28) >> 1), 28, LUMA);
    let mut caption = Line::new(ui);
    caption.text(model(get(ui.d + PULSE_MODEL_ID)));
    let bytes = get(ui.d + PULSE_MODEL);
    if bytes != 0 {
        caption.sep();
        if bytes < (1 << 20) {
            caption.add((bytes + 1023) >> 10);
            caption.text(ptr!(b" KiB\0"));
        } else {
            caption.add(bytes >> 20);
            caption.text(ptr!(b" MiB\0"));
        }
    }
    ui.strong(at, y, WHITE, caption.end());
    if runs == 0 {
        ui.small(at, y + 22, SOFT, desktop::PULSE_READY.addr());
        return;
    }
    let rate = get(ui.d + PULSE_RATE);
    let mut details = Line::new(ui);
    details.add(get(ui.d + PULSE_TOKENS));
    details.text(ptr!(b" tok\0"));
    details.sep();
    let whole = div(rate, 10);
    details.add(whole);
    details.text(ptr!(b".\0"));
    details.add(rate - whole * 10);
    details.text(ptr!(b" tok/s\0"));
    if width >= 432 {
        details.sep();
        details.text(desktop::PULSE_ROUNDS.addr());
        details.text(ptr!(b" \0"));
        details.add(runs);
        details.sep();
        details.add(get(ui.d + PULSE_WORKERS));
        details.text(ptr!(b" CPU\0"));
    }
    ui.small(at, y + 22, SOFT, details.end());
}

fn watcher(ui: &App, x: u64, width: u64, height: u64, reason: u64) {
    let alert = reason != 0;
    let active = get(ui.d + PULSE_WATCH) != 0;
    let at = if alert { x + 39 } else { x + 51 };
    let y = 118 + ((height - 36) >> 1);
    if alert {
        ui.control(x, 118, width, height, 14, 0xffefdd);
        ui.icon(x + 12, y - 2, 20, FLY_ICON);
    } else {
        ui.panel(
            x,
            118,
            width,
            height,
            14,
            if active { 0xe1f6ed } else { LIT },
        );
        ui.icon(x + 12, 118 + ((height - 28) >> 1), 28, FLY_ICON);
    }
    let mut caption = Line::new(ui);
    caption.text(desktop::FLY_NAME.addr());
    if alert {
        caption.sep();
        caption.add(get(ui.d + PULSE_ALERTS));
    }
    ui.strong(at, y, WHITE, caption.end());
    if alert {
        right(ui, x + width - 12, y, ORANGE, desktop::PULSE_ACK.addr());
        let mut description = Line::new(ui);
        description.text(name(get(ui.d + PULSE_ALERT_ID)));
        description.sep();
        description.text(match reason {
            1 => desktop::PULSE_SLOW.addr(),
            2 => desktop::PULSE_REPEATED.addr(),
            3 => desktop::PULSE_TIMEOUT.addr(),
            _ => desktop::PULSE_FAULT.addr(),
        });
        ui.small(x + 12, y + 22, ORANGE, description.end());
    } else if active {
        ui.small(at, y + 22, PEACH, desktop::PULSE_CLEAR.addr());
    } else {
        ui.small(at, y + 22, SOFT, desktop::PULSE_PAUSED.addr());
    }
}

// Pulse owns page 1 offsets 80..111. Views retain the page number, but
// actions refer to a specific role and serial, never to a row index.
const PICKED: u64 = 88;
const INSTANCE: u64 = 96;

fn history(ui: &App, height: u64) {
    let card = div(ui.w - 72, 3);
    let warmup = get(ui.d + PULSE_POINTS) == 0;
    let tiny = get(ui.d + PULSE_TINY);
    let mut i = 0u64;
    while i < 3 {
        let x = 24 + i * (card + 12);
        let color = match i {
            0 => 0x008778,
            1 => 0x4863cf,
            _ => 0x904bb8,
        };
        let title = match i {
            0 => ptr!(b"CPU\0"),
            1 if card < 180 => ptr!(b"RAM\0"),
            1 => desktop::PULSE_POOL.addr(),
            _ => desktop::PULSE_AI_LOAD.addr(),
        };
        ui.panel(x, 118, card, height, 15, INK);
        ui.panel(x + 13, 135, 8, 8, 4, color);
        ui.strong(x + 28, 131, WHITE, title);
        let current = if warmup {
            ptr!(b"--\0")
        } else if tiny & (1 << i) != 0 {
            ptr!(b"<0.1%\0")
        } else {
            percent(ui, min(1000, get(ui.d + PULSE_VALUES + i * 8)))
        };
        right(ui, x + card - 14, 131, color, current);
        if card >= 270 && !warmup {
            let mut peak = Line::new(ui);
            peak.text(desktop::PULSE_MAX.addr());
            peak.text(ptr!(b" \0"));
            peak.text(if tiny & (1 << (8 + i)) != 0 {
                ptr!(b"<0.1%\0")
            } else {
                percent(ui, min(1000, get(ui.d + PULSE_PEAKS + i * 8)))
            });
            ui.small(x + card - 158, 133, SOFT, peak.end());
        }
        // Only a series selector and a rectangle cross the ABI. EL1
        // draws the samples directly from its private rolling history.
        ui.record(
            PULSE_CHART,
            x + 12,
            157,
            color,
            (card - 24) | ((height - 49) << 16) | (i << 32),
        );
        i = i + 1;
    }
}

fn process(ui: &App, row: u64, y: u64, extent: u64, columns: u64) {
    let id = get(row);
    let state = get(row + 32);
    let warning = get(ui.d + PULSE_REASON) != 0 && id == get(ui.d + PULSE_ALERT_ID);
    let accent = if warning {
        ORANGE
    } else if state == 2 {
        RED
    } else if state == 1 {
        MINT
    } else {
        SOFT
    };
    if (id >= NOTES && id <= LUMA) || id == WEB_PROCESS {
        ui.icon(39, y - 2, 19, if id == WEB_PROCESS { WEB } else { id });
    } else {
        ui.panel(44, y + 3, 9, 9, 4, accent);
    }
    ui.label(66, y, if warning { ORANGE } else { WHITE }, name(id));
    let mut status = Line::new(ui);
    status.text(if get(row + 88) & 8 != 0 {
        desktop::PULSE_STOPPED.addr()
    } else {
        match state {
            1 => desktop::PULSE_ACTIVE.addr(),
            2 => desktop::PULSE_FAILED.addr(),
            3 => desktop::PULSE_DONE.addr(),
            _ => desktop::PULSE_IDLE.addr(),
        }
    });
    let restarts = get(row + 72);
    if restarts != 0 && (ui.w >= 852 || pixels(status.end()) <= 54) {
        status.text(ptr!(b" +\0"));
        status.add(min(99, restarts));
        if restarts > 99 {
            status.text(ptr!(b"+\0"));
        }
    }
    ui.label(185 + (extent >> 3), y, accent, status.end());
    let edge = ui.w - 40;
    let step = div(edge - 266 - (extent >> 3), columns);
    let load = min(4000, get(row + 64));
    let mut fields = Line::new(ui);
    fields.align(56, percent(ui, load));
    if columns == 6 {
        fields.align(56 + step, value(ui, get(row + 40), false));
        fields.align(56 + 2 * step, value(ui, get(row + 48), true));
        ui.label(edge - 5 * step - 56, y, WHITE, fields.end());
    } else {
        fields.align(56 + step, value(ui, get(row + 8), false));
        ui.label(edge - (columns - 1) * step - 56, y, WHITE, fields.end());
    }
    let ram = get(row + 24) * 4;
    fields.n = 0;
    if columns == 6 {
        fields.align(80, value(ui, get(row + 8), false));
        fields.align(80 + step, value(ui, get(row + 16), true));
        fields.align(80 + 2 * step, value(ui, ram, false));
        ui.label(edge - 2 * step - 80, y, WHITE, fields.end());
    } else if columns == 4 {
        fields.align(80, value(ui, get(row + 16), true));
        fields.align(80 + step, value(ui, ram, false));
        ui.label(edge - step - 80, y, WHITE, fields.end());
    } else {
        right(ui, edge, y, WHITE, value(ui, ram, false));
    }
}

fn toolbar(ui: &App, y: u64, details: bool) {
    let mut line = Line::new(ui);
    let restarts = get(ui.d + PULSE_RESTARTS);
    let blocked = get(ui.d + PULSE_BLOCKED);
    let alerts = get(ui.d + PULSE_ALERTS);
    let mut i = 0u64;
    while i < 2 {
        let active = if i == 0 { !details } else { details };
        let x = 24 + i * 108;
        ui.control(x, y, 104, 30, 11, if active { PEACH } else { INK });
        ui.center(
            x,
            y + 7,
            104,
            if active { INK } else { WHITE },
            if i == 0 {
                desktop::PULSE_HISTORY.addr()
            } else {
                desktop::PULSE_DETAILS.addr()
            },
        );
        i = i + 1;
    }
    if !details {
        line.text(desktop::PULSE_SCALE.addr());
        line.sep();
        line.add(get(ui.d + PULSE_SPAN));
        line.text(ptr!(b" s\0"));
        if alerts > 0 {
            line.sep();
            line.text(desktop::FLY_NAME.addr());
            line.text(ptr!(b" +\0"));
            line.add(alerts);
        }
    } else if restarts > 0 || blocked > 0 {
        line.text(desktop::PULSE_RESTARTS.addr());
        line.text(ptr!(b" +\0"));
        line.add(restarts);
        if blocked > 0 {
            line.sep();
            line.text(desktop::PULSE_BLOCKED.addr());
            line.text(ptr!(b" \0"));
            line.add(blocked);
        }
    } else {
        line.text(desktop::PULSE_CORE.addr());
        if ui.w >= 852 {
            line.sep();
            line.text(desktop::PULSE_FOOT.addr());
        }
    }
    let caption = line.end();
    let width = min(ui.w - 272, pixels(caption));
    ui.small(
        ui.w - 24 - width,
        y + 9,
        if (blocked != 0 && details) || (alerts != 0 && !details) {
            ORANGE
        } else {
            SOFT
        },
        caption,
    );
}

fn action(ui: &App, op: u64, title: u64, enabled: bool) {
    let primary = op == PULSE_RESTART;
    let button = Button::action(ui.w, ui.h, op);
    let x = button.x;
    let y = button.y;
    let w = button.w;
    if enabled {
        ui.control(
            x,
            y,
            w,
            button.h,
            12,
            if primary { PEACH } else { 0xffe6de },
        );
    } else {
        ui.panel(x, y, w, button.h, 12, 0xe9eff0);
    }
    ui.center(
        x,
        y + 10,
        w,
        if !enabled {
            SOFT
        } else if primary {
            INK
        } else {
            RED
        },
        title,
    );
}

fn footer(ui: &App, page: u64, pages: u64, selected: u64, flags: u64) {
    let foot = ui.h - 48;
    let x = if pages > 1 { 150 } else { 28 };
    if pages > 1 {
        let mut counter = Line::new(ui);
        counter.add(page + 1);
        counter.text(ptr!(b"/\0"));
        counter.add(pages);
        ui.center(58, foot + 10, 48, WHITE, counter.end());
        ui.control(24, foot + 2, 34, 32, 10, if page > 0 { INK } else { LIT });
        ui.center(
            24,
            foot + 10,
            34,
            if page > 0 { PEACH } else { SOFT },
            ptr!(b"<\0"),
        );
        ui.control(
            106,
            foot + 2,
            34,
            32,
            10,
            if page + 1 < pages { INK } else { LIT },
        );
        ui.center(
            106,
            foot + 10,
            34,
            if page + 1 < pages { PEACH } else { SOFT },
            ptr!(b">\0"),
        );
    }
    let result = get(ui.d + PULSE_RESULT);
    let mut line = Line::new(ui);
    if selected != 0 {
        let hint = if flags & 4 != 0 {
            desktop::PULSE_DIRTY.addr()
        } else if flags & 3 == 0 {
            desktop::PULSE_READ_ONLY.addr()
        } else {
            0
        };
        if hint == 0 || ui.w >= 750 {
            line.text(name(get(selected)));
        }
        if hint != 0 {
            if line.n > 0 {
                line.sep();
            }
            line.text(hint);
        }
    } else {
        line.text(match result {
            PULSE_STOP => desktop::PULSE_STOPPED.addr(),
            PULSE_RESTART => desktop::PULSE_RESTARTED.addr(),
            PULSE_DENIED => desktop::PULSE_REFUSED.addr(),
            _ => desktop::PULSE_CHOOSE.addr(),
        });
    }
    ui.small(
        x,
        foot + 12,
        if flags & 4 != 0 || result == PULSE_DENIED {
            ORANGE
        } else {
            SOFT
        },
        line.end(),
    );
    action(ui, PULSE_STOP, desktop::PULSE_END.addr(), flags & 1 != 0);
    action(
        ui,
        PULSE_RESTART,
        if flags & 8 != 0 {
            desktop::PULSE_LAUNCH.addr()
        } else {
            desktop::PULSE_RELAUNCH.addr()
        },
        flags & 2 != 0,
    );
}

fn clear_selection(ui: &App) {
    set(ui.s + PICKED, 0);
    set(ui.s + INSTANCE, 0);
}

fn cancel(ui: &App) {
    clear_selection(ui);
    ui.request(PULSE_CANCEL, 0, 0);
}

fn confirm(ui: &App, op: u64, selected: u64, flags: u64) {
    let x = layout::modal_x(ui.w);
    let y = layout::modal_y(ui.h);
    let button = Button::confirm(ui.w, ui.h);
    let stop = op == PULSE_STOP;
    let start = flags & 8 != 0;
    let valid =
        selected != 0 && ((stop && flags & 1 != 0) || (op == PULSE_RESTART && flags & 2 != 0));
    if ui.ev != DRAW {
        if ui.key(99) || ui.hit(x + 24, y + 158, 202, 40) || !valid {
            cancel(ui);
        } else if button.hit(ui.ev, ui.a, ui.b) {
            ui.request(op, get(selected), get(selected + 80));
        }
        return;
    }
    ui.panel(x, y, 464, 222, 20, INK);
    ui.panel(
        x + 24,
        y + 22,
        38,
        38,
        13,
        if stop { 0xffe6de } else { 0xd9f4ed },
    );
    let id = get(ui.d + PULSE_TARGET);
    if (id >= NOTES && id <= LUMA) || id == WEB_PROCESS {
        ui.icon(x + 29, y + 27, 28, if id == WEB_PROCESS { WEB } else { id });
    } else {
        ui.icon(x + 29, y + 27, 28, FLY_ICON);
    }
    let mut target = Line::new(ui);
    target.text(name(id));
    target.sep();
    target.text(ptr!(b"#\0"));
    target.add(get(ui.d + PULSE_SERIAL));
    ui.strong(x + 75, y + 33, WHITE, target.end());
    let mut question = Line::new(ui);
    question.text(if !valid {
        desktop::PULSE_REFUSED.addr()
    } else if stop {
        desktop::PULSE_END.addr()
    } else if start {
        desktop::PULSE_LAUNCH.addr()
    } else {
        desktop::PULSE_RELAUNCH.addr()
    });
    if valid {
        question.text(ptr!(b"?\0"));
    }
    ui.title(x + 24, y + 75, WHITE, question.end());
    if valid {
        ui.small(
            x + 24,
            y + 117,
            SOFT,
            if stop {
                desktop::PULSE_END_INFO.addr()
            } else if start {
                desktop::PULSE_LAUNCH_INFO.addr()
            } else {
                desktop::PULSE_RELAUNCH_INFO.addr()
            },
        );
    }
    ui.button(x + 24, y + 158, 202, desktop::SCRIPT_CANCEL.addr(), false);
    if valid {
        ui.control(
            button.x,
            button.y,
            button.w,
            button.h,
            12,
            if stop { RED } else { PEACH },
        );
        ui.center(
            button.x,
            button.y + 13,
            button.w,
            INK,
            desktop::FLY_CONFIRM.addr(),
        );
    }
}

pub(super) fn show(ui: &App) {
    let count = min(PULSE_LIMIT, get(ui.d + PULSE_COUNT));
    let reason = get(ui.d + PULSE_REASON);
    let details = get(ui.s + DETAILS) == 1;
    let table = Table::new(ui.h, details);
    let height = table.height;
    let start = table.start();
    let top = start - 25;
    let card = (ui.w - 58) >> 1;
    let right_card = 34 + card;
    let foot = ui.h - 48;
    let available = table.available;
    let rows = table.rows;
    let pages = if count == 0 {
        1
    } else {
        div(count + rows - 1, rows)
    };
    let page_at = ui.s + PAGE_AT;
    let page = min(get(page_at), pages - 1);
    set(page_at, page);
    let first = page * rows;
    let stride = table.stride;
    let mut selected = 0u64;
    let mut i = 0u64;
    // The projected selection is authoritative even if focus or workspace
    // changed while a confirmation was visible.
    let target = get(ui.d + PULSE_TARGET);
    let serial = get(ui.d + PULSE_SERIAL);
    if target != 0 && serial != 0 && target == get(ui.s + PICKED) && serial == get(ui.s + INSTANCE)
    {
        while i < rows && first + i < count {
            let at = ui.d + PULSE_ROWS + (first + i) * PULSE_STRIDE;
            if get(at) == target && get(at + 80) == serial {
                selected = at;
                break;
            }
            i = i + 1;
        }
    }
    let flags = if selected == 0 { 0 } else { get(selected + 88) };
    let pending = get(ui.d + PULSE_PENDING);
    if pending != 0 {
        confirm(ui, pending, selected, flags);
        return;
    }
    if selected == 0 {
        clear_selection(ui);
    }
    if ui.ev != DRAW {
        let show_details = ui.key(100) || ui.hit(132, 128 + height, 104, 30);
        if show_details || ui.key(104) || ui.hit(24, 128 + height, 104, 30) {
            set(ui.s + DETAILS, if show_details { 1 } else { 0 });
            set(page_at, 0);
            cancel(ui);
        } else if reason != 0
            && details
            && (ui.key(13) || ui.hit(right_card, 118, card, height - 56))
        {
            ui.request(ACK_PULSE, 0, 0);
        } else if (ui.key(141) || ui.hit(24, foot + 2, 34, 32)) && page > 0 {
            set(page_at, page - 1);
            cancel(ui);
        } else if (ui.key(143) || ui.hit(106, foot + 2, 34, 32)) && page + 1 < pages {
            set(page_at, page + 1);
            cancel(ui);
        } else if flags & 1 != 0 && Button::action(ui.w, ui.h, PULSE_STOP).hit(ui.ev, ui.a, ui.b) {
            ui.request(PULSE_STOP, target, serial);
        } else if flags & 2 != 0 && Button::action(ui.w, ui.h, PULSE_RESTART).hit(ui.ev, ui.a, ui.b)
        {
            ui.request(PULSE_RESTART, target, serial);
        } else if ui.key(99) {
            cancel(ui);
        } else {
            let j = table.pick(ui.w, ui.ev, ui.a, ui.b);
            if j < rows && first + j < count {
                let at = ui.d + PULSE_ROWS + (first + j) * PULSE_STRIDE;
                set(ui.s + PICKED, get(at));
                set(ui.s + INSTANCE, get(at + 80));
                ui.request(PULSE_SELECT, get(at), get(at + 80));
            }
        }
        return;
    }

    // At most 96 commands: tabs 9, cards and meters 22 (or graphs 18),
    // view switch 5, table 9, rows 40, selection 1 and footer 10.
    if details {
        ai(ui, 24, card, height - 56);
        watcher(ui, right_card, card, height - 56, reason);
        cores(ui, 72 + height);
    } else {
        history(ui, height);
    }
    toolbar(ui, 128 + height, details);
    let extent = ui.w - 560;
    let columns = if ui.w >= 852 {
        6
    } else if ui.w >= 656 {
        4
    } else {
        3
    };
    let edge = ui.w - 40;
    let step = div(edge - 266 - (extent >> 3), columns);
    let header = top + 2;
    ui.panel(24, top + 22, ui.w - 48, available + 5, 15, INK);
    ui.label(40, header, SOFT, desktop::PULSE_NAME.addr());
    ui.label(
        185 + (extent >> 3),
        header,
        SOFT,
        desktop::PULSE_STATE.addr(),
    );
    right(
        ui,
        edge - step * (columns - 1),
        header,
        SOFT,
        ptr!(b"CPU\0"),
    );
    right(ui, edge, header, SOFT, desktop::PULSE_RAM.addr());
    if columns >= 4 {
        right(ui, edge - step, header, SOFT, desktop::PULSE_TIME.addr());
    }
    right(
        ui,
        if columns == 3 {
            edge - step
        } else {
            edge - step * 2
        },
        header,
        SOFT,
        desktop::PULSE_CALLS.addr(),
    );
    if columns == 6 {
        right(
            ui,
            edge - step * 3,
            header,
            SOFT,
            desktop::PULSE_LAST.addr(),
        );
        right(
            ui,
            edge - step * 4,
            header,
            SOFT,
            desktop::PULSE_THREADS.addr(),
        );
    }
    i = 0;
    while i < rows && first + i < count {
        let row = ui.d + PULSE_ROWS + (first + i) * PULSE_STRIDE;
        let y = start + i * stride;
        if row == selected {
            ui.panel(28, y, ui.w - 56, stride, 9, 0xd8f2ed);
        }
        process(ui, row, y + ((stride - 16) >> 1), extent, columns);
        i = i + 1;
    }
    footer(ui, page, pages, selected, flags);
}
