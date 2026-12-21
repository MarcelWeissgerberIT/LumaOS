//! LumaFLY is a view in the Luma process, not another privileged service.
//! The kernel publishes a bounded summary for this app. A click forms the
//! same explicit request as the console. No fact value is ever executed.
use super::*;
#[path = "script_studio.rs"]
mod studio;

const SUMMARY: u64 = 512;
const TASKS: u64 = 576;
const FACTS: u64 = 1600;
const RECORD: u64 = 128;
const LEARNING: u64 = 3648;
const LEARNED_FACTS: u64 = 3656;
const LEARNED_TASKS: u64 = 3664;
const FLOW_RUNS: u64 = 3672;
const FLOW_GOALS: u64 = 3736;
const FLOW_OPTIONS: u64 = 3800;

// UI state on page 1. Its first 56 bytes belong to the chat editor.
const VIEW: u64 = 64;
const PAGE: u64 = 72;
const SLOT: u64 = 80;
const FIELD: u64 = 88;
const TIMER: u64 = 96;
const TAB: u64 = 104;
const CONFIRM: u64 = 112;
const LENGTH: u64 = 120;
const FORM_GOAL: u64 = 136;
const EXTRAS: u64 = 144;
const RECEIPT_SIZE: u64 = 152;
const CONTENT: u64 = 160;
const OPTION: u64 = 240;
const CHAT: u64 = 320;
const PROMPT: u64 = 384;
const ANSWER: u64 = 512;
const BUFFER: u64 = 768;

const AGENDA: u64 = 1;
const MEMORY: u64 = 2;
const TASK: u64 = 3;
const FACT: u64 = 4;
const ONCE: u64 = 5;
const REPEAT: u64 = 6;
const BACKUP: u64 = 7;
const REMEMBER: u64 = 8;
const RECEIPT: u64 = 9;
const DISABLE: u64 = 10;
const STOP_LEARNING: u64 = 11;
const START_LEARNING: u64 = 12;
const FLOW: u64 = 13;
const PREVIEW: u64 = 14;

const START: u64 = 1;
const REVIEW: u64 = 2;
const HANDOFF: u64 = 3;
const WEB_PAGE: u64 = 8;
const COPY_PROJECT: u64 = 16;
const REMIND: u64 = 32;
const IF_OPEN: u64 = 64;

const GOLD: u64 = 0x924811;
const WARM: u64 = 0xfff1de;
const DANGER: u64 = 0xa53c2b;

fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        put(dst + i, byte(src + i));
        i = i + 1;
    }
}
fn clear(p: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set(p + i, 0);
        i = i + 8;
    }
}
fn enter(ui: &App) {
    copy(ui.s + CHAT, ui.s, 56);
    copy(ui.s + PROMPT, ui.d + 8192, 128);
    copy(ui.s + ANSWER, ui.d + 16384, 256);
    set(ui.d + MODAL, 1);
    tab(ui, AGENDA);
}
fn leave(ui: &App) {
    copy(ui.s, ui.s + CHAT, 56);
    copy(ui.d + 8192, ui.s + PROMPT, 128);
    copy(ui.d + 16384, ui.s + ANSWER, 256);
    set(ui.d + UNSAVED, get(ui.s + 16));
    set(ui.d + MODAL, 0);
    clear(ui.s + VIEW, 1024 - VIEW);
}
fn tab(ui: &App, which: u64) {
    if get(ui.s + TAB) != which {
        set(ui.s + PAGE, 0);
    }
    set(ui.s + TAB, which);
    set(ui.s + VIEW, which);
    set(ui.s + CONFIRM, 0);
    clear(ui.s + LENGTH, 264 - LENGTH);
}
fn back(ui: &App) {
    if get(ui.s + VIEW) == PREVIEW {
        set(ui.s + VIEW, FLOW);
    } else if get(ui.s + VIEW) == get(ui.s + TAB) {
        leave(ui);
    } else {
        tab(ui, get(ui.s + TAB));
    }
}

// One scratch area, shared by formatting and explicit requests, never by
// the editable fields. Only the current request bytes pass to GENERATE.
struct Buffer {
    p: u64,
    n: u64,
}
impl Buffer {
    fn new(ui: &App) -> Self {
        Self {
            p: ui.s + BUFFER,
            n: 0,
        }
    }
    fn push(&mut self, c: u64) {
        if self.n < 192 {
            put(self.p + self.n, c);
            self.n = self.n + 1;
        }
    }
    fn bytes(&mut self, p: u64, n: u64) {
        let mut i = 0u64;
        while i < n {
            self.push(byte(p + i));
            i = i + 1;
        }
    }
    fn word(&mut self, p: u64) {
        self.bytes(p, string(p));
    }
    fn num(&mut self, n: u64) {
        let q = div(n, 10);
        if q > 0 {
            self.num(q);
        }
        self.push(48 + n - 10 * q);
    }
    fn pair(&mut self, n: u64) {
        if n < 10 {
            self.push(48);
        }
        self.num(n);
    }
    fn duration(&mut self, sec: u64) {
        if sec < 60 {
            self.num(sec);
            self.push(115);
            return;
        }
        let minutes = div(sec + 59, 60);
        let days = div(minutes, 1440);
        let hours = div(minutes - days * 1440, 60);
        let rest = minutes - days * 1440 - hours * 60;
        if days > 0 {
            self.num(days);
            self.push(100);
        }
        if hours > 0 {
            if days > 0 {
                self.push(32);
            }
            self.num(hours);
            self.push(104);
        }
        if rest > 0 {
            if days + hours > 0 {
                self.push(32);
            }
            self.num(rest);
            self.push(109);
        }
    }
    fn separator(&mut self) {
        self.word(ptr!(b"   \xc2\xb7   \0"));
    }
    fn send(&self, ui: &App) {
        if self.n > 0 && self.n <= 128 {
            copy(ui.d + 8192, self.p, self.n);
            ui.request(GENERATE, 0, self.n);
        }
    }
}
fn info(ui: &App, address: u64) -> Buffer {
    let mut meta = Buffer::new(ui);
    let status = get(address);
    let repeat = get(address + 16);
    let clock = get(address + 112);
    if get(address + 24) == 2 {
        meta.word(desktop::FLY_COPY.addr());
        meta.separator();
    }
    if status == 1 {
        meta.word(desktop::FLY_IN.addr());
        meta.duration(get(address + 8));
    } else {
        meta.word(match status {
            2 => desktop::FLY_DUE.addr(),
            3 => desktop::FLY_PAUSED.addr(),
            4 => desktop::FLY_COMPLETE.addr(),
            _ if get(address + 24) == 3 => desktop::FLOW_FAILED.addr(),
            _ => desktop::FLY_FAILED.addr(),
        });
    }
    meta.separator();
    if clock == 1 || clock == 2 {
        meta.word(if clock == 1 {
            desktop::FLY_TIME_DAILY.addr()
        } else {
            desktop::FLY_WEEKDAYS.addr()
        });
        meta.push(32);
        let minutes = div(get(address + 120), 60);
        let h = div(minutes, 60);
        meta.pair(h);
        meta.push(58);
        meta.pair(minutes - h * 60);
    } else if repeat == 86_400 {
        meta.word(desktop::FLY_TIME_DAILY.addr());
    } else if repeat > 0 {
        meta.word(desktop::FLY_EVERY.addr());
        meta.duration(repeat);
    } else {
        meta.word(desktop::FLY_ONCE.addr());
    }
    meta
}
fn caption(ui: &App, x: u64, y: u64, width: u64, p: u64, n: u64, color: u64) {
    let mut used = 0u64;
    let mut i = 0u64;
    while i < n {
        let c = utf8::decode(p + i, n - i);
        let next = used + widths::advance(c.code);
        if next + 16 > width {
            ui.label(x + used, y, color, ptr!(b"...\0"));
            break;
        }
        used = next;
        i = i + c.len;
    }
    ui.words(CAPTION, x, y, color, p, i, 0);
}
fn pill(ui: &App, x: u64, y: u64, w: u64, label: u64, selected: bool) {
    ui.control(x, y, w, 36, 12, if selected { PEACH } else { INK });
    ui.center(x, y + 11, w, if selected { INK } else { PEACH }, label);
}
fn header(ui: &App, tab: u64) {
    let room = ui.w >= 590;
    if get(ui.d + FLY_PULSE) != 0 {
        ui.control(24, 67, 151, 36, 12, WARM);
        ui.center(24, 78, 151, GOLD, desktop::PULSE_TAB.addr());
    } else {
        if room {
            ui.icon(24, 65, 40, FLY_ICON);
        }
        ui.title(
            if room { 76 } else { 26 },
            74,
            WHITE,
            desktop::FLY_NAME.addr(),
        );
    }
    ui.panel(ui.w - 377, 63, 246, 44, 16, 0xd3e4e6);
    pill(
        ui,
        ui.w - 373,
        67,
        117,
        desktop::FLY_TASKS.addr(),
        tab == AGENDA,
    );
    pill(
        ui,
        ui.w - 252,
        67,
        117,
        desktop::FLY_MEMORY.addr(),
        tab == MEMORY,
    );
    pill(ui, ui.w - 119, 67, 95, desktop::FLY_CHAT.addr(), false);
}
fn placeholder(ui: &App, memory: bool, available: bool) {
    let y = (ui.h >> 1) - 9;
    ui.panel(24, 163, ui.w - 48, ui.h - 253, 18, 0xf6fbfb);
    ui.icon((ui.w >> 1) - 26, y - 28, 52, FLY_ICON);
    ui.center(
        30,
        y + 49,
        ui.w - 60,
        WHITE,
        if !available {
            desktop::FLY_LOCKED.addr()
        } else if memory {
            desktop::FLY_EMPTY_MEMORY.addr()
        } else {
            desktop::FLY_EMPTY.addr()
        },
    );
    if available {
        ui.center(
            30,
            y + 80,
            ui.w - 60,
            SOFT,
            if memory {
                desktop::FLY_LOCAL.addr()
            } else {
                desktop::FLY_START.addr()
            },
        );
    }
}
// A badge describes how the record was created, regardless of whether
// learning is still on. The bit index is the persisted slot, not the row.
fn learned(ui: &App, memory: bool, slot: u64) -> bool {
    let source = if memory { LEARNED_FACTS } else { LEARNED_TASKS };
    get(ui.d + source) & (1u64 << slot) != 0
}
fn key_is(p: u64, name: u64) -> bool {
    let n = string(name);
    if get(p) != n {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if byte(p + 16 + i) != byte(name + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn fact_title(ui: &App, p: u64, slot: u64, x: u64, y: u64, color: u64) {
    if learned(ui, true, slot) {
        let label = if key_is(p, ptr!(b"editor\0")) {
            desktop::FLY_KEY_EDITOR.addr()
        } else if key_is(p, ptr!(b"language\0")) {
            desktop::FLY_KEY_LANGUAGE.addr()
        } else if key_is(p, ptr!(b"drink\0")) {
            desktop::FLY_KEY_DRINK.addr()
        } else if key_is(p, ptr!(b"start\0")) {
            desktop::FLY_KEY_START.addr()
        } else {
            0
        };
        if label != 0 {
            ui.strong(x, y, color, label);
            return;
        }
    }
    ui.words(STRONG, x, y, color, p + 16, min(get(p), 16), 0);
}
fn badge(ui: &App, x: u64, y: u64) {
    ui.panel(x, y, 120, 26, 12, 0xe4f3f0);
    ui.center(x, y + 6, 120, PEACH, desktop::FLY_LEARNED.addr());
}
fn setting(ui: &App, x: u64, y: u64, w: u64, label: u64, on: bool) {
    ui.control(x, y, w, 40, 12, INK);
    ui.label(x + 11, y + 13, WHITE, label);
    let status = x + w - 52;
    ui.panel(status, y + 5, 46, 30, 13, if on { 0xd4f2e7 } else { LIT });
    ui.center(
        status,
        y + 13,
        46,
        if on { PEACH } else { SOFT },
        if on {
            desktop::FLY_ON.addr()
        } else {
            desktop::FLY_OFF.addr()
        },
    );
}

// The slot number is stable across pauses, while list positions compact
// around empty slots. Keep the order stable when a live reminder comes due.
fn list(ui: &App, memory: bool) {
    let drawing = ui.ev == DRAW;
    let summary = ui.d + SUMMARY;
    let base = ui.d + if memory { FACTS } else { TASKS };
    let count = if memory { 16u64 } else { 8u64 };
    let mut total = 0u64;
    let mut i = 0u64;
    while i < count {
        if get(base + i * RECORD) > 0 {
            total = total + 1;
        }
        i = i + 1;
    }
    let last = if total == 0 { 0u64 } else { div(total - 1, 3) };
    let page = min(get(ui.s + PAGE), last);
    if !memory {
        let x = ui.w - if last > 0 { 304 } else { 174 };
        if ui.hit(x - 138, 119, 130, 32) || ui.key(115) {
            studio::open(ui);
            return;
        }
        if ui.hit(x, 119, 150, 32) {
            form(ui, FLOW);
            return;
        }
        if drawing {
            ui.control(x - 138, 119, 130, 32, 12, INK);
            ui.center(x - 138, 128, 130, PEACH, desktop::SCRIPT_NAME.addr());
            ui.control(x, 119, 150, 32, 12, INK);
            ui.center(x, 128, 150, PEACH, desktop::FLOW_NEW.addr());
        }
    }
    if page > 0 && (ui.hit(ui.w - 144, 119, 38, 32) || ui.key(140)) {
        set(ui.s + PAGE, page - 1);
        return;
    }
    if page < last && (ui.hit(ui.w - 62, 119, 38, 32) || ui.key(142)) {
        set(ui.s + PAGE, page + 1);
        return;
    }
    if drawing {
        let mut text = Buffer::new(ui);
        let name = min(get(summary + 32), 15);
        if memory && name > 0 {
            text.word(desktop::FLY_PROJECT.addr());
            text.separator();
            text.bytes(summary + 40, name);
        } else {
            text.word(if memory {
                desktop::FLY_NOTES.addr()
            } else {
                desktop::FLY_AGENDA.addr()
            });
            text.separator();
            text.num(total);
        }
        if !memory && last > 0 {
            caption(ui, 27, 129, ui.w - 473, text.p, text.n, WHITE);
        } else {
            ui.words(STRONG, 27, 129, WHITE, text.p, text.n, 0);
        }
        if last > 0 {
            if page > 0 {
                ui.control(ui.w - 144, 119, 38, 32, 10, INK);
                ui.center(ui.w - 144, 128, 38, PEACH, ptr!(b"<\0"));
            }
            ui.num(ui.w - 90, 129, SOFT, page + 1);
            if page < last {
                ui.control(ui.w - 62, 119, 38, 32, 10, INK);
                ui.center(ui.w - 62, 128, 38, PEACH, ptr!(b">\0"));
            }
        }
        if total == 0 {
            placeholder(ui, memory, true);
        }
    }
    let pitch = div(ui.h - 241, 3);
    let mut index = 0u64;
    i = 0;
    while i < count {
        let p = base + i * RECORD;
        let status = get(p);
        if status > 0 {
            if index >= page * 3 && index < page * 3 + 3 {
                let y = 161 + (index - page * 3) * pitch;
                if ui.hit(24, y, ui.w - 48, pitch - 8) {
                    set(ui.s + SLOT, i);
                    set(ui.s + VIEW, if memory { FACT } else { TASK });
                    return;
                }
                if drawing {
                    let urgent = !memory && (status == 2 || status == 5);
                    let tint = if urgent { GOLD } else { PEACH };
                    ui.control(
                        24,
                        y,
                        ui.w - 48,
                        pitch - 8,
                        16,
                        if urgent { WARM } else { INK },
                    );
                    let cy = y + ((pitch - 8) >> 1);
                    ui.icon(
                        42,
                        cy - 17,
                        34,
                        if memory || get(p + 24) == 3 {
                            FLY_ICON
                        } else if get(p + 24) == 2 {
                            FILES
                        } else {
                            NOTES
                        },
                    );
                    ui.label(ui.w - 56, cy - 7, tint, desktop::QUICK_START_ARROW.addr());
                    let inferred = learned(ui, memory, i);
                    if inferred {
                        badge(ui, ui.w - 192, cy - 27);
                    }
                    if memory {
                        fact_title(ui, p, i, 91, cy - 21, WHITE);
                        caption(
                            ui,
                            91,
                            cy + 6,
                            ui.w - 162,
                            p + 32,
                            min(get(p + 8), 80),
                            SOFT,
                        );
                    } else {
                        if get(p + 24) == 3 {
                            flow_title(ui, p, i, 91, cy - 21);
                        } else {
                            caption(
                                ui,
                                91,
                                cy - 21,
                                if inferred { ui.w - 292 } else { ui.w - 162 },
                                p + 40,
                                min(get(p + 32), 72),
                                WHITE,
                            );
                        }
                        let meta = info(ui, p);
                        ui.words(SMALL, 91, cy + 7, tint, meta.p, meta.n, 0);
                    }
                }
            }
            index = index + 1;
        }
        i = i + 1;
    }
    let foot = ui.h - 64;
    if memory {
        let auto = get(summary + 56) != 0;
        let learn = get(ui.d + LEARNING) == 1;
        let w = div(ui.w - 204, 2);
        if ui.hit(24, foot, w, 40) {
            if auto {
                set(ui.s + VIEW, DISABLE);
            } else {
                let mut command = Buffer::new(ui);
                command.word(ptr!(b"fly auto on\0"));
                command.send(ui);
            }
        } else if ui.hit(34 + w, foot, w, 40) {
            set(
                ui.s + VIEW,
                if learn { STOP_LEARNING } else { START_LEARNING },
            );
        } else if ui.hit(ui.w - 160, foot, 136, 40) {
            form(ui, REMEMBER);
        } else if drawing {
            setting(ui, 24, foot, w, desktop::FLY_AUTO.addr(), auto);
            setting(ui, 34 + w, foot, w, desktop::FLY_LEARN.addr(), learn);
            ui.button(ui.w - 160, foot, 136, desktop::FLY_ADD.addr(), true);
        }
    } else {
        let w = div(ui.w - 68, 3);
        i = 0;
        while i < 3 {
            let x = 24 + i * (w + 10);
            if ui.hit(x, foot, w, 40) {
                form(ui, ONCE + i);
                return;
            }
            if drawing {
                ui.button(
                    x,
                    foot,
                    w,
                    match i {
                        0 => desktop::FLY_NEW.addr(),
                        1 => desktop::FLY_REPEAT.addr(),
                        _ => desktop::FLY_BACKUP.addr(),
                    },
                    i == 0,
                );
            }
            i = i + 1;
        }
    }
}
fn execute(ui: &App, verb: u64, id: u64) {
    let mut command = Buffer::new(ui);
    command.word(verb);
    command.num(id + 1);
    command.send(ui);
}
fn detail(ui: &App, memory: bool) {
    let slot = get(ui.s + SLOT);
    let p = ui.d + if memory { FACTS } else { TASKS } + slot * RECORD;
    let status = get(p);
    if status == 0 {
        back(ui);
        return;
    }
    let foot = ui.h - 64;
    let x = ui.w - 163;
    let confirm = get(ui.s + CONFIRM) != 0;
    let pause = !memory && status != 4;
    let resume = status == 3 || status == 5;
    let finish = !memory && (status == 1 || status == 2);
    let backup = !memory && get(p + 24) == 2;
    let flow = !memory && get(p + 24) == 3;
    let open = flow && get(ui.d + FLOW_RUNS + 8 * slot) > 0;
    if ui.hit(24, foot, 116, 40) {
        back(ui);
    } else if open && ui.hit(ui.w - 226, foot - 83, 182, 40) {
        execute(ui, ptr!(b"fly open \0"), slot);
    } else if ui.hit(x, foot, 139, 40) {
        if confirm {
            execute(
                ui,
                if memory {
                    ptr!(b"fly forget #\0")
                } else {
                    ptr!(b"fly cancel \0")
                },
                slot,
            );
        } else {
            set(ui.s + CONFIRM, 1);
        }
    } else if pause && ui.hit(x - 121, foot, 113, 40) {
        execute(
            ui,
            if !resume {
                ptr!(b"fly pause \0")
            } else {
                ptr!(b"fly resume \0")
            },
            slot,
        );
    } else if finish && ui.hit(x - 242, foot, 113, 40) {
        execute(
            ui,
            if backup || flow {
                ptr!(b"fly run \0")
            } else {
                ptr!(b"fly done \0")
            },
            slot,
        );
    } else if ui.ev == DRAW {
        ui.panel(24, 130, ui.w - 48, ui.h - 218, 19, INK);
        ui.icon(
            44,
            154,
            42,
            if memory || flow {
                FLY_ICON
            } else if backup {
                FILES
            } else {
                NOTES
            },
        );
        if memory {
            fact_title(ui, p, slot, 102, 168, PEACH);
            ui.wrap(44, 227, p + 32, min(get(p + 8), 80), 4);
            ui.small(44, foot - 71, SOFT, desktop::FLY_LOCAL.addr());
        } else {
            let meta = info(ui, p);
            ui.words(STRONG, 102, 168, PEACH, meta.p, meta.n, 0);
            if flow {
                let flags = get(ui.d + FLOW_OPTIONS + 8 * slot);
                flow_title(ui, p, slot, 44, 221);
                route(ui, 260, flags);
                let mut summary = Buffer::new(ui);
                if flags & COPY_PROJECT != 0 {
                    summary.word(desktop::FLY_COPY.addr());
                    summary.separator();
                }
                if flags & REMIND != 0 {
                    summary.word(if flags & IF_OPEN != 0 {
                        desktop::FLOW_IF_OPEN.addr()
                    } else {
                        desktop::FLOW_REMINDER.addr()
                    });
                    summary.separator();
                }
                summary.word(desktop::FLOW_RUN_LABEL.addr());
                summary.push(32);
                summary.num(get(ui.d + FLOW_RUNS + 8 * slot));
                ui.words(SMALL, 44, 315, SOFT, summary.p, summary.n, 0);
                if open {
                    ui.button(ui.w - 226, foot - 83, 182, desktop::FLOW_OPEN.addr(), true);
                }
            } else {
                ui.wrap(44, 227, p + 40, min(get(p + 32), 72), 4);
            }
            if backup {
                ui.small(44, foot - 71, SOFT, desktop::FLY_MAX.addr());
            }
        }
        if learned(ui, memory, slot) {
            badge(ui, 44, foot - 119);
        }
        ui.button(24, foot, 116, desktop::FLY_BACK.addr(), false);
        if pause {
            ui.button(
                x - 121,
                foot,
                113,
                if !resume {
                    desktop::FLY_PAUSE.addr()
                } else {
                    desktop::FLY_RESUME.addr()
                },
                resume,
            );
        }
        if finish {
            let label = if backup || flow {
                desktop::FLY_RUN.addr()
            } else if status == 1 && get(p + 16) > 0 {
                desktop::FLY_SKIP.addr()
            } else {
                desktop::FLY_DONE.addr()
            };
            ui.button(x - 242, foot, 113, label, true);
        }
        ui.control(
            x,
            foot,
            139,
            40,
            12,
            if confirm { DANGER } else { 0xffe6df },
        );
        ui.center(
            x,
            foot + 13,
            139,
            if confirm { INK } else { DANGER },
            if confirm {
                desktop::FLY_CONFIRM.addr()
            } else if memory {
                desktop::FLY_FORGET.addr()
            } else {
                desktop::FLY_REMOVE.addr()
            },
        );
    }
}

// Both input fields share the Luma editor. Keep each field's data and
// length separate so clicks never reinterpret a task label as an interval.
fn focus(ui: &App, field: u64) {
    set(ui.s + FIELD, field);
    let n = get(ui.s + LENGTH + field * 8);
    set(ui.s, n);
    set(ui.s + 8, n);
    set(ui.s + 16, 0);
    set(ui.s + 24, 0);
}
fn option(ui: &App, timer: u64, value: u64) {
    set(ui.s + TIMER, timer);
    let n = string(value);
    copy(ui.s + OPTION, value, n);
    set(ui.s + LENGTH + 8, n);
    focus(ui, 0);
}
fn form(ui: &App, view: u64) {
    clear(ui.s + LENGTH, 264 - LENGTH);
    set(ui.s + VIEW, view);
    if view == FLOW {
        let n = min(get(ui.d + SUMMARY + 32), 15);
        copy(ui.s + CONTENT, ui.d + SUMMARY + 40, n);
        set(ui.s + LENGTH, n);
        set(ui.s + FORM_GOAL, if n > 0 { REVIEW } else { START });
        option(ui, 0, ptr!(b"09:00\0"));
    } else if view == REMEMBER {
        focus(ui, 1);
    } else {
        option(
            ui,
            0,
            if view == ONCE {
                ptr!(b"10m\0")
            } else {
                ptr!(b"1d\0")
            },
        );
    }
}
fn limit(ui: &App, view: u64, field: u64) -> u64 {
    if field == 0 {
        if view == REMEMBER {
            80
        } else {
            72
        }
    } else if view == REMEMBER {
        16
    } else if get(ui.s + TIMER) != 0 {
        5 // hh:mm
    } else {
        7 // six digits and a unit, e.g. 525600m
    }
}
// The command parser takes one token followed by the remaining text.
// Retain invalid spaces in the editor for correction, never silently join
// words or turn a blank backup path into a request for the active project.
fn valid_field(ui: &App, view: u64, field: u64) -> bool {
    let n = get(ui.s + LENGTH + field * 8);
    if n == 0 || n > limit(ui, view, field) {
        return false;
    }
    let p = ui.s + if field == 1 { OPTION } else { CONTENT };
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        if c < 32 || c > 126 || (c == 32 && (field == 1 || i == 0 || i + 1 == n)) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn submit(ui: &App, view: u64) {
    if !valid_field(ui, view, 1) {
        focus(ui, 1);
        return;
    }
    if !valid_field(ui, view, 0) {
        focus(ui, 0);
        return;
    }
    // At most 13 + 16 + 1 + 80 = 110 bytes in the 128-byte prompt.
    let n = get(ui.s + LENGTH);
    let m = get(ui.s + LENGTH + 8);
    let timer = get(ui.s + TIMER);
    let mut cmd = Buffer::new(ui);
    cmd.word(if view == REMEMBER {
        ptr!(b"fly remember \0")
    } else if view == ONCE {
        ptr!(b"fly in \0")
    } else if view == BACKUP {
        ptr!(b"fly backup \0")
    } else if timer == 1 {
        ptr!(b"fly daily \0")
    } else if timer == 2 {
        ptr!(b"fly weekdays \0")
    } else {
        ptr!(b"fly every \0")
    });
    cmd.bytes(ui.s + OPTION, m);
    cmd.push(32);
    cmd.bytes(ui.s + CONTENT, n);
    cmd.send(ui);
}
fn edit(ui: &App, view: u64) {
    let foot = ui.h - 64;
    let field = get(ui.s + FIELD);
    let memory = view == REMEMBER;
    let backup = view == BACKUP;
    let mut e = Editor::new(ui, limit(ui, view, field));
    e.data = ui.s + if field == 1 { OPTION } else { CONTENT };
    let top = if memory { 276u64 } else { 169 };
    let aux = if memory { 169u64 } else { 309 };
    let width = if memory { ui.w - 48 } else { 112 };
    let drawing = ui.ev == DRAW;
    let timer = get(ui.s + TIMER);
    if ui.hit(24, foot, 130, 40) {
        back(ui);
        return;
    }
    if ui.hit(ui.w - 198, foot, 174, 40) || ui.key(13) {
        submit(ui, view);
        return;
    }
    if ui.hit(24, top, ui.w - 48, 91) || ui.hit(24, aux, width, 50) {
        let target = if ui.b >= top && ui.b < top + 91 {
            0u64
        } else {
            1
        };
        if target != field {
            focus(ui, target);
            return;
        }
        let y = if target == 1 { aux + 18 } else { top + 14 };
        e.click(
            if ui.a > 36 { ui.a - 36 } else { 0 },
            if ui.b > y { ui.b - y } else { 0 },
            if target == 1 { 1 } else { 3 },
        );
    } else if ui.ev == KEY {
        if e.edit(ui.a) {
            set(ui.s + LENGTH + field * 8, e.len);
        }
    }
    if !memory {
        let count = if view == REPEAT { 5u64 } else { 4 };
        let narrow = if view == REPEAT {
            div(ui.w - 161, 7)
        } else {
            div(ui.w - 161, 4)
        };
        let mut i = 0u64;
        while i < count {
            let w = if view == REPEAT && i >= 3 {
                2 * narrow - 7
            } else {
                narrow - 7
            };
            let x = 144 + narrow * if i == 4 { 5 } else { i };
            let name = if view == REPEAT {
                match i {
                    0 => ptr!(b"1h\0"),
                    1 => ptr!(b"1d\0"),
                    2 => ptr!(b"7d\0"),
                    3 => desktop::FLY_TIME_DAILY.addr(),
                    _ => desktop::FLY_WEEKDAYS.addr(),
                }
            } else {
                match i {
                    0 => ptr!(b"10m\0"),
                    1 => ptr!(b"1h\0"),
                    2 => ptr!(b"1d\0"),
                    _ => ptr!(b"7d\0"),
                }
            };
            let kind = if view == REPEAT && i >= 3 { i - 2 } else { 0 };
            if ui.hit(x, aux + 7, w, 36) {
                if kind > 0 {
                    option(ui, kind, ptr!(b"09:00\0"));
                } else {
                    option(ui, 0, name);
                }
                return;
            }
            if drawing {
                let mut selected = kind == timer;
                if kind == 0 {
                    selected = selected && string(name) == get(ui.s + LENGTH + 8);
                    let mut j = 0u64;
                    while selected && j < string(name) {
                        selected = byte(name + j) == byte(ui.s + OPTION + j);
                        j = j + 1;
                    }
                }
                pill(ui, x, aux + 7, w, name, selected);
            }
            i = i + 1;
        }
    }
    if drawing {
        let invalid_option = get(ui.s + LENGTH + 8) > 0 && !valid_field(ui, view, 1);
        ui.strong(
            26,
            top - 29,
            WHITE,
            if memory {
                desktop::FLY_VALUE.addr()
            } else if backup {
                desktop::FLY_PATH.addr()
            } else {
                desktop::FLY_LABEL.addr()
            },
        );
        ui.strong(
            26,
            aux - 29,
            if invalid_option { DANGER } else { WHITE },
            if memory {
                desktop::FLY_KEY.addr()
            } else if timer != 0 {
                desktop::FLY_TIME_AT.addr()
            } else if view == ONCE {
                desktop::FLY_WHEN.addr()
            } else {
                desktop::FLY_HOW_OFTEN.addr()
            },
        );
        let mut i = 0u64;
        while i < 2 {
            let y = if i == 0 { top } else { aux };
            let h = if i == 0 { 91 } else { 50 };
            let w = if i == 0 { ui.w - 48 } else { width };
            let baseline = if i == 0 { y + 14 } else { y + 18 };
            let len = get(ui.s + LENGTH + i * 8);
            ui.panel(
                23,
                y - 1,
                w + 2,
                h + 2,
                15,
                if len > 0 && !valid_field(ui, view, i) {
                    DANGER
                } else if field == i {
                    MINT
                } else {
                    LINE
                },
            );
            ui.control(24, y, w, h, 14, INK);
            if len == 0 {
                ui.label(
                    42,
                    baseline,
                    SOFT,
                    if memory && i == 1 {
                        desktop::FLY_KEY_HINT.addr()
                    } else if memory {
                        desktop::FLY_VALUE_HINT.addr()
                    } else if i == 1 {
                        ptr!(b"...\0")
                    } else if backup {
                        desktop::FLY_PATH_HINT.addr()
                    } else {
                        desktop::FLY_LABEL_HINT.addr()
                    },
                );
            }
            if field == i {
                e.paint(ui, 36, baseline, if i == 0 { 3 } else { 1 });
            } else if i == 0 {
                ui.wrap(36, baseline, ui.s + CONTENT, len, 3);
            } else {
                ui.words(CAPTION, 36, baseline, WHITE, ui.s + OPTION, len, 0);
            }
            i = i + 1;
        }
        if memory && invalid_option {
            ui.small(27, 398, DANGER, desktop::FLY_KEY_HINT.addr());
        } else if memory {
            ui.small(27, 398, SOFT, desktop::FLY_LOCAL.addr());
        } else {
            if timer == 0 {
                ui.small(27, 380, SOFT, desktop::FLY_TIME_HINT.addr());
            }
            if backup {
                ui.small(27, 410, SOFT, desktop::FLY_MAX.addr());
            }
        }
        ui.button(24, foot, 130, desktop::FLY_BACK.addr(), false);
        ui.button(
            ui.w - 198,
            foot,
            174,
            desktop::FLY_SAVE.addr(),
            valid_field(ui, view, 0) && valid_field(ui, view, 1),
        );
    }
    e.persist(ui);
}
fn goal_title(goal: u64) -> u64 {
    match goal {
        START => desktop::FLOW_START.addr(),
        REVIEW => desktop::FLOW_REVIEW.addr(),
        _ => desktop::FLOW_HANDOFF.addr(),
    }
}

fn flow_title(ui: &App, p: u64, slot: u64, x: u64, y: u64) {
    // The first token is the project. Localize the goal from its typed ID.
    let mut label = Buffer::new(ui);
    while label.n < min(get(p + 32), 15) && byte(p + 40 + label.n) != 32 {
        label.push(byte(p + 40 + label.n));
    }
    label.separator();
    label.word(goal_title(get(ui.d + FLOW_GOALS + slot * 8)));
    caption(ui, x, y, ui.w - x - 68, label.p, label.n, WHITE);
}

fn label_width(name: crate::text::entry::Entry) -> u64 {
    let mut width = 0u64;
    let mut i = 0u64;
    while i < name.len() {
        let c = utf8::decode(name.addr() + i, name.len() - i);
        width = width + widths::advance(c.code);
        i = i + c.len;
    }
    width
}

fn route(ui: &App, y: u64, flags: u64) {
    let count = if flags & WEB_PAGE == 0 { 2u64 } else { 3 };
    let mut i = 0u64;
    let mut x = 44u64;
    while i < count {
        if i > 0 {
            ui.label(x + 16, y + 8, PEACH, desktop::QUICK_START_ARROW.addr());
            x = x + 40;
        }
        let name = match i {
            0 => desktop::APP_FILES,
            1 => desktop::APP_NOTES,
            _ => desktop::APP_WEB,
        };
        ui.icon(
            x,
            y,
            31,
            match i {
                0 => FILES,
                1 => NOTES,
                _ => WEB,
            },
        );
        x = x + 39;
        ui.label(x, y + 8, WHITE, name.addr());
        x = x + label_width(name);
        i = i + 1;
    }
}

fn flow_valid(ui: &App, field: u64) -> bool {
    if field == 1 {
        let p = ui.s + OPTION;
        if get(ui.s + LENGTH + 8) != 5 || byte(p + 2) != 58 {
            return false;
        }
        let mut i = 0u64;
        while i < 5 {
            let c = byte(p + i);
            if i != 2 && (c < 48 || c > 57) {
                return false;
            }
            i = i + 1;
        }
        return (byte(p) - 48) * 10 + byte(p + 1) - 48 < 24 && byte(p + 3) < 54;
    }
    let n = get(ui.s + LENGTH);
    if n == 0 || n > 15 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = byte(ui.s + CONTENT + i);
        let letter = (c >= 65 && c <= 90) || (c >= 97 && c <= 122);
        if !letter && (c < 48 || c > 57) && c != 45 && c != 95 {
            return false;
        }
        i = i + 1;
    }
    true
}

// Only the project token and validated time come from the editor.
// Goals, options and their order come from explicit choices in the form.
fn send_flow(ui: &App, goal: u64, flags: u64, timer: u64, preview: bool) {
    let mut cmd = Buffer::new(ui);
    if preview {
        set(ui.s + VIEW, PREVIEW);
        cmd.word(ptr!(b"fly preview \0"));
    } else {
        cmd.word(ptr!(b"fly flow \0"));
    }
    cmd.bytes(ui.s + CONTENT, get(ui.s + LENGTH));
    cmd.word(match goal {
        START => ptr!(b" start\0"),
        REVIEW => ptr!(b" review\0"),
        _ => ptr!(b" handoff\0"),
    });
    if goal == REVIEW {
        if flags & WEB_PAGE != 0 {
            cmd.word(ptr!(b" web\0"));
        }
        if flags & COPY_PROJECT != 0 {
            cmd.word(ptr!(b" backup\0"));
        }
    }
    if flags & REMIND != 0 {
        cmd.word(if flags & IF_OPEN != 0 {
            ptr!(b" ifopen 30m\0")
        } else {
            ptr!(b" remind 30m\0")
        });
    }
    if timer == 1 {
        cmd.word(ptr!(b" in 5m\0"));
    } else if timer >= 2 {
        cmd.word(if timer == 2 {
            ptr!(b" daily \0")
        } else {
            ptr!(b" weekdays \0")
        });
        cmd.bytes(ui.s + OPTION, 5);
    }
    cmd.send(ui);
}

fn flow_option(ui: &App, x: u64, w: u64, label: u64, flag: u64) {
    let flags = get(ui.s + EXTRAS);
    if ui.hit(x, 265, w, 40) {
        set(
            ui.s + EXTRAS,
            if flags & flag == 0 {
                flags | flag
            } else if flag == REMIND {
                flags & (WEB_PAGE | COPY_PROJECT)
            } else {
                flags - flag
            },
        );
    } else if ui.ev == DRAW {
        setting(ui, x, 265, w, label, flags & flag != 0);
    }
}

fn flow(ui: &App) {
    let foot = ui.h - 64;
    let goal = get(ui.s + FORM_GOAL);
    let flags = get(ui.s + EXTRAS);
    let timer = get(ui.s + TIMER);
    let field = get(ui.s + FIELD);
    let clock = timer >= 2;
    let project_ok = flow_valid(ui, 0);
    let valid = project_ok && (!clock || flow_valid(ui, 1));
    if ui.hit(24, foot, 130, 40) {
        back(ui);
        return;
    }
    let preview = timer == 0 && ui.hit(ui.w - 364, foot, 154, 40);
    if preview || ui.key(13) || ui.hit(ui.w - 198, foot, 174, 40) {
        if valid {
            send_flow(ui, goal, flags, timer, preview);
        } else {
            focus(ui, if project_ok { 1 } else { 0 });
        }
        return;
    }
    let w = div(ui.w - 68, 3);
    let mut i = START;
    while i <= HANDOFF {
        let x = 24 + (i - 1) * (w + 10);
        if ui.hit(x, 125, w, 36) {
            if i != goal {
                set(ui.s + FORM_GOAL, i);
                // Only the reminder toggle is shared by all three forms.
                let fixed = if i == HANDOFF {
                    WEB_PAGE | COPY_PROJECT
                } else {
                    0
                };
                let follow = if i == START && flags & IF_OPEN != 0 {
                    0
                } else {
                    flags & (REMIND | IF_OPEN)
                };
                set(ui.s + EXTRAS, fixed | follow);
                if i == START {
                    set(ui.s + TIMER, 0);
                    focus(ui, 0);
                }
            }
            return;
        }
        if ui.ev == DRAW {
            pill(ui, x, 125, w, goal_title(i), i == goal);
        }
        i = i + 1;
    }
    if goal != START {
        let w = div(ui.w - 78, 4);
        i = 0;
        while i < 4 {
            let x = 24 + i * (w + 10);
            if ui.hit(x, 399, w, 36) {
                set(ui.s + TIMER, i);
                if i < 2 && field == 1 {
                    focus(ui, 0);
                }
                return;
            }
            if ui.ev == DRAW {
                let name = match i {
                    0 => desktop::FLOW_NOW.addr(),
                    1 => desktop::FLOW_LATER.addr(),
                    2 => desktop::FLY_TIME_DAILY.addr(),
                    _ => desktop::FLY_WEEKDAYS.addr(),
                };
                pill(ui, x, 399, w, name, timer == i);
            }
            i = i + 1;
        }
    }
    let rule = goal != START && flags & REMIND != 0;
    let conditional = flags & IF_OPEN != 0;
    if rule && ui.hit(36, 219, ui.w - 72, 32) {
        set(
            ui.s + EXTRAS,
            if conditional {
                flags - IF_OPEN
            } else {
                flags | IF_OPEN
            },
        );
        return;
    }
    if ui.ev == DRAW {
        ui.panel(24, 174, ui.w - 48, 81, 16, INK);
        route(ui, 185, flags);
        if rule {
            ui.control(
                36,
                219,
                ui.w - 72,
                30,
                11,
                if conditional { 0xd4f2e7 } else { LIT },
            );
            ui.small(46, 228, PEACH, desktop::FLOW_CONDITION.addr());
            ui.center(
                ui.w - 91,
                227,
                46,
                PEACH,
                if conditional {
                    desktop::FLY_ON.addr()
                } else {
                    desktop::FLY_OFF.addr()
                },
            );
        } else {
            ui.small(
                44,
                228,
                SOFT,
                match goal {
                    START => desktop::FLOW_START_HINT.addr(),
                    REVIEW => desktop::FLOW_REVIEW_HINT.addr(),
                    _ => desktop::FLOW_HANDOFF_HINT.addr(),
                },
            );
        }
        ui.button(24, foot, 130, desktop::FLY_BACK.addr(), false);
        if timer == 0 {
            ui.button(ui.w - 364, foot, 154, desktop::NOTES_PREVIEW.addr(), false);
        } else if clock {
            ui.center(154, foot + 13, ui.w - 352, SOFT, desktop::FLOW_LIMIT.addr());
        }
        ui.button(
            ui.w - 198,
            foot,
            174,
            if timer == 0 {
                desktop::FLY_RUN.addr()
            } else {
                desktop::FLY_SAVE.addr()
            },
            valid,
        );
    }
    if goal == REVIEW {
        // A switch needs 69 pixels besides its translated label.
        let web = 69 + label_width(desktop::APP_WEB);
        let copy = 69 + label_width(desktop::FLY_COPY);
        let need = 68 + web + copy + 69 + label_width(desktop::FLOW_REMIND);
        let gap = if ui.w > need { div(ui.w - need, 3) } else { 0 };
        let x = 44 + web + copy + 2 * gap;
        flow_option(ui, 24, web + gap, desktop::APP_WEB.addr(), WEB_PAGE);
        flow_option(
            ui,
            34 + web + gap,
            copy + gap,
            desktop::FLY_COPY.addr(),
            COPY_PROJECT,
        );
        flow_option(ui, x, ui.w - x - 24, desktop::FLOW_REMIND.addr(), REMIND);
    } else {
        flow_option(ui, 24, ui.w - 48, desktop::FLOW_REMIND.addr(), REMIND);
    }
    // Keep an extra byte so too-long names and times are rejected
    // instead of silently turning into a different valid request.
    let mut e = Editor::new(ui, if field == 0 { 16 } else { 6 });
    e.data = ui.s + if field == 0 { CONTENT } else { OPTION };
    if ui.ev == KEY && e.edit(ui.a) {
        set(ui.s + LENGTH + field * 8, e.len);
    }
    i = 0;
    while i < if clock { 2 } else { 1 } {
        let x = if i == 0 { 24 } else { ui.w - 196 };
        let w = if i == 1 {
            172
        } else if clock {
            ui.w - 232
        } else {
            ui.w - 48
        };
        let n = get(ui.s + LENGTH + i * 8);
        if ui.hit(x, 340, w, 43) {
            if i != field {
                focus(ui, i);
                return;
            }
            e.click(if ui.a > x + 12 { ui.a - x - 12 } else { 0 }, 0, 1);
        } else if ui.ev == DRAW {
            let bad = n != 0 && !flow_valid(ui, i);
            let name = if i == 1 {
                desktop::FLY_TIME_AT.addr()
            } else if bad {
                desktop::FLOW_PROJECT_RULE.addr()
            } else {
                desktop::FLOW_PROJECT.addr()
            };
            ui.strong(x + 2, 318, if bad { DANGER } else { WHITE }, name);
            ui.panel(
                x - 1,
                339,
                w + 2,
                45,
                13,
                if bad {
                    DANGER
                } else if field == i {
                    MINT
                } else {
                    LINE
                },
            );
            ui.control(x, 340, w, 43, 12, INK);
            if n == 0 && i == 0 {
                ui.label(x + 18, 354, SOFT, desktop::FLOW_EXAMPLE.addr());
            }
            if field == i {
                e.paint(ui, x + 12, 354, 1);
            } else {
                let p = ui.s + if i == 0 { CONTENT } else { OPTION };
                ui.words(CAPTION, x + 12, 354, WHITE, p, n, 0);
            }
        }
        i = i + 1;
    }
    e.persist(ui);
}

fn change_setting(ui: &App, view: u64) {
    let foot = ui.h - 64;
    let turning_on = view == START_LEARNING;
    if ui.hit(24, foot, 130, 40) {
        back(ui);
    } else if ui.hit(ui.w - 198, foot, 174, 40) {
        let mut command = Buffer::new(ui);
        command.word(match view {
            DISABLE => ptr!(b"fly auto off\0"),
            STOP_LEARNING => ptr!(b"fly learn off\0"),
            _ => ptr!(b"fly learn on\0"),
        });
        command.send(ui);
    } else if ui.ev == DRAW {
        let color = if turning_on { PEACH } else { DANGER };
        let title = if view == DISABLE {
            desktop::FLY_AUTO
        } else {
            desktop::FLY_LEARN
        };
        let question = match view {
            DISABLE => desktop::FLY_CLEAR,
            STOP_LEARNING => desktop::FLY_STOP_LEARNING,
            _ => desktop::FLY_START_LEARNING,
        };
        let effect = if !turning_on {
            desktop::FLY_LEARN_PAUSE
        } else if get(ui.d + SUMMARY + 56) == 0 {
            desktop::FLY_LEARN_HISTORY
        } else {
            desktop::FLY_LEARN_MANUAL
        };
        ui.panel(24, 132, ui.w - 48, ui.h - 222, 18, INK);
        ui.strong(44, 162, color, title.addr());
        ui.wrap(44, 205, question.addr(), question.len(), 4);
        ui.wrap(44, 303, effect.addr(), effect.len(), 4);
        ui.button(24, foot, 130, desktop::FLY_BACK.addr(), false);
        ui.control(ui.w - 198, foot, 174, 40, 12, color);
        ui.center(ui.w - 198, foot + 13, 174, INK, desktop::FLY_CONFIRM.addr());
    }
}
fn receipt(ui: &App) {
    let n = get(ui.s + RECEIPT_SIZE);
    if ui.key(13) || ui.hit(24, ui.h - 64, 130, 40) {
        back(ui);
    } else if ui.ev == DRAW {
        ui.panel(24, 132, ui.w - 48, ui.h - 222, 18, INK);
        ui.icon(42, 151, 24, FLY_ICON);
        ui.strong(76, 157, PEACH, desktop::FLY_NAME.addr());
        if n > 0 && n <= 256 {
            ui.wrap(44, 204, ui.d + 16384, n, div(ui.h - 302, 22));
        } else {
            ui.label(44, 204, SOFT, desktop::REPHRASE_QUESTION.addr());
        }
        ui.button(24, ui.h - 64, 130, desktop::FLY_BACK.addr(), true);
    }
}

pub(super) fn update(ui: &App, empty: bool, answering: bool, active: bool) -> bool {
    let view = get(ui.s + VIEW);
    let due = get(ui.d + SUMMARY + 8) + if get(ui.d + FLY_PULSE) > 0 { 1 } else { 0 };
    if studio::handle(ui, view) {
        return true;
    }
    if view == 0 {
        let x = if answering && active {
            ui.w - 313
        } else {
            ui.w - 177
        };
        let y = if empty {
            260u64
        } else if answering {
            58
        } else {
            ui.h - 112
        };
        if ui.hit(x, y, 147, 32) || ui.key(20) {
            enter(ui);
            return true;
        }
        if ui.ev == DRAW {
            ui.control(x, y, 147, 32, 14, if due > 0 { WARM } else { PEACH });
            let color = if due > 0 { GOLD } else { INK };
            ui.icon(x + 7, y + 3, 26, FLY_ICON);
            ui.strong(x + 41, y + 9, color, desktop::FLY_NAME.addr());
            if due > 0 {
                ui.num(x + 122, y + 10, color, due);
            } else {
                ui.label(x + 122, y + 9, color, desktop::QUICK_START_ARROW.addr());
            }
        }
        return false;
    }
    let current = get(ui.s + TAB);
    if get(ui.d + FLY_PULSE) != 0 && ui.hit(24, 67, 151, 36) {
        ui.request(OPEN_PULSE, 0, 0);
        return true;
    }
    if ui.ev == REPLY {
        if view != PREVIEW {
            set(ui.s + VIEW, RECEIPT);
        }
        set(ui.s + RECEIPT_SIZE, ui.a);
        set(ui.s + CONFIRM, 0);
    } else if ui.key(20) || ui.hit(ui.w - 119, 67, 95, 36) {
        leave(ui);
    } else if ui.key(27) {
        back(ui);
    } else if ui.hit(ui.w - 373, 67, 117, 36) {
        tab(ui, AGENDA);
    } else if ui.hit(ui.w - 252, 67, 117, 36) {
        tab(ui, MEMORY);
    } else {
        if ui.ev == DRAW {
            set(ui.d + WELCOME, 0);
            header(ui, current);
        }
        if get(ui.d + SUMMARY) == 0 {
            if ui.ev == DRAW {
                placeholder(ui, false, false);
            }
        } else if view == AGENDA || view == MEMORY {
            list(ui, view == MEMORY);
        } else if view == TASK || view == FACT {
            detail(ui, view == FACT);
        } else if view == DISABLE || view == START_LEARNING || view == STOP_LEARNING {
            change_setting(ui, view);
        } else if view == RECEIPT || view == PREVIEW {
            receipt(ui);
        } else if view == FLOW {
            flow(ui);
        } else {
            edit(ui, view);
        }
    }
    true
}
