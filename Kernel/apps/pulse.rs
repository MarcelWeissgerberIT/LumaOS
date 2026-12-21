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
    percentage(ui, tenths)
}

fn percentage(ui: &App, tenths: u64) -> u64 {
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

// Pulse owns page 1 offsets 80..119. Views retain the page number, but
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
            1 => desktop::PULSE_MEMORY.addr(),
            _ => desktop::PULSE_AI_LOAD.addr(),
        };
        ui.panel(x, 118, card, height, 15, INK);
        ui.panel(x + 13, 135, 8, 8, 4, color);
        ui.strong(x + 28, 131, WHITE, title);
        if i == 1 && get(ui.d + PULSE_RAM_TOTAL) == 0 {
            ui.small(
                x + 14,
                118 + (height >> 1),
                SOFT,
                desktop::PULSE_NO_METER.addr(),
            );
            i = i + 1;
            continue;
        }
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

// Quantities stay in bytes in the ABI. Reduce the magnitude before
// multiplying, so even a u64 session counter can be rounded safely.
fn quantity(line: &mut Line, mut bytes: u64, rate: bool) {
    let mut unit = 0u64;
    if bytes < 1024 {
        line.add(bytes);
    } else {
        unit = 1;
        while bytes >= (1 << 20) - 512 {
            bytes = bytes >> 10;
            unit = unit + 1;
        }
        let tenths = (bytes * 10 + 512) >> 10;
        let whole = div(tenths, 10);
        if whole >= 100 {
            line.add((bytes + 512) >> 10);
        } else {
            line.add(whole);
            let digit = tenths - whole * 10;
            if digit != 0 {
                line.text(ptr!(b".\0"));
                line.add(digit);
            }
        }
    }
    line.text(match unit {
        0 => ptr!(b" B\0"),
        1 => ptr!(b" KiB\0"),
        2 => ptr!(b" MiB\0"),
        3 => ptr!(b" GiB\0"),
        4 => ptr!(b" TiB\0"),
        5 => ptr!(b" PiB\0"),
        _ => ptr!(b" EiB\0"),
    });
    if rate {
        line.text(ptr!(b"/s\0"));
    }
}

fn gauge(ui: &App, x: u64, y: u64, width: u64, tenths: u64, color: u64) {
    ui.panel(x, y, width, 7, 3, 0xdce7ed);
    if tenths != 0 {
        let w = div(width * tenths + 999, 1000);
        ui.panel(x, y, w, 7, min(3, w >> 1), color);
    }
}

fn memory(ui: &App, w: u64, h: u64) {
    let total = get(ui.d + PULSE_RAM_TOTAL);
    let used = min(total, get(ui.d + PULSE_RAM_USED));
    let reserved = min(total - used, get(ui.d + PULSE_RAM_RESERVED));
    let tall = h >= 110;
    let top = if tall { 133 } else { 126 };
    ui.panel(24, 118, w, h, 15, INK);
    ui.strong(38, top, WHITE, desktop::PULSE_MEMORY.addr());
    if total == 0 {
        ui.small(38, top + 26, SOFT, desktop::PULSE_NO_METER.addr());
        return;
    }
    let used_pct = div(used * 1000 + (total >> 1), total);
    right(ui, 10 + w, top, 0x4863cf, percentage(ui, used_pct));
    let mut amount = Line::new(ui);
    quantity(&mut amount, used, false);
    amount.text(ptr!(b" / \0"));
    quantity(&mut amount, total, false);
    if h >= 124 && pixels(amount.end()) * 2 + 28 <= w {
        ui.title(38, top + 24, WHITE, amount.end());
    } else {
        ui.strong(38, top + if tall { 26 } else { 21 }, WHITE, amount.end());
    }
    let y = 118 + h - if tall { 47 } else { 33 };
    gauge(ui, 38, y, w - 28, used_pct, 0x4863cf);
    let mut info = Line::new(ui);
    info.text(desktop::PULSE_RESERVED.addr());
    info.text(ptr!(b" \0"));
    quantity(&mut info, reserved, false);
    if w >= 390 {
        info.sep();
        info.text(desktop::PULSE_FREE.addr());
        info.text(ptr!(b" \0"));
        quantity(&mut info, total - used - reserved, false);
    }
    ui.small(38, y + if tall { 18 } else { 13 }, SOFT, info.end());
}

fn accelerator(ui: &App, x: u64, w: u64, h: u64, devices: u64, gpu: bool) {
    let metric = if gpu { 4 } else { 8 };
    let measured = devices & metric != 0;
    let present = measured || devices & (metric << 2) != 0;
    let color = if gpu { 0x008778 } else { 0x904bb8 };
    let at = x + if w < 160 { 10 } else { 14 };
    let y = if h >= 110 { 133 } else { 126 };
    ui.panel(x, 118, w, h, 15, if measured { INK } else { 0xf3f8fa });
    ui.panel(at, y + 4, 8, 8, 4, if present { color } else { 0x93a7b3 });
    ui.strong(
        at + 15,
        y,
        WHITE,
        if gpu { ptr!(b"GPU\0") } else { ptr!(b"NPU\0") },
    );
    if measured {
        let ppm = min(
            1_000_000,
            get(ui.d + if gpu { PULSE_GPU } else { PULSE_NPU }),
        );
        let load = div(ppm + 500, 1000);
        let label = if ppm > 0 && ppm < 1000 {
            ptr!(b"<0.1%\0")
        } else {
            percentage(ui, load)
        };
        if h >= 110 {
            ui.title(at, y + 25, color, label);
        } else {
            ui.strong(at, y + 24, color, label);
        }
        gauge(ui, at, 118 + h - 23, w - 2 * (at - x), load, color);
    } else {
        let status = desktop::PULSE_ABSENT.addr();
        if w >= 166 {
            ui.label(at, y + if h >= 110 { 34 } else { 24 }, WHITE, status);
        } else {
            ui.small(at, y + 29, WHITE, status);
        }
        if w >= 166 && h >= 110 {
            ui.small(
                at,
                y + 61,
                SOFT,
                if present {
                    desktop::PULSE_NO_METER.addr()
                } else if gpu {
                    desktop::PULSE_CPU_RENDER.addr()
                } else {
                    desktop::PULSE_CPU_INFER.addr()
                },
            );
        }
    }
}

fn throughput(ui: &App, i: u64, x: u64, y: u64, w: u64, h: u64, devices: u64) {
    let color = match i {
        0 => 0x008778,
        1 => 0x4863cf,
        2 => 0x904bb8,
        _ => 0xb45b15,
    };
    let online = devices & (1 << (i >> 1)) != 0;
    let ready = get(ui.d + PULSE_POINTS) != 0;
    let tight = h < 90;
    let pad = if tight { 10 } else { 14 };
    let header = y + if tight { 5 } else { 13 };
    let offset = i * 8;
    let mut title = Line::new(ui);
    if i < 2 {
        title.text(desktop::NETWORK.addr());
    } else if w >= 330 {
        title.text(desktop::PULSE_DISK.addr());
    }
    if title.n > 0 {
        title.sep();
    }
    title.text(match i {
        0 if w < 330 => ptr!(b"RX\0"),
        1 if w < 330 => ptr!(b"TX\0"),
        0 => desktop::PULSE_RECEIVE.addr(),
        1 => desktop::PULSE_SEND.addr(),
        2 => desktop::PULSE_READ.addr(),
        _ => desktop::PULSE_WRITE.addr(),
    });
    ui.panel(x, y, w, h, 15, INK);
    ui.panel(
        x + pad,
        header + 4,
        8,
        8,
        4,
        if online { color } else { 0x93a7b3 },
    );
    ui.strong(x + pad + 15, header, WHITE, title.end());
    if !online {
        let state = if i < 2 {
            desktop::OFFLINE.addr()
        } else {
            desktop::PULSE_ABSENT.addr()
        };
        ui.small(
            x + pad + 15,
            header + if tight { 24 } else { h >> 2 },
            SOFT,
            state,
        );
        return;
    }
    if ready {
        let mut rate = Line::field(ui);
        quantity(&mut rate, get(ui.d + PULSE_IO_RATES + offset), true);
        right(ui, x + w - pad, header, color, rate.end());
    } else {
        right(ui, x + w - pad, header, SOFT, ptr!(b"--\0"));
    }
    let top = if tight { 22 } else { 36 };
    let plot = min(160, h - top - if tight { 19 } else { 36 });
    ui.record(
        PULSE_CHART,
        x + 12,
        y + top,
        color,
        (w - 24) | (plot << 16) | ((3 + i) << 32),
    );
    let caption = y + h - if tight { 17 } else { 26 };
    let mut total = Line::new(ui);
    total.text(desktop::PULSE_TOTAL.addr());
    total.text(ptr!(b" \0"));
    quantity(&mut total, get(ui.d + PULSE_IO_TOTALS + offset), false);
    ui.small(x + pad, caption, SOFT, total.end());
    if w >= 330 && ready {
        let mut peak = Line::new(ui);
        peak.text(desktop::PULSE_MAX.addr());
        peak.text(ptr!(b" \0"));
        quantity(&mut peak, get(ui.d + PULSE_IO_PEAKS + offset), true);
        ui.small(x + w - pad - pixels(peak.end()), caption, SOFT, peak.end());
    }
}

fn hardware(ui: &App, h: u64) {
    let devices = get(ui.d + PULSE_DEVICES);
    let chip = (ui.w - 72) >> 2;
    let ram = ui.w - 72 - 2 * chip;
    memory(ui, ram, h);
    accelerator(ui, 36 + ram, chip, h, devices, true);
    accelerator(ui, 48 + ram + chip, chip, h, devices, false);
    let start = 166 + h;
    let w = (ui.w - 60) >> 1;
    let rows = (ui.h - start - 22) >> 1;
    let mut i = 0u64;
    while i < 4 {
        throughput(
            ui,
            i,
            24 + (i & 1) * (w + 12),
            start + (i >> 1) * (rows + 10),
            w,
            rows,
            devices,
        );
        i = i + 1;
    }
}

// This page never selects or controls a process. It displays the kernel
// projection in the same row order as the regular process table.
const TOTALS: u64 = 112;
const MEMORY_BLUE: u64 = 0x3852b3;

fn resource(ui: &App, index: u64) -> u64 {
    ui.d + PULSE_RESOURCES + index * PULSE_RESOURCE_STRIDE
}

fn summary(ui: &App, h: u64, count: u64) {
    let w = div((ui.w - 60) * 3, 5);
    let at = w + 36;
    let mode = get(ui.d + PULSE_OPT_MODE);
    let reason = get(ui.d + PULSE_OPT_REASON);
    let target = get(ui.d + PULSE_OPT_TARGET);
    let accent = match mode {
        1 => PEACH,
        2 => ORANGE,
        _ => SOFT,
    };
    let tint = match mode {
        1 => 0xe1f6ed,
        2 => 0xffefdd,
        _ => LIT,
    };
    let center = 118 + (h >> 1);
    let step = if h >= 110 { 32 } else { 23 };
    let y = center - 8 - step;
    ui.panel(24, 118, w, h, 15, tint);
    // Leave room for accents on the status line below the badge.
    ui.icon(38, y - 4, 19, FLY_ICON);
    ui.strong(66, y, WHITE, desktop::FLY_NAME.addr());
    let mut status = Line::new(ui);
    status.text(desktop::PULSE_ACTIONS.addr());
    status.text(ptr!(b" \0"));
    status.add(get(ui.d + PULSE_OPT_ACTIONS));
    ui.small(
        24 + w - 14 - min(w - 154, pixels(status.end())),
        y + 1,
        SOFT,
        status.end(),
    );

    let state = match mode {
        1 => desktop::PULSE_BALANCED.addr(),
        2 => desktop::PULSE_PRESSURE.addr(),
        _ => desktop::PULSE_OPT_OFF.addr(),
    };
    if h >= 120 && pixels(state) * 2 <= w - 28 {
        ui.title(38, center - 16, accent, state);
    } else {
        ui.strong(38, center - 8, accent, state);
    }
    let mut scope = Line::new(ui);
    if mode == 2 && reason != 0 {
        scope.text(match reason {
            1 => ptr!(b"CPU\0"),
            2 => desktop::PULSE_MEMORY.addr(),
            3 => desktop::NETWORK.addr(),
            _ => desktop::PULSE_DISK.addr(),
        });
        scope.sep();
    }
    scope.text(if mode == 2 && target != 0 {
        name(target)
    } else {
        desktop::PULSE_SYSTEM_WIDE.addr()
    });
    ui.small(38, center + step - 7, SOFT, scope.end());

    // Count private allocations once across *all* pages. Shared images,
    // database arenas and model weights belong to the system total only.
    let mut total = 0u64;
    let mut resident = 0u64;
    let mut i = 0u64;
    while i < count {
        let current = get(resource(ui, i));
        total = total + current;
        if current > 0 {
            resident = resident + 1;
        }
        i = i + 1;
    }
    ui.panel(at, 118, ui.w - 24 - at, h, 15, 0xe7f0ff);
    ui.strong(at + 14, y, WHITE, desktop::PULSE_PRIVATE_RAM.addr());
    let mut amount = Line::new(ui);
    quantity(&mut amount, total, false);
    if h >= 120 {
        ui.title(at + 14, center - 16, MEMORY_BLUE, amount.end());
    } else {
        ui.strong(at + 14, center - 8, MEMORY_BLUE, amount.end());
    }
    let mut roles = Line::new(ui);
    roles.text(desktop::PULSE_PROCESS_COUNT.addr());
    roles.text(ptr!(b" \0"));
    roles.add(resident);
    roles.text(ptr!(b" / \0"));
    roles.add(count);
    ui.small(at + 14, center + step - 7, SOFT, roles.end());
}

fn resource_field(ui: &App, at: u64, column: u64, totals: bool, compact: bool) -> u64 {
    let mut line = Line::field(ui);
    if compact {
        line.text(match column {
            0 => desktop::PULSE_MEMORY.addr(),
            1 => desktop::PULSE_MAX.addr(),
            2 => ptr!(b"RX\0"),
            3 => ptr!(b"TX\0"),
            4 => ptr!(b"R\0"),
            _ => ptr!(b"W\0"),
        });
        line.text(ptr!(b" \0"));
    }
    let rate = column >= 2 && !totals;
    let mask = if column < 4 { 1 } else { 2 };
    if rate && (get(ui.d + PULSE_DEVICES) & mask == 0 || get(ui.d + PULSE_POINTS) == 0) {
        line.text(ptr!(b"--\0"));
    } else {
        let offset = column * 8 + if column >= 2 && totals { 32 } else { 0 };
        quantity(&mut line, get(at + offset), rate);
    }
    line.end()
}

fn resource_title(column: u64) -> u64 {
    match column {
        0 => desktop::PULSE_MEMORY.addr(),
        1 => desktop::PULSE_MAX.addr(),
        2 => ptr!(b"RX\0"),
        3 => ptr!(b"TX\0"),
        4 => desktop::PULSE_READ.addr(),
        _ => desktop::PULSE_WRITE.addr(),
    }
}

// One command for each pair of adjacent values keeps the widest view
// below the process draw budget even with all eight rows and a pager.
fn resources(ui: &App, h: u64, count: u64, first: u64, rows: u64, stride: u64, compact: bool) {
    summary(ui, h, count);
    let totals = get(ui.s + TOTALS) != 0;
    let top = 166 + h;
    let edge = ui.w - 40;
    let step = div(ui.w - 272, 6);
    let start = if compact { top } else { top + 24 };
    let mut i = 0u64;
    if !compact {
        ui.label(40, top + 2, SOFT, desktop::PULSE_NAME.addr());
        while i < 6 {
            right(ui, edge - (5 - i) * step, top + 2, SOFT, resource_title(i));
            i = i + 1;
        }
    }
    ui.panel(24, start, ui.w - 48, rows * stride, 15, INK);
    i = 0;
    while i < rows && first + i < count {
        let index = first + i;
        let row = ui.d + PULSE_ROWS + index * PULSE_STRIDE;
        let id = get(row);
        let at = resource(ui, index);
        let y = start + i * stride;
        if i & 1 != 0 {
            ui.panel(28, y, ui.w - 56, stride, 9, 0xf3f8fa);
        }
        let text_y = y + ((stride - if compact { 36 } else { 16 }) >> 1);
        process_icon(ui, id, text_y, SOFT);
        let mut title = Line::new(ui);
        title.text(name(id));
        title.text(ptr!(b" #\0"));
        title.add(get(row + 80));
        if pixels(title.end()) > 155 {
            ui.small(66, text_y + 1, WHITE, title.end());
        } else {
            ui.label(66, text_y, WHITE, title.end());
        }
        let mut col = 0u64;
        while col < 6 {
            let color = if col == 0 {
                MEMORY_BLUE
            } else if col == 2 {
                MINT
            } else {
                ORANGE
            };
            if compact {
                // In narrow windows each row labels its own two lines.
                // Keep all four I/O measurements visible on the second.
                let mut j = col;
                while j < col + 2 {
                    let text = resource_field(ui, at, j, totals, true);
                    if j < 2 {
                        right(ui, edge - (1 - j) * 136, text_y, color, text);
                    } else {
                        ui.label(40 + (j - 2) * ((ui.w - 80) >> 2), text_y + 20, color, text);
                    }
                    j = j + 1;
                }
            } else {
                let mut pair = Line::new(ui);
                pair.align(90, resource_field(ui, at, col, totals, false));
                pair.align(90 + step, resource_field(ui, at, col + 1, totals, false));
                ui.label(edge - (5 - col) * step - 90, text_y, color, pair.end());
            }
            col = col + 2;
        }
        i = i + 1;
    }
}

fn units(ui: &App, left: u64) {
    let totals = get(ui.s + TOTALS) != 0;
    let y = ui.h - 48;
    let mut mode = 0u64;
    while mode < 2 {
        let x = ui.w - 292 + 136 * mode;
        let active = if totals { mode == 1 } else { mode == 0 };
        ui.control(x, y, 132, 36, 12, if active { PEACH } else { INK });
        ui.center(
            x,
            y + 10,
            132,
            if active { INK } else { WHITE },
            if mode == 1 {
                desktop::PULSE_LIFETIME.addr()
            } else {
                desktop::PULSE_RATES.addr()
            },
        );
        mode = mode + 1;
    }
    let mut legend = Line::new(ui);
    legend.text(desktop::NETWORK.addr());
    legend.text(ptr!(b" RX/TX\0"));
    legend.sep();
    legend.text(desktop::PULSE_DISK.addr());
    legend.text(ptr!(b" R/W\0"));
    if pixels(legend.end()) + left + 10 < ui.w - 292 {
        ui.small(left, y + 12, SOFT, legend.end());
    }
}

fn process_icon(ui: &App, id: u64, y: u64, accent: u64) {
    if (id >= NOTES && id <= LUMA) || id == WEB_PROCESS {
        ui.icon(39, y - 2, 19, if id == WEB_PROCESS { WEB } else { id });
    } else {
        ui.panel(44, y + 3, 9, 9, 4, accent);
    }
}

fn process(ui: &App, index: u64, y: u64, extent: u64, columns: u64) {
    let row = ui.d + PULSE_ROWS + index * PULSE_STRIDE;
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
    process_icon(ui, id, y, accent);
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
    let ram = get(resource(ui, index)) >> 10;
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

fn toolbar(ui: &App, y: u64, view: u64) {
    let mut line = Line::new(ui);
    let restarts = get(ui.d + PULSE_RESTARTS);
    let blocked = get(ui.d + PULSE_BLOCKED);
    let alerts = get(ui.d + PULSE_ALERTS);
    let mut i = 0u64;
    while i < 4 {
        let active = view == i;
        let x = 24 + i * 108;
        let width = if i == 3 { 120 } else { 104 };
        ui.control(x, y, width, 30, 11, if active { PEACH } else { INK });
        ui.center(
            x,
            y + 7,
            width,
            if active { INK } else { WHITE },
            match i {
                0 => desktop::PULSE_HISTORY.addr(),
                1 => desktop::PULSE_DETAILS.addr(),
                2 => desktop::PULSE_DEVICES.addr(),
                _ => desktop::PULSE_RESOURCES.addr(),
            },
        );
        i = i + 1;
    }
    if view == 3 {
        return;
    }
    let details = view == 1;
    let narrow = ui.w < 720;
    if !details {
        if !narrow || (ui.w >= 610 && alerts == 0) {
            line.text(desktop::PULSE_SCALE.addr());
            line.sep();
        }
        line.add(get(ui.d + PULSE_SPAN));
        line.text(ptr!(b" s\0"));
        if alerts > 0 {
            line.sep();
            line.text(desktop::FLY_NAME.addr());
            line.text(ptr!(b" +\0"));
            line.add(alerts);
        }
    } else if restarts > 0 || blocked > 0 {
        if !narrow || blocked == 0 {
            line.text(desktop::PULSE_RESTARTS.addr());
            line.text(ptr!(b" +\0"));
            line.add(restarts);
        }
        if blocked > 0 {
            if line.n > 0 {
                line.sep();
            }
            line.text(desktop::PULSE_BLOCKED.addr());
            line.text(ptr!(b" \0"));
            line.add(blocked);
        }
    } else {
        line.text(desktop::PULSE_CORE.addr());
        if ui.w >= 900 {
            line.sep();
            line.text(desktop::PULSE_FOOT.addr());
        }
    }
    let room = ui.w - 500;
    if pixels(line.end()) > room {
        line.n = 0;
        if details {
            if blocked == 0 {
                return;
            }
            line.text(ptr!(b"! \0"));
            line.add(blocked);
        } else if alerts > 0 {
            line.text(ptr!(b"! \0"));
            line.add(alerts);
        } else {
            line.add(get(ui.d + PULSE_SPAN));
            line.text(ptr!(b" s\0"));
        }
    }
    let caption = line.end();
    let width = min(room, pixels(caption));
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
    if get(ui.s + DETAILS) == 3 {
        units(ui, x);
        return;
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

pub(super) fn open(ui: &App) {
    if ui.b == OPEN_DEVICES || ui.b == OPEN_HISTORY || ui.b == OPEN_RESOURCES {
        set(
            ui.s + DETAILS,
            match ui.b {
                OPEN_DEVICES => 2,
                OPEN_RESOURCES => 3,
                _ => 0,
            },
        );
        set(ui.s + TOTALS, 0);
        set(ui.s + PAGE_AT, 0);
        clear_selection(ui);
    }
}
pub(super) fn show(ui: &App) {
    let capacity = div(PULSE_OPT_MODE - PULSE_RESOURCES, PULSE_RESOURCE_STRIDE);
    let count = min(min(PULSE_LIMIT, capacity), get(ui.d + PULSE_COUNT));
    let reason = get(ui.d + PULSE_REASON);
    let view = get(ui.s + DETAILS);
    let details = view == 1;
    let table = Table::new(ui.h, details);
    let height = table.height;
    let start = table.start();
    let top = start - 25;
    let card = (ui.w - 58) >> 1;
    let right_card = 34 + card;
    let foot = ui.h - 48;
    let compact = view == 3 && ui.w < 860;
    let available = table.available;
    let rows = if compact {
        min(6, div(ui.h - 166 - height - 54, 44))
    } else {
        table.rows
    };
    let pages = if count == 0 {
        1
    } else {
        div(count + rows - 1, rows)
    };
    let page_at = ui.s + PAGE_AT;
    let page = min(get(page_at), pages - 1);
    set(page_at, page);
    let first = page * rows;
    let stride = if compact {
        div(ui.h - 166 - height - 54, rows)
    } else {
        table.stride
    };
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
        let show_devices = ui.key(103) || ui.hit(240, 128 + height, 104, 30);
        let show_resources = ui.key(112) || ui.hit(348, 128 + height, 120, 30);
        if show_details
            || show_devices
            || show_resources
            || ui.key(104)
            || ui.hit(24, 128 + height, 104, 30)
        {
            set(
                ui.s + DETAILS,
                if show_details {
                    1
                } else if show_devices {
                    2
                } else if show_resources {
                    3
                } else {
                    0
                },
            );
            set(page_at, 0);
            cancel(ui);
            return;
        }
        if view == 2 {
            return;
        }
        if reason != 0 && details && (ui.key(13) || ui.hit(right_card, 118, card, height - 56)) {
            ui.request(ACK_PULSE, 0, 0);
        } else if (ui.key(141) || ui.hit(24, foot + 2, 34, 32)) && page > 0 {
            set(page_at, page - 1);
            cancel(ui);
        } else if (ui.key(143) || ui.hit(106, foot + 2, 34, 32)) && page + 1 < pages {
            set(page_at, page + 1);
            cancel(ui);
        } else if view == 3 {
            if ui.key(116) {
                set(ui.s + TOTALS, if get(ui.s + TOTALS) == 0 { 1 } else { 0 });
            } else if ui.hit(ui.w - 292, foot, 132, 36) {
                set(ui.s + TOTALS, 0);
            } else if ui.hit(ui.w - 156, foot, 132, 36) {
                set(ui.s + TOTALS, 1);
            }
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

    toolbar(ui, 128 + height, view);
    if view == 2 {
        hardware(ui, height);
        return;
    }
    if view == 3 {
        resources(ui, height, count, first, rows, stride, compact);
        footer(ui, page, pages, 0, 0);
        return;
    }

    // At most 96 commands: tabs 9, cards and meters 22 (or graphs 18),
    // view switch 9, table 5, rows 40, selection 1 and footer 10.
    if details {
        ai(ui, 24, card, height - 56);
        watcher(ui, right_card, card, height - 56, reason);
        cores(ui, 72 + height);
    } else {
        history(ui, height);
    }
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
    let mut headings = Line::new(ui);
    headings.align(56, ptr!(b"CPU\0"));
    if columns == 6 {
        headings.align(56 + step, desktop::PULSE_THREADS.addr());
        headings.align(56 + 2 * step, desktop::PULSE_LAST.addr());
    }
    ui.label(
        edge - step * (columns - 1) - 56,
        header,
        SOFT,
        headings.end(),
    );
    headings.n = 0;
    headings.align(80, desktop::PULSE_CALLS.addr());
    let last = if columns >= 4 {
        headings.align(80 + step, desktop::PULSE_TIME.addr());
        2 * step
    } else {
        step
    };
    headings.align(80 + last, desktop::PULSE_RAM.addr());
    ui.label(edge - last - 80, header, SOFT, headings.end());
    i = 0;
    while i < rows && first + i < count {
        let row = ui.d + PULSE_ROWS + (first + i) * PULSE_STRIDE;
        let y = start + i * stride;
        if row == selected {
            ui.panel(28, y, ui.w - 56, stride, 9, 0xd8f2ed);
        }
        process(ui, first + i, y + ((stride - 16) >> 1), extent, columns);
        i = i + 1;
    }
    footer(ui, page, pages, selected, flags);
}
