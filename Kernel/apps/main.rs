//! LumaOS 0.9.1. Ein gemeinsames schreibgeschütztes Programm, sechs getrennte
//! Instanzen. Kein Zugriff auf Framebuffer, Laufwerk oder Eingabegeräte.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../app_abi.rs"]
pub mod abi;
#[path = "../lang.rs"]
pub mod lang;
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
const LIT: u64 = 0xe6efeb;
const LINE: u64 = 0xd4e1dc;
const WHITE: u64 = 0x172f32;
const SOFT: u64 = 0x516968;
const PEACH: u64 = 0x136b59;
const MINT: u64 = 0x116c5c;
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
    ($s:literal) => {
        $s as *const _ as u64
    };
}
macro_rules! label {
    ($ui:expr,$x:expr,$y:expr,$c:expr,$s:literal) => {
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
    fn button(&self, x: u64, y: u64, w: u64, p: u64, hot: bool) {
        self.panel(x, y, w, 40, 11, if hot { PEACH } else { LIT });
        self.center(x, y + 13, w, if hot { INK } else { WHITE }, p);
    }
    fn wrap(&self, x: u64, y: u64, p: u64, n: u64, rows: u64) {
        let cols = div(self.w - 2 * x, 12);
        let mut i = 0u64;
        let mut row = 0u64;
        while row < rows && i < n {
            let mut j = i;
            let mut gap = i;
            while j < n && j < i + cols && byte(p + j) != 10 {
                if byte(p + j) == 32 {
                    gap = j;
                }
                j = j + 1;
            }
            if j < n && byte(p + j) != 10 && gap > i {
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
        ui.label(26, 73, MINT, ui.d + NAME);
        if large {
            ui.num(ui.w - 240, 73, MINT, total);
            label!(ui, ui.w - 119, 73, SOFT, b"Bytes\0");
        } else {
            ui.num(ui.w - 172, 73, SOFT, e.len);
            label!(ui, ui.w - 116, 73, SOFT, b"/ 4096\0");
        }
        ui.panel(24, 98, ui.w - 48, ui.h - 180, 12, INK);
        if e.len == 0 {
            label!(ui, 42, 111, SOFT, b"Text eingeben ...\0");
        }
        e.paint(ui, 36, 111, rows);
        if large {
            if get(s + 32) != 0 {
                label!(ui, 26, foot + 13, PEACH, b"Lesefehler\0");
            } else {
                label!(ui, 26, foot + 13, MINT, b"Vorschau\0");
                ui.num(148, foot + 13, WHITE, 1 + (offset >> 12));
                label!(ui, 222, foot + 13, SOFT, b"/\0");
                ui.num(248, foot + 13, WHITE, (total + 4095) >> 12);
            }
            ui.button(ui.w - 220, foot, 90, ptr!(b"< P\0"), false);
            ui.button(ui.w - 120, foot, 96, ptr!(b"N >\0"), offset + 4096 < total);
            return;
        }
        let status = if get(s + 32) != 0 {
            ptr!(b"Speichern fehlgeschlagen\0")
        } else if get(ui.d + ONLINE) == 0 {
            ptr!(b"Nur im Arbeitsspeicher\0")
        } else if e.dirty {
            ptr!(b"Nicht gespeichert\0")
        } else {
            ptr!(b"Gespeichert\0")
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
        ui.button(ui.w - 184, foot, 160, ptr!(b"Speichern\0"), true);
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
    let line = if answering { 100u64 } else { 181u64 };
    let project = ptr!(b"Erstelle ein Projekt \0");
    let replace = s + 48;
    if ui.ev == REPLY {
        set(result, ui.a);
        set(replace, 1);
        choice = ui.b;
    } else if !empty && ui.hit(24, foot, 128, 40) {
        e.clear();
        set(result, 0);
        choice = 0;
    } else if ui.hit(ui.w - 152, 65, 122, 40) && active {
        preset(&mut e, ptr!(b"stopp\0"));
        ui.request(GENERATE, 0, e.len);
    } else if ui.key(135) {
        preset(&mut e, ptr!(b"status\0"));
        ui.request(GENERATE, 0, e.len);
        choice = 0;
    } else if empty && ui.hit(30, 302, ui.w - 60, 99) {
        if ui.a < 30 + cell {
            ui.request(LAUNCH, NOTES, 0);
        } else if ui.a >= 42 + cell && ui.a < 42 + cell * 2 {
            preset(&mut e, project);
        } else if ui.a >= 54 + cell * 2 {
            ui.request(LAUNCH, FILES, 0);
        }
    } else if empty && ui.hit(ui.w - 186, foot, 156, 40) {
        if active || job != 0 {
            preset(&mut e, ptr!(b"aufgaben\0"));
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
    } else if ui.hit(36, line + 12, ui.w - 72, 92) {
        set(replace, 0);
        e.click(ui.a - 36, ui.b - line - 12, 4);
    } else if ui.ev == DRAW {
        if active {
            ui.button(ui.w - 152, 65, 122, ptr!(b"Anhalten\0"), false);
        }
        if !answering {
            let mut j = 0u64;
            while j < e.len && byte(project + j) != 0 && byte(e.data + j) == byte(project + j) {
                j = j + 1;
            }
            let creating = byte(project + j) == 0;
            ui.title(
                32,
                88,
                WHITE,
                if creating {
                    ptr!(b"Neues Projekt\0")
                } else {
                    ptr!(b"Wie kann ich helfen?\0")
                },
            );
            ui.label(
                33,
                133,
                SOFT,
                if creating {
                    ptr!(b"Wie soll dein Projekt hei\xdfen?\0")
                } else if empty {
                    ptr!(b"Frag mich etwas oder starte direkt mit einer Aufgabe.\0")
                } else {
                    ptr!(b"Dr\xfccke Enter oder w\xe4hle Senden.\0")
                },
            );
        }
        if empty {
            ui.panel(30, 181, ui.w - 60, 74, 19, 0xb9cfc5);
            ui.panel(31, 182, ui.w - 62, 72, 18, INK);
            ui.panel(50, 206, 2, 22, 1, PEACH);
            label!(ui, 62, 210, SOFT, b"Deine Frage an Luma ...\0");
            label!(ui, 31, 275, WHITE, b"Schnellstart\0");
            let mut i = 0u64;
            while i < 3 {
                let x = 30 + (cell + 12) * i;
                ui.panel(
                    x,
                    302,
                    cell,
                    99,
                    18,
                    match i {
                        0 => 0xe3f4ea,
                        1 => 0xffebdc,
                        _ => 0xe5eff9,
                    },
                );
                let accent = match i {
                    0 => 0x17664d,
                    1 => 0x994723,
                    _ => 0x2a5b84,
                };
                ui.record(
                    EMBLEM,
                    x + 15,
                    316,
                    accent,
                    match i {
                        0 => 1,
                        1 => 5,
                        _ => 4,
                    },
                );
                ui.label(
                    x + 13,
                    362,
                    WHITE,
                    match i {
                        0 => ptr!(b"Neue Notiz\0"),
                        1 => ptr!(b"Neues Projekt\0"),
                        _ => ptr!(b"Meine Dateien\0"),
                    },
                );
                i = i + 1;
            }
            if job == 0 {
                ui.panel(32, foot + 16, 8, 8, 4, MINT);
                label!(
                    ui,
                    50,
                    foot + 13,
                    SOFT,
                    b"Luma arbeitet auf diesem Ger\xe4t.\0"
                );
                ui.button(ui.w - 186, foot, 156, ptr!(b"Erste Schritte\0"), false);
            } else {
                ui.label(
                    32,
                    foot + 13,
                    PEACH,
                    if active {
                        ptr!(b"Luma arbeitet an deiner Aufgabe.\0")
                    } else {
                        ptr!(b"Letzte Aufgabe ansehen\0")
                    },
                );
                ui.button(ui.w - 186, foot, 156, ptr!(b"Meine Aufgaben\0"), false);
            }
        } else {
            if answering {
                ui.label(
                    31,
                    72,
                    SOFT,
                    if active {
                        ptr!(b"Aufgabe in Bearbeitung\0")
                    } else {
                        ptr!(b"Deine Nachricht\0")
                    },
                );
            }
            if answering && get(replace) == 1 {
                ui.panel(24, line, ui.w - 48, 104, 17, INK);
                ui.wrap(36, line + 12, e.data, e.len, 4);
            } else {
                ui.panel(24, line, ui.w - 48, 114, 17, INK);
                e.paint(ui, 36, line + 12, 4);
            }
            let n = get(result);
            if get(ui.d + BUSY) != 0 {
                label!(ui, 30, 250, PEACH, b"Ich denke nach ...\0");
            } else if choice != 0 {
                label!(ui, 30, 244, SOFT, b"Mein Vorschlag\0");
                ui.title(
                    30,
                    278,
                    WHITE,
                    match choice {
                        1 => ptr!(b"Notizen\0"),
                        2 => ptr!(b"System\0"),
                        3 => ptr!(b"Hilfe\0"),
                        4 => ptr!(b"Dateien\0"),
                        _ => ptr!(b"Keine passende App gefunden\0"),
                    },
                );
            } else if n > 0 && n <= 256 {
                ui.record(EMBLEM, 27, 218, PEACH, 5);
                label!(ui, 58, 223, PEACH, b"Luma\0");
                ui.wrap(30, 258, output, n, div(foot - 258, 22));
            } else if n > 256 {
                label!(ui, 30, 245, PEACH, b"Kannst du die Frage anders stellen?\0");
            }
            ui.button(24, foot, 128, ptr!(b"Neue Frage\0"), false);
            if e.len <= 64 {
                ui.button(
                    ui.w - 362,
                    foot,
                    174,
                    if choice > 0 && choice <= 4 {
                        ptr!(b"App \xf6ffnen\0")
                    } else {
                        ptr!(b"App finden\0")
                    },
                    false,
                );
            }
            ui.button(ui.w - 176, foot, 152, ptr!(b"Senden\0"), true);
        }
    }
    set(s + 40, choice);
    e.persist(ui);
}
fn info(ui: &App) {
    if ui.ev != DRAW {
        return;
    }
    ui.title(26, 87, WHITE, ptr!(b"LumaOS 0.9.1\0"));
    label!(
        ui,
        26,
        132,
        SOFT,
        b"Vier Rechenkerne   /   Sechs gesch\xfctzte Apps\0"
    );
    ui.panel(26, 166, ui.w - 52, 1, 0, LINE);
    label!(ui, 26, 193, SOFT, b"Freier Seitenspeicher in MiB\0");
    ui.num(ui.w - 166, 193, WHITE, get(ui.d + FREE) >> 8);
    label!(ui, 26, 228, SOFT, b"Luma\0");
    label!(ui, ui.w - 166, 228, WHITE, b"Auf dem Ger\xe4t\0");
    label!(ui, 26, 263, SOFT, b"Netzwerk\0");
    ui.label(
        ui.w - 166,
        263,
        MINT,
        match get(ui.d + NETWORK) {
            3 => ptr!(b"Mac-WLAN\0"),
            2 => ptr!(b"WLAN\0"),
            1 => ptr!(b"VirtIO Net\0"),
            _ => ptr!(b"Offline\0"),
        },
    );
    label!(ui, 26, 298, SOFT, b"LumaFS\0");
    ui.label(
        ui.w - 166,
        298,
        WHITE,
        if get(ui.d + IS_SEALED) != 0 {
            ptr!(b"Verschl\xfcsselt\0")
        } else if get(ui.d + ONLINE) != 0 {
            ptr!(b"32 MiB\0")
        } else {
            ptr!(b"RAM\0")
        },
    );
    label!(
        ui,
        26,
        ui.h - 46,
        WHITE,
        b"Virtuelle Maschine   /   ARM64\0"
    );
}
fn help(ui: &App) {
    if ui.key(13) || ui.hit(ui.w - 194, ui.h - 64, 170, 40) {
        ui.request(LAUNCH, LUMA, 0);
    }
    if ui.ev != DRAW {
        return;
    }
    ui.title(26, 83, WHITE, ptr!(b"Erste Schritte\0"));
    label!(
        ui,
        26,
        131,
        SOFT,
        b"Unten findest du deine Apps. Oben wechselst du\0"
    );
    label!(ui, 26, 155, SOFT, b"zwischen Studio, Code und Modelle.\0");
    label!(
        ui,
        26,
        197,
        WHITE,
        b"Ziehe ein Fenster an der Titelleiste. Unten rechts\0"
    );
    label!(
        ui,
        26,
        221,
        WHITE,
        b"kannst du die Gr\xf6\xdfe ver\xe4ndern.\0"
    );
    label!(ui, 26, 263, PEACH, b"Frag Luma zum Beispiel\0");
    label!(ui, 26, 287, WHITE, b"Erstelle ein Projekt Aurora\0");
    ui.button(ui.w - 194, ui.h - 64, 170, ptr!(b"Luma \xf6ffnen\0"), true);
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
