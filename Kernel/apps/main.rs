//! LumaOS 0.8. Ein gemeinsames schreibgeschütztes Programm, sechs getrennte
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
const INK: u64 = 0x10232b;
const LIT: u64 = 0x22414a;
const LINE: u64 = 0x36545b;
const WHITE: u64 = 0xf3f7f6;
const SOFT: u64 = 0xaac6c8;
const PEACH: u64 = 0xffac7b;
const MINT: u64 = 0x7de2bb;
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
        let size = min(len, TEXT_BYTES);
        if size == 0 {
            return;
        }
        let cmd = self.record(LABEL, x, y, c, size);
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
        self.text(x, y, c, p, string(p));
    }
    fn num(&self, x: u64, y: u64, c: u64, n: u64) {
        self.record(NUMBER, x, y, c, n);
    }
    fn panel(&self, x: u64, y: u64, w: u64, h: u64, r: u64, c: u64) {
        self.record(PANEL, x, y, c, w | (h << 16) | (r << 32));
    }
    fn button(&self, x: u64, y: u64, w: u64, p: u64, hot: bool) {
        self.panel(x, y, w, 40, 11, if hot { PEACH } else { LIT });
        self.label(
            x + div(w - 12 * string(p), 2),
            y + 13,
            if hot { INK } else { WHITE },
            p,
        );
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
            self.text(x, y + row * 23, WHITE, p + i, j - i);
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
            ptr!(b"Ungespeichert  /  Strg+S\0")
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
fn assistant(ui: &App) {
    let mut e = Editor::new(ui, 128);
    let foot = ui.h - 64;
    let s = ui.s;
    let result = s + 32;
    let output = ui.d + 16384;
    let mut choice = get(s + 40);
    if ui.ev == REPLY {
        set(result, ui.a);
        choice = ui.b;
    } else if ui.hit(24, foot, 110, 40) {
        e.clear();
        set(result, 0);
        choice = 0;
    } else if ui.key(135) {
        e.clear();
        let p = ptr!(b"status\0");
        while e.len < 6 {
            e.edit(byte(p + e.len));
        }
        ui.request(GENERATE, 0, e.len);
        choice = 0;
    } else if ui.key(13) || ui.hit(ui.w - 176, foot, 152, 40) {
        if e.len > 0 {
            ui.request(GENERATE, 0, e.len);
            choice = 0;
        }
    } else if ui.hit(ui.w - 362, foot, 174, 40) || ui.key(134) {
        if choice >= 1 && choice <= 4 {
            ui.request(LAUNCH, choice, 0);
            e.clear();
            choice = 0;
            set(result, 0);
        } else if e.len > 0 && e.len <= 64 {
            ui.request(CLASSIFY, 0, e.len);
        }
    } else if ui.ev == KEY {
        if e.edit(ui.a) {
            choice = 0;
            set(result, 0);
        }
    } else if ui.hit(36, 131, ui.w - 72, 92) {
        e.click(ui.a - 36, ui.b - 131, 4);
    } else if ui.ev == DRAW {
        if get(ui.d + IS_GGUF) != 0 {
            label!(ui, 26, 79, MINT, b"Systemagent  /  GGUF  /  Lokal\0");
        } else {
            label!(ui, 26, 79, MINT, b"Systemagent  /  LumaLM  /  Lokal\0");
        }
        let job = get(ui.d + JOB);
        if job != 0 {
            if job == 1 || job == 5 {
                ui.num(ui.w - 46, 79, PEACH, get(ui.d + PROGRESS));
            }
            ui.label(
                ui.w - 120,
                79,
                PEACH,
                match job {
                    5 => ptr!(b"Plan\0"),
                    1 => ptr!(b"Wache\0"),
                    2 => ptr!(b"Entwurf\0"),
                    3 => ptr!(b"Fertig\0"),
                    _ => ptr!(b"Pruefen\0"),
                },
            );
        }
        ui.panel(24, 111, ui.w - 48, 108, 12, 0x0b1e26);
        if e.len == 0 {
            label!(ui, 42, 131, SOFT, b"Frage oder Auftrag eingeben ...\0");
        }
        e.paint(ui, 36, 131, 4);
        let n = get(result);
        if get(ui.d + BUSY) != 0 {
            label!(ui, 26, 244, PEACH, b"Lokale Berechnung ...\0");
            label!(ui, 26, 279, SOFT, b"Der Desktop wartet auf das Modell.\0");
        } else if choice != 0 {
            label!(ui, 26, 244, SOFT, b"Vorschlag\0");
            let name = match choice {
                1 => ptr!(b"Notizen\0"),
                2 => ptr!(b"System\0"),
                3 => ptr!(b"Hilfe\0"),
                4 => ptr!(b"Dateien\0"),
                _ => ptr!(b"Keine passende App\0"),
            };
            ui.label(174, 244, WHITE, name);
        } else if n > 0 && n <= 256 {
            label!(ui, 26, 244, PEACH, b"Luma\0");
            ui.wrap(26, 274, output, n, div(foot - 278, 23));
        } else if n > 256 {
            label!(
                ui,
                26,
                245,
                PEACH,
                b"Keine Antwort. Frage anders formulieren.\0"
            );
        } else {
            label!(ui, 26, 248, WHITE, b"Enter   Auftrag ausfuehren\0");
            label!(ui, 26, 288, SOFT, b"F7      Eine App vorschlagen\0");
            label!(ui, 26, 328, SOFT, b"F8      Systemstatus abrufen\0");
            if e.len == 0 {
                label!(ui, 26, 371, PEACH, b"ziel Atlas Was ist ein Kernel?\0");
            }
            if e.len > 64 {
                label!(ui, 26, 365, PEACH, b"App-Suche bis 64 Zeichen\0");
            }
        }
        ui.button(24, foot, 110, ptr!(b"Leeren\0"), false);
        ui.button(
            ui.w - 362,
            foot,
            174,
            if choice > 0 && choice <= 4 {
                ptr!(b"App starten\0")
            } else {
                ptr!(b"App suchen\0")
            },
            false,
        );
        ui.button(ui.w - 176, foot, 152, ptr!(b"Ausfuehren\0"), true);
    }
    set(s + 40, choice);
    e.persist(ui);
}
fn info(ui: &App) {
    if ui.ev != DRAW {
        return;
    }
    label!(ui, 26, 88, WHITE, b"LumaOS 0.8\0");
    label!(ui, 26, 132, MINT, b"ARM64     4 Kerne     VirtIO\0");
    ui.panel(26, 166, ui.w - 52, 1, 0, LINE);
    label!(ui, 26, 193, SOFT, b"Freie 4-KiB-Seiten\0");
    ui.num(ui.w - 166, 193, WHITE, get(ui.d + FREE));
    label!(ui, 26, 228, SOFT, b"Desktop-Prozesse\0");
    label!(ui, ui.w - 166, 228, WHITE, b"6 x EL0\0");
    label!(ui, 26, 263, SOFT, b"Netzwerk\0");
    ui.label(
        ui.w - 166,
        263,
        MINT,
        match get(ui.d + NETWORK) {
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
            ptr!(b"256 MiB\0")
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
        b"VirtIO   Tastatur / Maus / Block\0"
    );
}
fn help(ui: &App) {
    if ui.key(13) || ui.hit(ui.w - 194, ui.h - 64, 170, 40) {
        ui.request(LAUNCH, LUMA, 0);
    }
    if ui.ev != DRAW {
        return;
    }
    label!(
        ui,
        26,
        82,
        WHITE,
        b"Ecke unten rechts ziehen zum Skalieren.\0"
    );
    label!(ui, 26, 122, SOFT, b"Tab       Fenster wechseln\0");
    label!(ui, 26, 156, SOFT, b"Esc       Fenster ausblenden\0");
    label!(ui, 26, 190, SOFT, b"Strg+S    Text speichern\0");
    label!(ui, 26, 224, SOFT, b"F6        Arbeitsflaeche wechseln\0");
    label!(ui, 26, 258, SOFT, b"F8        Systemstatus in Luma\0");
    label!(ui, 26, 292, SOFT, b"F9        Web und lokale HTML-Seiten\0");
    ui.button(ui.w - 194, ui.h - 64, 170, ptr!(b"Luma oeffnen\0"), true);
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
