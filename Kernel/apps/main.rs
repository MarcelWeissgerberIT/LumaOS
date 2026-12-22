//! Desktop apps and script windows share a read-only program image.
//! Apps have no direct access to the framebuffer, drive or input devices.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../app_abi.rs"]
pub mod abi;
#[path = "../lang.rs"]
pub mod lang;
#[path = "../script_abi.rs"]
pub mod script_abi;
#[path = "../build/text/apps.inc"]
pub mod text;
#[path = "../utf8.rs"]
pub mod utf8;
use crate::text::desktop;
use abi::*;
#[rustc_builtin_macro]
macro_rules! asm {
    () => {};
}
fn language_id() -> u64 {
    get(APP_DATA + LANGUAGE)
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
// LLVM may lower initialization of large local structs to a block fill.
// Keep the freestanding EL0 binary independent of a platform C runtime.
#[no_mangle]
pub extern "C" fn memset(dest: u64, byte: u64, count: u64) -> u64 {
    let mut i = 0u64;
    while i < count {
        put(dest + i, byte);
        i = i + 1;
    }
    dest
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
    command_limit: u64,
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
        if n >= self.command_limit {
            return 0;
        }
        let cmd = if n < MAX_CMDS {
            self.d + 20480 + n * CMD_BYTES
        } else {
            WEB_BASE + (WEB_PAINT - WEB_EXTRA) * 4096 + (n - MAX_CMDS) * CMD_BYTES
        };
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
        let size = utf8::prefix(p, len, TEXT_BYTES);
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
                let ch = utf8::decode(p + j, n - j);
                used = used + widths::advance(ch.code);
                if used > self.w - 2 * x || j - i + ch.len > TEXT_BYTES {
                    break;
                }
                if byte(p + j) == 32 {
                    gap = j;
                }
                j = j + ch.len;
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
mod code;
mod editor;
mod files;
mod fly;
mod markdown;
#[path = "../markdown_name.rs"]
mod markdown_name;
use self::markdown_name::proposed_name;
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
    let md = !large && markdown::matches(ui.d + NAME);
    let preview = md && get(s + 40) != 0;
    let rows = div(ui.h - 187, 23);
    let foot = ui.h - 64;
    if ui.ev == LOAD {
        code::reset(ui);
        e.len = ui.a;
        // Reports open at their heading. Empty plans are ready for a task.
        let fallback = if ui.b == LUMAFLY { 0 } else { e.len };
        e.pos = if large {
            0
        } else if md {
            markdown::initial_cursor(&e, fallback)
        } else {
            fallback
        };
        e.dirty = false;
        set(s + 32, 0);
        set(s + 40, 0);
        set(s + 48, 0);
    } else if !large && code::handle(ui, &mut e) {
        // All small project files share one draft. Only Markdown has preview.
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
    } else if md && ui.hit(ui.w - 160, 60, 136, 32) {
        set(s + 40, if preview { 0 } else { 1 });
        set(s + 48, 0);
    } else if preview && ui.ev != DRAW {
        markdown::scroll(ui);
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
            label!(ui, ui.w - 119, 73, SOFT, desktop::NOTES_BYTES.ptr());
        } else {
            let right = if md { ui.w - 230 } else { ui.w - 96 };
            if script_window::pixels(ui.d + NAME) + 52 < right - 172 {
                ui.num(right - 172, 73, SOFT, e.len);
                label!(ui, right - 116, 73, SOFT, desktop::NOTES_CAPACITY.ptr());
            }
            let code_x = code::entry_x(ui);
            ui.control(code_x, 60, 86, 32, 10, PEACH);
            ui.center(code_x, 69, 86, INK, desktop::CODE_OPEN.addr());
            if md {
                ui.control(ui.w - 160, 60, 136, 32, 10, LIT);
                ui.center(
                    ui.w - 160,
                    69,
                    136,
                    PEACH,
                    if preview {
                        desktop::NOTES_EDIT.addr()
                    } else {
                        desktop::NOTES_PREVIEW.addr()
                    },
                );
            }
        }
        ui.panel(23, 97, ui.w - 46, ui.h - 178, 15, LINE);
        ui.panel(24, 98, ui.w - 48, ui.h - 180, 14, INK);
        if preview {
            markdown::paint(ui, &e);
        } else {
            if e.len == 0 {
                label!(ui, 42, 111, SOFT, desktop::NOTES_PLACEHOLDER.ptr());
            }
            e.paint(ui, 36, 111, rows);
        }
        if large {
            if get(s + 32) != 0 {
                label!(ui, 26, foot + 13, PEACH, desktop::NOTES_READ_ERROR.ptr());
            } else {
                label!(ui, 26, foot + 13, MINT, desktop::NOTES_PREVIEW.ptr());
                ui.num(148, foot + 13, WHITE, 1 + (offset >> 12));
                label!(
                    ui,
                    222,
                    foot + 13,
                    SOFT,
                    desktop::NOTES_PAGE_SEPARATOR.ptr()
                );
                ui.num(248, foot + 13, WHITE, (total + 4095) >> 12);
            }
            ui.button(
                ui.w - 220,
                foot,
                90,
                desktop::NOTES_PREVIOUS_PAGE.addr(),
                false,
            );
            ui.button(
                ui.w - 120,
                foot,
                96,
                desktop::NOTES_NEXT_PAGE.addr(),
                offset + 4096 < total,
            );
            return;
        }
        let status = if get(s + 32) != 0 {
            desktop::NOTES_SAVE_FAILED.addr()
        } else if get(ui.d + ONLINE) == 0 {
            desktop::NOTES_MEMORY_ONLY.addr()
        } else if e.dirty {
            desktop::NOTES_UNSAVED.addr()
        } else {
            desktop::NOTES_SAVED.addr()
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
        ui.button(ui.w - 184, foot, 160, desktop::NOTES_SAVE.addr(), true);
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
    if fly::update(ui, empty, answering, active) {
        return;
    }
    let line = if answering {
        if active {
            118u64
        } else {
            94u64
        }
    } else {
        178u64
    };
    let project = desktop::PROJECT_PROMPT.addr();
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
        preset(&mut e, desktop::STOP_PROMPT.addr());
        ui.request(GENERATE, 0, e.len);
    } else if ui.key(135) {
        preset(&mut e, desktop::STATUS_PROMPT.addr());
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
            preset(&mut e, desktop::TASKS_PROMPT.addr());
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
        // Typing after a reply starts a new question. Click the previous
        // question or move the cursor to continue editing it.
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
            ui.button(ui.w - 152, 65, 122, desktop::STOP_TASK.addr(), false);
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
                    desktop::NEW_PROJECT.addr()
                } else {
                    desktop::WELCOME_TITLE.addr()
                },
            );
            ui.label(
                33,
                128,
                SOFT,
                if creating {
                    desktop::PROJECT_NAME_HINT.addr()
                } else if empty {
                    desktop::WELCOME_HINT.addr()
                } else {
                    desktop::PROMPT_HINT.addr()
                },
            );
        }
        if empty {
            // The first keystroke expands the editor below the illustration
            // to make room for multiple lines.
            ui.panel(28, 174, ui.w - 56, 78, 20, 0xc1dbda);
            ui.panel(30, 176, ui.w - 60, 74, 18, 0x68a6a4);
            ui.panel(31, 177, ui.w - 62, 72, 17, INK);
            if get(ui.d + ACTIVE) != 0 {
                ui.panel(51, 202, 2, 22, 1, PEACH);
            }
            label!(ui, 61, 207, SOFT, desktop::ASK_LUMA.ptr());
            ui.panel(ui.w - 108, 199, 60, 28, 8, 0xeff4f6);
            ui.small(ui.w - 94, 208, SOFT, desktop::ENTER_KEY.addr());
            ui.strong(31, 274, WHITE, desktop::QUICK_START.addr());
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
                ui.label(x + cell - 28, 328, SOFT, desktop::QUICK_START_ARROW.addr());
                ui.strong(
                    x + 16,
                    367,
                    WHITE,
                    match i {
                        0 => desktop::APP_NOTES.addr(),
                        1 => desktop::NEW_PROJECT.addr(),
                        _ => desktop::MY_FILES.addr(),
                    },
                );
                ui.small(
                    x + 16,
                    392,
                    SOFT,
                    match i {
                        0 => desktop::NOTES_HINT.addr(),
                        1 => desktop::PROJECT_HINT.addr(),
                        _ => desktop::FILES_HINT.addr(),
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
                    desktop::LUMA_LOCAL.addr()
                } else if active {
                    desktop::TASK_RUNNING.addr()
                } else {
                    desktop::VIEW_LAST_TASK.addr()
                },
            );
            ui.control(ui.w - 186, foot, 156, 40, 12, 0xf3f8f9);
            ui.center(
                ui.w - 186,
                foot + 14,
                156,
                PEACH,
                if job == 0 {
                    desktop::GETTING_STARTED.addr()
                } else {
                    desktop::MY_TASKS.addr()
                },
            );
        } else {
            if answering {
                ui.small(
                    30,
                    70,
                    SOFT,
                    if active {
                        desktop::TASK_IN_PROGRESS.addr()
                    } else {
                        desktop::YOUR_MESSAGE.addr()
                    },
                );
            }
            if bubble {
                // Short questions use a smaller message bubble.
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
                label!(ui, 30, area + 22, PEACH, desktop::THINKING.ptr());
            } else if choice != 0 {
                ui.panel(24, area, ui.w - 48, 116, 16, INK);
                let found = choice >= 1 && choice <= 4;
                if found {
                    ui.icon(46, area + 30, 56, choice);
                }
                let x = if found { 122 } else { 46 };
                ui.small(x, area + 28, SOFT, desktop::APP_SUGGESTION.addr());
                ui.title(
                    x,
                    area + 54,
                    WHITE,
                    match choice {
                        1 => desktop::APP_NOTES.addr(),
                        2 => desktop::APP_SYSTEM.addr(),
                        3 => desktop::APP_HELP.addr(),
                        4 => desktop::APP_FILES.addr(),
                        _ => desktop::NO_APP_SUGGESTION.addr(),
                    },
                );
            } else if n > 0 && n <= 256 {
                ui.panel(24, area, ui.w - 48, foot - area - 15, 17, 0xfcfefe);
                ui.record(EMBLEM, 40, area + 13, PEACH, LUMA);
                ui.strong(71, area + 19, PEACH, desktop::APP_LUMA.addr());
                ui.wrap(44, area + 52, output, n, div(foot - area - 65, 22));
            } else if n > 256 {
                label!(ui, 30, area + 22, PEACH, desktop::REPHRASE_QUESTION.ptr());
            } else {
                ui.small(30, line + 136, SOFT, desktop::SEND_HINT.addr());
            }
            ui.button(24, foot, 128, desktop::NEW_QUESTION.addr(), false);
            if e.len <= 64 {
                ui.button(
                    ui.w - 362,
                    foot,
                    174,
                    if choice > 0 && choice <= 4 {
                        desktop::OPEN_APP.addr()
                    } else {
                        desktop::FIND_APP.addr()
                    },
                    false,
                );
            }
            ui.button(ui.w - 176, foot, 152, desktop::SEND.addr(), true);
        }
    }
    set(s + 40, choice);
    e.persist(ui);
    // An answered question can be discarded. An unsent prompt cannot.
    if e.len == 0 || get(result) != 0 {
        set(ui.d + UNSAVED, 0);
    }
}
fn language_options(ui: &App) {
    if ui.ev == DRAW {
        ui.title(26, 126, WHITE, desktop::SYSTEM_LANGUAGE.addr());
        ui.small(27, 159, SOFT, desktop::LANGUAGE_HINT.addr());
    }
    // Names and shortcuts stay recognizable when the current language is unfamiliar.
    let w = (ui.w - 60) >> 1;
    let mut i = 0u64;
    while i < text::COUNT {
        let col = div(i, 3);
        let x = 24 + col * (w + 12);
        let y = 188 + (i - 3 * col) * 62;
        if ui.hit(x, y, w, 52) || ui.key(text::key(i)) {
            ui.request(CHANGE_LANGUAGE, i, 0);
            return;
        }
        if ui.ev == DRAW {
            let chosen = language_id() == i;
            let accent = if chosen { MINT } else { WHITE };
            ui.control(x, y, w, 52, 14, if chosen { 0xe4f6f1 } else { INK });
            ui.panel(
                x + 15,
                y + 17,
                18,
                18,
                9,
                if chosen { MINT } else { 0x879aab },
            );
            ui.panel(x + 17, y + 19, 14, 14, 7, INK);
            if chosen {
                ui.panel(x + 20, y + 22, 8, 8, 4, MINT);
            }
            ui.strong(x + 44, y + 19, accent, text::name(i));
            ui.panel(
                x + w - 45,
                y + 13,
                30,
                26,
                8,
                if chosen { INK } else { LIT },
            );
            ui.center(x + w - 45, y + 20, 30, accent, text::shortcut(i));
        }
        i = i + 1;
    }
}
fn database_usage(ui: &App, top: u64) {
    use script_window::{number, pixels};
    let state = get(ui.d + DB_STATE);
    let total = get(ui.d + DB_CAPACITY);
    let used = min(get(ui.d + DB_COUNT), total);
    let full = state == DB_FULL;
    let damaged = state == DB_DAMAGED;
    let warning = state == DB_RECOVERED || full;
    let tint = if damaged {
        0xffede8
    } else if warning {
        0xfff2dc
    } else if total == 0 {
        LIT
    } else {
        0xe2f5ef
    };
    let accent = if damaged {
        0xa53c2b
    } else if warning {
        0x945411
    } else if total == 0 {
        SOFT
    } else {
        PEACH
    };
    ui.panel(24, top, ui.w - 48, 58, 15, tint);
    let y = top + if total == 0 { 21 } else { 12 };
    ui.strong(42, y, WHITE, ptr!(b"LumaDB\0"));
    let status = if damaged {
        desktop::DB_DAMAGED
    } else if total == 0 {
        desktop::DB_OFFLINE
    } else if full {
        desktop::DB_FULL
    } else if state == DB_RECOVERED {
        desktop::DB_RECOVERED
    } else {
        desktop::STORAGE_ENCRYPTED
    };
    ui.panel(133, y + 4, 8, 8, 4, accent);
    ui.label(150, y, accent, status.addr());
    if total == 0 {
        return;
    }

    // The System process uses the first word of page 1 for the tab index.
    // Formatting uses at most two decimal u64s, three separators and a NUL.
    let p = ui.s + 8;
    let n = number(p, used);
    put(p + n, 32);
    put(p + n + 1, 47);
    put(p + n + 2, 32);
    let len = n + 3 + number(p + n + 3, total);
    put(p + len, 0);
    let x = ui.w - 42 - pixels(p);
    let label = desktop::DB_RECORDS.addr();
    // Keep the status and both exact counts at the minimum window width.
    // The translated counter caption is optional when space runs out.
    let caption = pixels(label);
    if x >= 150 + pixels(status.addr()) + 16 + caption + 12 {
        ui.label(x - caption - 12, y, SOFT, label);
    }
    ui.label(x, y, WHITE, p);
    let width = ui.w - 84;
    ui.panel(42, top + 39, width, 6, 3, INK);
    if used > 0 {
        let fill = div(width * used, total);
        ui.panel(42, top + 39, if fill < 6 { 6 } else { fill }, 6, 3, accent);
    }
}

mod pulse;
fn tab_name(index: u64) -> u64 {
    match index {
        0 => desktop::APPEARANCE.addr(),
        1 => desktop::MY_DEVICE.addr(),
        2 => desktop::LANGUAGE_TAB.addr(),
        PULSE_TAB => desktop::PULSE_TAB.addr(),
        _ => desktop::UPDATES_TAB.addr(),
    }
}

// Use the same localized widths for drawing and hit testing. The smallest
// window still has room for five labels and padding in every catalog.
fn system_tabs(ui: &App, view: u64) {
    let count = UPDATES_TAB + 1;
    let available = ui.w - 48;
    let mut total = 0u64;
    let mut i = 0u64;
    while i < count {
        total = total + script_window::pixels(tab_name(i));
        i = i + 1;
    }
    let fits = total + count * 10 <= available;
    let spacing = div(if fits { available - total } else { available }, count);
    if ui.ev == DRAW {
        ui.panel(24, 70, available, 38, 12, 0xcfdee2);
    }
    let mut x = 24u64;
    i = 0;
    while i < count {
        let label = tab_name(i);
        let w = if i == UPDATES_TAB {
            ui.w - 24 - x
        } else if fits {
            script_window::pixels(label) + spacing
        } else {
            spacing
        };
        if ui.hit(x, 70, w, 38) {
            set(ui.s, i);
            return;
        }
        if ui.ev == DRAW {
            ui.control(
                x + 3,
                73,
                w - 6,
                32,
                10,
                if view == i { INK } else { 0xcfdee2 },
            );
            ui.center(
                x + 3,
                83,
                w - 6,
                if view == i { PEACH } else { SOFT },
                label,
            );
        }
        x = x + w;
        i = i + 1;
    }
}

fn info(ui: &App) {
    if ui.ev == SHOW_INFO {
        set(ui.s, if ui.a == PULSE_TAB { PULSE_TAB } else { 1 });
        if ui.a == PULSE_TAB {
            pulse::open(ui);
        }
        return;
    }
    let view = get(ui.s);
    let state = get(ui.d + APPEARANCE);
    let style = state & 3;
    let col = div(ui.w - 64, 2);
    if ui.hit(24, 70, ui.w - 48, 38) {
        system_tabs(ui, view);
        return;
    }
    if ui.key(140) || ui.key(142) {
        if ui.key(140) && view > 0 {
            set(ui.s, view - 1);
        } else if ui.key(142) && view < UPDATES_TAB {
            set(ui.s, view + 1);
        }
        return;
    }
    if view == PULSE_TAB && ui.ev != DRAW {
        pulse::show(ui);
        return;
    }
    if view == 2 && ui.ev != DRAW {
        language_options(ui);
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
    system_tabs(ui, view);
    if view == UPDATES_TAB {
        // No app message can request a host connection.
        return;
    }
    if view == PULSE_TAB {
        pulse::show(ui);
    } else if view == 2 {
        language_options(ui);
    } else if view == 0 {
        ui.strong(25, 122, WHITE, desktop::WALLPAPER.addr());
        let mut i = 0u64;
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
                        desktop::WALLPAPER_MORNING.addr()
                    } else {
                        desktop::WALLPAPER_EVENING.addr()
                    },
                );
                if chosen {
                    ui.small(x + col - 53, 257, INK, desktop::ACTIVE.addr());
                }
            }
            i = i + 1;
        }
        ui.control(24, 297, ui.w - 48, 62, 14, INK);
        ui.strong(40, 309, WHITE, desktop::GLASS_EFFECT.addr());
        ui.small(40, 334, SOFT, desktop::GLASS_EFFECT_HINT.addr());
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
            ui.small(26, ui.h - 29, SOFT, desktop::APPEARANCE_DURATION.addr());
        }
    } else {
        let pad = if ui.h > 420 { (ui.h - 420) >> 3 } else { 0 };
        ui.title(26, 121 + pad, WHITE, desktop::OS_VERSION.addr());
        ui.small(27, 156 + pad, SOFT, desktop::DEVICE_SUMMARY.addr());
        let top = 184 + 2 * pad;
        let step = (ui.h - 272 - 4 * pad) >> 2;
        let y = top + ((step - 16) >> 1);
        ui.panel(24, top, ui.w - 48, 4 * step, 16, INK);
        let right = ui.w - 206;
        ui.label(42, y, SOFT, desktop::FREE_MEMORY.addr());
        let memory = ui.s + 8;
        let n = script_window::number(memory, get(ui.d + FREE) >> 8);
        put(memory + n, 0);
        ui.strong(right, y, WHITE, memory);
        ui.strong(right + n * 10 + 7, y, WHITE, desktop::MEMORY_UNIT.addr());
        ui.label(42, y + step, SOFT, desktop::APP_LUMA.addr());
        ui.strong(right, y + step, WHITE, desktop::ON_THIS_DEVICE.addr());
        ui.label(42, y + step * 2, SOFT, desktop::NETWORK.addr());
        ui.strong(
            right,
            y + step * 2,
            MINT,
            match get(ui.d + NETWORK) {
                3 => desktop::MAC_WIFI.addr(),
                2 => desktop::WIFI.addr(),
                1 => desktop::VIRTIO_NET.addr(),
                _ => desktop::OFFLINE.addr(),
            },
        );
        ui.label(42, y + step * 3, SOFT, desktop::FILE_SYSTEM.addr());
        ui.strong(
            right,
            y + step * 3,
            WHITE,
            if get(ui.d + IS_SEALED) != 0 {
                desktop::STORAGE_ENCRYPTED.addr()
            } else if get(ui.d + ONLINE) != 0 {
                desktop::STORAGE_SIZE.addr()
            } else {
                desktop::STORAGE_TEMPORARY.addr()
            },
        );
        let mut i = 1u64;
        while i < 4 {
            ui.panel(42, top + step * i, ui.w - 84, 1, 0, LINE);
            i = i + 1;
        }
        database_usage(ui, top + 10 + pad + 4 * step);
    }
}
fn help(ui: &App) {
    if ui.key(13) || ui.hit(ui.w - 194, ui.h - 64, 170, 40) {
        ui.request(LAUNCH, LUMA, 0);
    }
    if ui.ev != DRAW {
        return;
    }
    ui.title(26, 77, WHITE, desktop::GETTING_STARTED.addr());
    ui.panel(24, 128, ui.w - 48, 181, 16, INK);
    let mut i = 0u64;
    while i < 4 {
        let y = 144 + 44 * i;
        let key = match i {
            0 => desktop::SEARCH_SHORTCUT.addr(),
            1 => desktop::WORKSPACE_SHORTCUT.addr(),
            2 => desktop::MAXIMIZE_SHORTCUT.addr(),
            _ => desktop::ESCAPE_KEY.addr(),
        };
        let text = match i {
            0 => desktop::HELP_SEARCH.addr(),
            1 => desktop::HELP_WORKSPACE.addr(),
            2 => desktop::HELP_MAXIMIZE.addr(),
            _ => desktop::HELP_DISMISS.addr(),
        };
        ui.label(40, y, WHITE, text);
        ui.panel(ui.w - 186, y - 7, 146, 28, 8, LIT);
        ui.center(ui.w - 186, y + 1, 146, PEACH, key);
        i = i + 1;
    }
    if ui.h >= 410 {
        ui.small(26, ui.h - 52, SOFT, desktop::HELP_SNAP.addr());
    }
    ui.button(ui.w - 194, ui.h - 64, 170, desktop::OPEN_LUMA.addr(), true);
}
mod lumascript;
mod script_window;
#[no_mangle]
pub extern "C" fn update(id: u64, data: u64) -> u64 {
    if id == PLANNER {
        if get(data + EVENT) == script_abi::EVALUATE {
            return lumascript::evaluate(data);
        }
        return planner::plan(data);
    }
    let ev = get(data + EVENT);
    let ui = App {
        command_limit: if id == WEB_PROCESS && ev == DRAW {
            WEB_MAX_CMDS
        } else {
            MAX_CMDS
        },
        d: data,
        s: data + 4096,
        ev,
        w: get(data + WIDTH_IN),
        h: get(data + HEIGHT_IN),
        a: get(data + A),
        b: get(data + B),
    };
    if ui.ev == 0 {
        return 0;
    }
    // Full-screen Zunder can use the entire 16 MiB scanout. Other apps
    // retain their original window bounds and command budgets.
    let large = if id == WEB_PROCESS {
        ui.w > 5180 || ui.h > 2912 || ui.w * ui.h > 4194304
    } else {
        ui.w > 1220 || ui.h > 630
    };
    if ui.w < 560 || ui.h < 390 || large {
        return 1;
    }
    match id {
        WEB_PROCESS => browser::update(&ui),
        SCRIPT_A_PROCESS | SCRIPT_B_PROCESS => script_window::handle(&ui),
        NOTES => notes(&ui),
        SYSTEM_APP => info(&ui),
        HELP => help(&ui),
        FILES => files::update(&ui),
        LUMA => assistant(&ui),
        _ => return 1,
    }
    0
}
