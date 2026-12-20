//! LumaOS 0.9.5. Ein gemeinsames schreibgeschütztes Programm, sechs getrennte
//! Instanzen. Kein Zugriff auf Framebuffer, Laufwerk oder Eingabegeräte.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../app_abi.rs"]
pub mod abi;
#[path = "../lang.rs"]
pub mod lang;
#[path = "../build/text/apps.inc"]
pub mod text;
use crate::text::desktop;
use abi::*;
#[rustc_builtin_macro]
macro_rules! asm {
    () => {};
}
fn get(a: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldr {}, [{}]",out(reg)v,in(reg)a,options(nostack));
    }
    v
}
fn set(a: u64, v: u64) {
    unsafe {
        asm!("str {}, [{}]",in(reg)v,in(reg)a,options(nostack));
    }
}
fn byte(a: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldrb {0:w}, [{1}]",out(reg)v,in(reg)a,options(nostack));
    }
    v
}
fn put(a: u64, v: u64) {
    unsafe {
        asm!("strb {0:w}, [{1}]",in(reg)v,in(reg)a,options(nostack));
    }
}
fn div(a: u64, b: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("udiv {}, {}, {}",out(reg)v,in(reg)a,in(reg)b,options(nostack));
    }
    v
}
const INK: u64 = 0xffffff;
const LIT: u64 = 0xe5edf0;
const LINE: u64 = 0xd3e0e5;
const WHITE: u64 = 0x182f3c;
const SOFT: u64 = 0x506573;
const PEACH: u64 = 0x006e65;
const MINT: u64 = 0x00776d;
fn min(a: u64, b: u64) -> u64 {
    if a < b {
        a
    } else {
        b
    }
}
fn string(p: u64) -> u64 {
    let mut n = 0u64;
    while n < TEXT_BYTES && byte(p + n) != 0 {
        n = n + 1;
    }
    n
}
macro_rules! ptr {
    ($s:expr) => {
        $s as *const _ as u64
    };
}
macro_rules! label {
    ($ui:expr,$x:expr,$y:expr,$c:expr,$s:expr) => {
        $ui.label($x, $y, $c, ptr!($s))
    };
}
struct App {
    d: u64,
    s: u64,
    w: u64,
    h: u64,
    ev: u64,
    a: u64,
    b: u64,
}
impl App {
    fn request(&self, op: u64, arg: u64, len: u64) {
        set(self.d + OP, op);
        set(self.d + ARG, arg);
        set(self.d + LEN, len);
    }
    fn hit(&self, x: u64, y: u64, w: u64, h: u64) -> bool {
        self.ev == CLICK && self.a >= x && self.a < x + w && self.b >= y && self.b < y + h
    }
    fn key(&self, k: u64) -> bool {
        self.ev == KEY && self.a == k
    }
    fn record(&self, op: u64, x: u64, y: u64, c: u64, params: u64) -> u64 {
        let n = get(self.d + NPAINT);
        if n >= MAX_CMDS {
            return 0;
        }
        let cmd = self.d + 20480 + n * CMD_BYTES;
        set(cmd, op | (x << 16) | (y << 32));
        set(cmd + 8, c);
        set(cmd + 16, params);
        set(self.d + NPAINT, n + 1);
        cmd
    }
    fn text(&self, x: u64, y: u64, c: u64, p: u64, len: u64) {
        self.words(LABEL, x, y, c, p, len, 0);
    }
    fn words(&self, kind: u64, x: u64, y: u64, c: u64, p: u64, len: u64, w: u64) {
        let size = min(len, TEXT_BYTES);
        if size == 0 {
            return;
        }
        let cmd = self.record(kind, x, y, c, size | (w << 16));
        if cmd == 0 {
            return;
        }
        let mut i = 0u64;
        while i < size {
            put(cmd + 24 + i, byte(p + i));
            i = i + 1;
        }
    }
    fn label(&self, x: u64, y: u64, c: u64, p: u64) {
        self.words(CAPTION, x, y, c, p, string(p), 0);
    }
    fn center(&self, x: u64, y: u64, w: u64, c: u64, p: u64) {
        self.words(CENTER, x, y, c, p, string(p), w);
    }
    fn title(&self, x: u64, y: u64, c: u64, p: u64) {
        self.words(HEADING, x, y, c, p, string(p), 0);
    }
    fn num(&self, x: u64, y: u64, c: u64, n: u64) {
        self.record(NUMBER, x, y, c, n);
    }
    fn panel(&self, x: u64, y: u64, w: u64, h: u64, r: u64, c: u64) {
        self.record(PANEL, x, y, c, w | (h << 16) | (r << 32));
    }
    fn small(&self, x: u64, y: u64, c: u64, p: u64) {
        self.words(SMALL, x, y, c, p, string(p), 0);
    }
    fn strong(&self, x: u64, y: u64, c: u64, p: u64) {
        self.words(STRONG, x, y, c, p, string(p), 0);
    }
    fn icon(&self, x: u64, y: u64, size: u64, id: u64) {
        self.record(TILE, x, y, 0, size | (id << 16));
    }
    fn control(&self, x: u64, y: u64, w: u64, h: u64, r: u64, c: u64) {
        self.record(CONTROL, x, y, c, w | (h << 16) | (r << 32));
    }
    fn button(&self, x: u64, y: u64, w: u64, p: u64, hot: bool) {
        self.control(x, y, w, 40, 12, if hot { PEACH } else { LIT });
        self.center(x, y + 13, w, if hot { INK } else { WHITE }, p);
    }
    fn wrap(&self, x: u64, y: u64, p: u64, n: u64, rows: u64) {
        let mut i = 0u64;
        let mut row = 0u64;
        while row < rows && i < n {
            let mut j = i;
            let mut gap = i;
            let mut used = 0u64;
            while j < n && j - i < TEXT_BYTES && byte(p + j) != 10 {
                used = used + widths::advance(byte(p + j));
                if used > self.w - 2 * x {
                    break;
                }
                if byte(p + j) == 32 {
                    gap = j;
                }
                j = j + 1;
            }
            if j < n && byte(p + j) != 10 && byte(p + j) != 32 && gap > i {
                j = gap;
            }
            self.words(CAPTION, x, y + row * 22, WHITE, p + i, j - i, 0);
            i = j;
            if i < n && (byte(p + i) == 32 || byte(p + i) == 10) {
                i = i + 1;
            }
            row = row + 1;
        }
    }
}
mod editor;
mod files;
mod planner;
mod widths;
use editor::Editor;
mod browser;
fn notes(ui: &App) {
    let s = ui.s;
    let mut e = Editor::new(ui, 4096);
    let total = get(ui.d + DOCUMENT_SIZE);
    let offset = get(ui.d + DOCUMENT_OFFSET);
    let large = total > 4096;
    let rows = div(ui.h - 187, 23);
    let foot = ui.h - 64;
    if ui.ev == LOAD {
        e.len = ui.a;
        e.pos = if large { 0 } else { e.len };
        e.dirty = false;
        set(s + 32, 0);
    } else if ui.ev == REPLY {
        if ui.a != 0 {
            e.dirty = false;
            set(s + 32, 0);
        } else {
            set(s + 32, 1);
        }
    } else if large && (ui.key(112) || ui.hit(ui.w - 220, foot, 90, 40)) {
        ui.request(BROWSE, 0, 0);
    } else if large && (ui.key(110) || ui.hit(ui.w - 120, foot, 96, 40)) {
        ui.request(BROWSE, 1, 0);
    } else if !large && (ui.key(19) || ui.hit(ui.w - 184, foot, 160, 40)) {
        ui.request(SAVE, 0, e.len);
    } else if ui.ev == KEY {
        if !large || (ui.a >= 140 && ui.a <= 143) {
            e.edit(ui.a);
        }
    } else if ui.hit(36, 111, ui.w - 72, rows * 23) {
        e.click(ui.a - 36, ui.b - 111, rows);
    } else if ui.ev == DRAW {
        ui.strong(26, 73, WHITE, ui.d + NAME);
        if large {
            ui.num(ui.w - 240, 73, MINT, total);
            label!(ui, ui.w - 119, 73, SOFT, desktop::NOTES_BYTES);
        } else {
            ui.num(ui.w - 172, 73, SOFT, e.len);
            label!(ui, ui.w - 116, 73, SOFT, desktop::NOTES_CAPACITY);
        }
        ui.panel(23, 97, ui.w - 46, ui.h - 178, 15, LINE);
        ui.panel(24, 98, ui.w - 48, ui.h - 180, 14, INK);
        if e.len == 0 {
            label!(ui, 42, 111, SOFT, desktop::NOTES_PLACEHOLDER);
        }
        e.paint(ui, 36, 111, rows);
        if large {
            if get(s + 32) != 0 {
                label!(ui, 26, foot + 13, PEACH, desktop::NOTES_READ_ERROR);
            } else {
                label!(ui, 26, foot + 13, MINT, desktop::NOTES_PREVIEW);
                ui.num(148, foot + 13, WHITE, 1 + (offset >> 12));
                label!(ui, 222, foot + 13, SOFT, desktop::NOTES_PAGE_SEPARATOR);
                ui.num(248, foot + 13, WHITE, (total + 4095) >> 12);
            }
            ui.button(
                ui.w - 220,
                foot,
                90,
                ptr!(desktop::NOTES_PREVIOUS_PAGE),
                false,
            );
            ui.button(
                ui.w - 120,
                foot,
                96,
                ptr!(desktop::NOTES_NEXT_PAGE),
                offset + 4096 < total,
            );
            return;
        }
        let status = if get(s + 32) != 0 {
            ptr!(desktop::NOTES_SAVE_FAILED)
        } else if get(ui.d + ONLINE) == 0 {
            ptr!(desktop::NOTES_MEMORY_ONLY)
        } else if e.dirty {
            ptr!(desktop::NOTES_UNSAVED)
        } else {
            ptr!(desktop::NOTES_SAVED)
        };
        ui.label(
            26,
            foot + 13,
            if e.dirty || get(s + 32) != 0 {
                PEACH
            } else {
                MINT
            },
            status,
        );
        ui.button(ui.w - 184, foot, 160, ptr!(desktop::NOTES_SAVE), true);
    }
    e.persist(ui);
}
fn preset(e: &mut Editor, p: u64) {
    e.clear();
    let mut i = 0u64;
    while i < 128 && byte(p + i) != 0 {
        e.edit(byte(p + i));
        i = i + 1;
    }
}
fn assistant(ui: &App) {
    let mut e = Editor::new(ui, 128);
    let foot = ui.h - 64;
    let s = ui.s;
    let result = s + 32;
    let output = ui.d + 16384;
    let mut choice = get(s + 40);
    let job = get(ui.d + JOB);
    let active = job == 1 || job == 2 || job == 5;
    let empty = e.len == 0 && get(result) == 0 && choice == 0;
    let cell = div(ui.w - 84, 3);
    let answering = get(result) > 0 || choice != 0 || get(ui.d + BUSY) != 0;
    let line = if answering {
        if active {
            118u64
        } else {
            94u64
        }
    } else {
        178u64
    };
    let project = ptr!(desktop::PROJECT_PROMPT);
    let replace = s + 48;
    let bubble = answering && get(replace) == 1;
    let short = bubble && e.len <= 36;
    let message_height = if short { 46 } else { 112 };
    if ui.ev == REPLY {
        set(result, ui.a);
        set(replace, 1);
        choice = ui.b;
    } else if !empty && ui.hit(24, foot, 128, 40) {
        e.clear();
        set(result, 0);
        choice = 0;
    } else if ui.hit(ui.w - 152, 65, 122, 40) && active {
        preset(&mut e, ptr!(desktop::STOP_PROMPT));
        ui.request(GENERATE, 0, e.len);
    } else if ui.key(135) {
        preset(&mut e, ptr!(desktop::STATUS_PROMPT));
        ui.request(GENERATE, 0, e.len);
        choice = 0;
    } else if empty && ui.hit(30, 300, ui.w - 60, 122) {
        if ui.a < 30 + cell {
            ui.request(LAUNCH, NOTES, 0);
        } else if ui.a >= 42 + cell && ui.a < 42 + cell * 2 {
            preset(&mut e, project);
        } else if ui.a >= 54 + cell * 2 {
            ui.request(LAUNCH, FILES, 0);
        }
    } else if empty && ui.hit(ui.w - 186, foot, 156, 40) {
        if active || job != 0 {
            preset(&mut e, ptr!(desktop::TASKS_PROMPT));
            ui.request(GENERATE, 0, e.len);
        } else {
            ui.request(LAUNCH, HELP, 0);
        }
    } else if ui.key(13) || (!empty && ui.hit(ui.w - 176, foot, 152, 40)) {
        if e.len > 0 {
            ui.request(GENERATE, 0, e.len);
            choice = 0;
        }
    } else if (!empty && ui.hit(ui.w - 362, foot, 174, 40)) || ui.key(134) {
        if choice >= 1 && choice <= 4 {
            ui.request(LAUNCH, choice, 0);
            e.clear();
            choice = 0;
            set(result, 0);
        } else if e.len > 0 && e.len <= 64 {
            ui.request(CLASSIFY, 0, e.len);
        }
    } else if ui.ev == KEY {
        // Nach einer Antwort beginnt Tippen eine neue Frage. Wer in die
        // alte Frage klickt oder den Cursor bewegt, bearbeitet sie weiter.
        if get(replace) == 1 && get(result) > 0 && ui.a >= 32 && ui.a < 127 {
            e.clear();
        }
        set(replace, 0);
        if e.edit(ui.a) {
            choice = 0;
            set(result, 0);
        }
    } else if !empty && ui.hit(24, line, ui.w - 48, message_height) {
        set(replace, 0);
        let x = if ui.a > 36 { ui.a - 36 } else { 0 };
        let top = line + if bubble { 15 } else { 12 };
        let y = if ui.b > top { ui.b - top } else { 0 };
        e.click(x, if short { 0 } else { min(y, 91) }, 4);
    } else if ui.ev == DRAW {
        if active {
            ui.button(ui.w - 152, 65, 122, ptr!(desktop::STOP_TASK), false);
        }
        set(ui.d + WELCOME, if answering { 0 } else { 1 });
        if !answering {
            let mut j = 0u64;
            while j < e.len && byte(project + j) != 0 && byte(e.data + j) == byte(project + j) {
                j = j + 1;
            }
            let creating = byte(project + j) == 0;
            ui.title(
                32,
                86,
                WHITE,
                if creating {
                    ptr!(desktop::NEW_PROJECT)
                } else {
                    ptr!(desktop::WELCOME_TITLE)
                },
            );
            ui.label(
                33,
                128,
                SOFT,
                if creating {
                    ptr!(desktop::PROJECT_NAME_HINT)
                } else if empty {
                    ptr!(desktop::WELCOME_HINT)
                } else {
                    ptr!(desktop::PROMPT_HINT)
                },
            );
        }
        if empty {
            // Der Schreibbereich liegt gleich unter der Illustration. Die
            // erste Taste öffnet denselben Editor mit Platz für mehrere Zeilen.
            ui.panel(28, 174, ui.w - 56, 78, 20, 0xc1dbda);
            ui.panel(30, 176, ui.w - 60, 74, 18, 0x68a6a4);
            ui.panel(31, 177, ui.w - 62, 72, 17, INK);
            if get(ui.d + ACTIVE) != 0 {
                ui.panel(51, 202, 2, 22, 1, PEACH);
            }
            label!(ui, 61, 207, SOFT, desktop::ASK_LUMA);
            ui.panel(ui.w - 108, 199, 60, 28, 8, 0xeff4f6);
            ui.small(ui.w - 94, 208, SOFT, ptr!(desktop::ENTER_KEY));
            ui.strong(31, 274, WHITE, ptr!(desktop::QUICK_START));
            let mut i = 0u64;
            while i < 3 {
                let x = 30 + (cell + 12) * i;
                ui.panel(x, 302, cell, 122, 16, 0xd1dde0);
                ui.control(x, 300, cell, 122, 16, 0xfdfefe);
                ui.icon(
                    x + 16,
                    315,
                    38,
                    match i {
                        0 => NOTES,
                        1 => LUMA,
                        _ => FILES,
                    },
                );
                ui.label(x + cell - 28, 328, SOFT, ptr!(desktop::QUICK_START_ARROW));
                ui.strong(
                    x + 16,
                    367,
                    WHITE,
                    match i {
                        0 => ptr!(desktop::APP_NOTES),
                        1 => ptr!(desktop::NEW_PROJECT),
                        _ => ptr!(desktop::MY_FILES),
                    },
                );
                ui.small(
                    x + 16,
                    392,
                    SOFT,
                    match i {
                        0 => ptr!(desktop::NOTES_HINT),
                        1 => ptr!(desktop::PROJECT_HINT),
                        _ => ptr!(desktop::FILES_HINT),
                    },
                );
                i = i + 1;
            }
            ui.panel(32, foot + 17, 8, 8, 4, MINT);
            ui.small(
                50,
                foot + 15,
                SOFT,
                if job == 0 {
                    ptr!(desktop::LUMA_LOCAL)
                } else if active {
                    ptr!(desktop::TASK_RUNNING)
                } else {
                    ptr!(desktop::VIEW_LAST_TASK)
                },
            );
            ui.control(ui.w - 186, foot, 156, 40, 12, 0xf3f8f9);
            ui.center(
                ui.w - 186,
                foot + 14,
                156,
                PEACH,
                if job == 0 {
                    ptr!(desktop::GETTING_STARTED)
                } else {
                    ptr!(desktop::MY_TASKS)
                },
            );
        } else {
            if answering {
                ui.small(
                    30,
                    70,
                    SOFT,
                    if active {
                        ptr!(desktop::TASK_IN_PROGRESS)
                    } else {
                        ptr!(desktop::YOUR_MESSAGE)
                    },
                );
            }
            if bubble {
                // Kurze Fragen benötigen eine kleinere Sprechfläche.
                ui.control(24, line, ui.w - 48, message_height, 15, 0xd4eae9);
                ui.wrap(36, line + 15, e.data, e.len, 4);
            } else {
                ui.panel(23, line - 1, ui.w - 46, 114, 16, 0x7aaba9);
                ui.panel(24, line, ui.w - 48, 112, 15, INK);
                e.paint(ui, 36, line + 12, 4);
            }
            let n = get(result);
            let area = if short { line + 62 } else { line + 126 };
            if get(ui.d + BUSY) != 0 {
                label!(ui, 30, area + 22, PEACH, desktop::THINKING);
            } else if choice != 0 {
                ui.panel(24, area, ui.w - 48, 116, 16, INK);
                let found = choice >= 1 && choice <= 4;
                if found {
                    ui.icon(46, area + 30, 56, choice);
                }
                let x = if found { 122 } else { 46 };
                ui.small(x, area + 28, SOFT, ptr!(desktop::APP_SUGGESTION));
                ui.title(
                    x,
                    area + 54,
                    WHITE,
                    match choice {
                        1 => ptr!(desktop::APP_NOTES),
                        2 => ptr!(desktop::APP_SYSTEM),
                        3 => ptr!(desktop::APP_HELP),
                        4 => ptr!(desktop::APP_FILES),
                        _ => ptr!(desktop::NO_APP_SUGGESTION),
                    },
                );
            } else if n > 0 && n <= 256 {
                ui.panel(24, area, ui.w - 48, foot - area - 15, 17, 0xfcfefe);
                ui.record(EMBLEM, 40, area + 13, PEACH, LUMA);
                ui.strong(71, area + 19, PEACH, ptr!(desktop::APP_LUMA));
                ui.wrap(44, area + 52, output, n, div(foot - area - 65, 22));
            } else if n > 256 {
                label!(ui, 30, area + 22, PEACH, desktop::REPHRASE_QUESTION);
            } else {
                ui.small(30, line + 136, SOFT, ptr!(desktop::SEND_HINT));
            }
            ui.button(24, foot, 128, ptr!(desktop::NEW_QUESTION), false);
            if e.len <= 64 {
                ui.button(
                    ui.w - 362,
                    foot,
                    174,
                    if choice > 0 && choice <= 4 {
                        ptr!(desktop::OPEN_APP)
                    } else {
                        ptr!(desktop::FIND_APP)
                    },
                    false,
                );
            }
            ui.button(ui.w - 176, foot, 152, ptr!(desktop::SEND), true);
        }
    }
    set(s + 40, choice);
    e.persist(ui);
}
fn info(ui: &App) {
    if ui.ev == SHOW_INFO {
        set(ui.s, 1);
        return;
    }
    let view = get(ui.s);
    let state = get(ui.d + APPEARANCE);
    let style = state & 3;
    let col = div(ui.w - 64, 2);
    if ui.hit(24, 70, 148, 38) || ui.key(140) {
        set(ui.s, 0);
        return;
    }
    if ui.hit(172, 70, 148, 38) || ui.key(142) {
        set(ui.s, 1);
        return;
    }
    if view == 0 && ui.ev == CLICK {
        let mut i = 0u64;
        while i < 2 {
            if ui.hit(24 + i * (col + 16), 147, col, 134) && (i == 0 || state & 4 != 0) {
                ui.request(CHANGE_STYLE, (style & 2) | i, 0);
                return;
            }
            i = i + 1;
        }
        if ui.hit(24, 297, ui.w - 48, 62) {
            ui.request(
                CHANGE_STYLE,
                if style & 2 != 0 { style - 2 } else { style + 2 },
                0,
            );
        }
        return;
    }
    if ui.ev != DRAW {
        return;
    }
    ui.panel(24, 70, 296, 38, 12, 0xcfdee2);
    let mut i = 0u64;
    while i < 2 {
        let x = 24 + i * 148;
        ui.control(
            x + 3,
            73,
            142,
            32,
            10,
            if view == i { INK } else { 0xcfdee2 },
        );
        ui.center(
            x + 3,
            83,
            142,
            if view == i { PEACH } else { SOFT },
            if i == 0 {
                ptr!(desktop::APPEARANCE)
            } else {
                ptr!(desktop::MY_DEVICE)
            },
        );
        i = i + 1;
    }
    if view == 0 {
        ui.strong(25, 122, WHITE, ptr!(desktop::WALLPAPER));
        i = 0;
        while i < 2 {
            let x = 24 + i * (col + 16);
            let chosen = style & 1 == i;
            if i == 0 || state & 4 != 0 {
                ui.control(x, 147, col, 134, 16, if chosen { MINT } else { INK });
                ui.record(LANDSCAPE, x + 4, 151, 0, (col - 8) | (92 << 16) | (i << 32));
                ui.strong(
                    x + 14,
                    256,
                    if chosen { INK } else { WHITE },
                    if i == 0 {
                        ptr!(desktop::WALLPAPER_MORNING)
                    } else {
                        ptr!(desktop::WALLPAPER_EVENING)
                    },
                );
                if chosen {
                    ui.small(x + col - 53, 257, INK, ptr!(desktop::ACTIVE));
                }
            }
            i = i + 1;
        }
        ui.control(24, 297, ui.w - 48, 62, 14, INK);
        ui.strong(40, 309, WHITE, ptr!(desktop::GLASS_EFFECT));
        ui.small(40, 334, SOFT, ptr!(desktop::GLASS_EFFECT_HINT));
        let enabled = style & 2 == 0;
        ui.panel(
            ui.w - 92,
            315,
            48,
            26,
            13,
            if enabled { MINT } else { 0x778893 },
        );
        ui.panel(
            ui.w - 89 + if enabled { 22 } else { 0 },
            318,
            20,
            20,
            10,
            INK,
        );
        if ui.h >= 403 {
            ui.small(26, ui.h - 29, SOFT, ptr!(desktop::APPEARANCE_DURATION));
        }
    } else {
        ui.title(26, 130, WHITE, ptr!(desktop::OS_VERSION));
        ui.small(27, 167, SOFT, ptr!(desktop::DEVICE_SUMMARY));
        ui.panel(24, 199, ui.w - 48, 164, 16, INK);
        let right = ui.w - 206;
        ui.label(42, 214, SOFT, ptr!(desktop::FREE_MEMORY));
        ui.num(right, 214, WHITE, get(ui.d + FREE) >> 8);
        ui.label(right + 64, 214, WHITE, ptr!(desktop::MEMORY_UNIT));
        ui.label(42, 254, SOFT, ptr!(desktop::APP_LUMA));
        ui.strong(right, 254, WHITE, ptr!(desktop::ON_THIS_DEVICE));
        ui.label(42, 294, SOFT, ptr!(desktop::NETWORK));
        ui.strong(
            right,
            294,
            MINT,
            match get(ui.d + NETWORK) {
                3 => ptr!(desktop::MAC_WIFI),
                2 => ptr!(desktop::WIFI),
                1 => ptr!(desktop::VIRTIO_NET),
                _ => ptr!(desktop::OFFLINE),
            },
        );
        ui.label(42, 334, SOFT, ptr!(desktop::FILE_SYSTEM));
        ui.strong(
            right,
            334,
            WHITE,
            if get(ui.d + IS_SEALED) != 0 {
                ptr!(desktop::STORAGE_ENCRYPTED)
            } else if get(ui.d + ONLINE) != 0 {
                ptr!(desktop::STORAGE_SIZE)
            } else {
                ptr!(desktop::STORAGE_TEMPORARY)
            },
        );
        i = 0;
        while i < 3 {
            ui.panel(42, 240 + 40 * i, ui.w - 84, 1, 0, LINE);
            i = i + 1;
        }
    }
}
fn help(ui: &App) {
    if ui.key(13) || ui.hit(ui.w - 194, ui.h - 64, 170, 40) {
        ui.request(LAUNCH, LUMA, 0);
    }
    if ui.ev != DRAW {
        return;
    }
    ui.title(26, 77, WHITE, ptr!(desktop::GETTING_STARTED));
    ui.panel(24, 128, ui.w - 48, 181, 16, INK);
    let mut i = 0u64;
    while i < 4 {
        let y = 144 + 44 * i;
        let key = match i {
            0 => ptr!(desktop::SEARCH_SHORTCUT),
            1 => ptr!(desktop::WORKSPACE_SHORTCUT),
            2 => ptr!(desktop::MAXIMIZE_SHORTCUT),
            _ => ptr!(desktop::ESCAPE_KEY),
        };
        let text = match i {
            0 => ptr!(desktop::HELP_SEARCH),
            1 => ptr!(desktop::HELP_WORKSPACE),
            2 => ptr!(desktop::HELP_MAXIMIZE),
            _ => ptr!(desktop::HELP_DISMISS),
        };
        ui.label(40, y, WHITE, text);
        ui.panel(ui.w - 186, y - 7, 146, 28, 8, LIT);
        ui.center(ui.w - 186, y + 1, 146, PEACH, key);
        i = i + 1;
    }
    if ui.h >= 410 {
        ui.small(26, ui.h - 52, SOFT, ptr!(desktop::HELP_SNAP));
    }
    ui.button(ui.w - 194, ui.h - 64, 170, ptr!(desktop::OPEN_LUMA), true);
}
#[no_mangle]
pub extern "C" fn update(id: u64, data: u64) -> u64 {
    if id == PLANNER {
        return planner::plan(data);
    }
    let ui = App {
        d: data,
        s: data + 4096,
        ev: get(data + EVENT),
        w: get(data + WIDTH_IN),
        h: get(data + HEIGHT_IN),
        a: get(data + A),
        b: get(data + B),
    };
    if ui.ev == 0 {
        return 0;
    }
    if ui.w < 560 || ui.h < 390 || ui.w > 1220 || ui.h > 630 {
        return 1;
    }
    match id {
        WEB_PROCESS => browser::update(&ui),
        NOTES => notes(&ui),
        SYSTEM_APP => info(&ui),
        HELP => help(&ui),
        FILES => files::update(&ui),
        LUMA => assistant(&ui),
        _ => return 1,
    }
    0
}
