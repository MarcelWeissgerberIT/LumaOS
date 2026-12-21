//! Live System view. Page zero contains counters from EL1. This view
//! never asks the user processes for their names, arguments or data.
use super::*;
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
fn value(ui: &App, x: u64, y: u64, n: u64, elapsed: bool) {
    let mut line = Line::new(ui);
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
    right(ui, x, y, WHITE, line.end());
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
    ui.label(
        185 + (extent >> 3),
        y,
        accent,
        match state {
            1 => desktop::PULSE_ACTIVE.addr(),
            2 => desktop::PULSE_FAILED.addr(),
            3 => desktop::PULSE_DONE.addr(),
            _ => desktop::PULSE_IDLE.addr(),
        },
    );
    let edge = ui.w - 40;
    let step = div(edge - 266 - (extent >> 3), columns);
    value(ui, edge, y, get(row + 24) * 4, false);
    value(ui, edge - step, y, get(row + 16), true);
    value(ui, edge - step * 2, y, get(row + 8), false);
    if columns == 5 {
        value(ui, edge - step * 3, y, get(row + 48), true);
        value(ui, edge - step * 4, y, get(row + 40), false);
    }
}

pub(super) fn show(ui: &App) {
    let count = min(PULSE_LIMIT, get(ui.d + PULSE_COUNT));
    let reason = get(ui.d + PULSE_REASON);
    let height = 56 + min(22, (ui.h - 390) >> 3);
    let top = 118 + height + 10;
    let card = (ui.w - 58) >> 1;
    let right_card = 34 + card;
    let foot = ui.h - 38;
    let available = ui.h - 47 - top - 31;
    let rows = min(8, div(available, 23));
    let pages = if count == 0 {
        1
    } else {
        div(count + rows - 1, rows)
    };
    let page_at = ui.s + 80;
    let page = min(get(page_at), pages - 1);
    set(page_at, page);
    if ui.ev != DRAW {
        if reason != 0 && (ui.key(13) || ui.hit(right_card, 118, card, height)) {
            ui.request(ACK_PULSE, 0, 0);
        } else if (ui.key(141) || ui.hit(ui.w - 156, foot, 34, 28)) && page > 0 {
            set(page_at, page - 1);
        } else if (ui.key(143) || ui.hit(ui.w - 58, foot, 34, 28)) && page + 1 < pages {
            set(page_at, page + 1);
        }
        return;
    }

    // Maximum draw budget of 96 commands. 9 tabs/background, 9 cards,
    // 8 table/header, 8 rows of 8 commands and 6 footer controls.
    ai(ui, 24, card, height);
    watcher(ui, right_card, card, height, reason);
    let extent = ui.w - 560;
    let columns = if ui.w >= 852 { 5 } else { 3 };
    let edge = ui.w - 40;
    let step = div(edge - 266 - (extent >> 3), columns);
    let header = top + 2;
    ui.panel(24, top + 23, ui.w - 48, available + 8, 15, INK);
    ui.label(40, header, SOFT, desktop::PULSE_NAME.addr());
    ui.label(
        185 + (extent >> 3),
        header,
        SOFT,
        desktop::PULSE_STATE.addr(),
    );
    right(ui, edge, header, SOFT, desktop::PULSE_RAM.addr());
    right(ui, edge - step, header, SOFT, desktop::PULSE_TIME.addr());
    right(
        ui,
        edge - step * 2,
        header,
        SOFT,
        desktop::PULSE_CALLS.addr(),
    );
    if columns == 5 {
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
    let stride = div(available, rows);
    let first = page * rows;
    let mut i = 0u64;
    while i < rows && first + i < count {
        let row = ui.d + PULSE_ROWS + (first + i) * PULSE_STRIDE;
        let y = top + 27 + i * stride + ((stride - 16) >> 1);
        process(ui, row, y, extent, columns);
        i = i + 1;
    }

    ui.small(28, foot + 7, SOFT, desktop::PULSE_FOOT.addr());
    if pages > 1 {
        let mut counter = Line::new(ui);
        counter.add(page + 1);
        counter.text(ptr!(b" / \0"));
        counter.add(pages);
        ui.center(ui.w - 122, foot + 7, 64, WHITE, counter.end());
        ui.control(
            ui.w - 156,
            foot,
            34,
            28,
            10,
            if page > 0 { INK } else { LIT },
        );
        ui.center(
            ui.w - 156,
            foot + 7,
            34,
            if page > 0 { PEACH } else { SOFT },
            ptr!(b"<\0"),
        );
        ui.control(
            ui.w - 58,
            foot,
            34,
            28,
            10,
            if page + 1 < pages { INK } else { LIT },
        );
        ui.center(
            ui.w - 58,
            foot + 7,
            34,
            if page + 1 < pages { PEACH } else { SOFT },
            ptr!(b">\0"),
        );
    }
}
