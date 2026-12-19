//! Fenster, Arbeitsflächen und Eingabe in EL1. Nur die Inferenz wechselt zu EL0.
//! Das Modell liefert eine Kategorie. Ausschließlich der Nutzer öffnet die App.
mod editor;
use self::editor::Editor;
use crate::display::{HEIGHT, WIDTH};
use crate::memory::{Frames, SYSTEM};
use crate::paint::*;
use crate::{input, lumafs, tasks};
const W: u64 = 568;
const H: u64 = 378;
const NOTES: u64 = 1;
const SYSTEM_APP: u64 = 2;
const HELP: u64 = 3;
const FILES: u64 = 4;
const LUMA: u64 = 5;
const NONE: u64 = 0;
const UNKNOWN: u64 = 6;
struct Window {
    x: u64,
    y: u64,
    desk: u64,
    order: u64,
}
impl Window {
    fn new(x: u64, y: u64) -> Self {
        Self {
            x,
            y,
            desk: 0,
            order: 0,
        }
    }
}
struct Desktop {
    notes: Window,
    system: Window,
    help: Window,
    files: Window,
    agent: Window,
    desk: u64,
    serial: u64,
    drag: u64,
    dx: u64,
    dy: u64,
    mx: u64,
    my: u64,
    down: bool,
    query: Editor,
    note: Editor,
    choice: u64,
    persistent: bool,
    failed: bool,
    free: u64,
}
fn name(id: u64) -> u64 {
    match id {
        NOTES => b"Notizen\0" as *const _ as u64,
        SYSTEM_APP => b"System\0" as *const _ as u64,
        HELP => b"Hilfe\0" as *const _ as u64,
        FILES => b"Dateien\0" as *const _ as u64,
        _ => b"Luma\0" as *const _ as u64,
    }
}
fn dock(i: u64) -> u64 {
    match i {
        0 => LUMA,
        1 => FILES,
        2 => NOTES,
        3 => SYSTEM_APP,
        _ => HELP,
    }
}
fn inside(x: u64, y: u64, a: u64, b: u64, w: u64, h: u64) -> bool {
    x >= a && x < a + w && y >= b && y < b + h
}
fn clamp(coord: u64, offset: u64, lo: u64, hi: u64) -> u64 {
    if coord < lo + offset {
        lo
    } else if coord > hi + offset {
        hi
    } else {
        coord - offset
    }
}
impl Desktop {
    fn window(&self, id: u64) -> &Window {
        match id {
            NOTES => &self.notes,
            SYSTEM_APP => &self.system,
            HELP => &self.help,
            FILES => &self.files,
            _ => &self.agent,
        }
    }
    fn edit_window(&mut self, id: u64) -> &mut Window {
        match id {
            NOTES => &mut self.notes,
            SYSTEM_APP => &mut self.system,
            HELP => &mut self.help,
            FILES => &mut self.files,
            _ => &mut self.agent,
        }
    }
    fn front(&self) -> u64 {
        let mut n = 1u64;
        let mut order = 0u64;
        let mut result = NONE;
        while n <= 5 {
            let win = self.window(n);
            if win.desk == self.desk && win.order > order {
                order = win.order;
                result = n;
            }
            n = n + 1;
        }
        result
    }
    fn after(&self, order: u64) -> u64 {
        let mut n = 1u64;
        let mut id = NONE;
        let mut best = self.serial + 1;
        while n <= 5 {
            let win = self.window(n);
            if win.desk == self.desk && win.order > order && win.order < best {
                best = win.order;
                id = n;
            }
            n = n + 1;
        }
        id
    }
    fn raise(&mut self, id: u64) {
        if id == NONE || id > 5 {
            return;
        }
        self.serial = self.serial + 1;
        let desk = self.desk;
        let serial = self.serial;
        let win = self.edit_window(id);
        win.desk = desk;
        win.order = serial;
        say!(b"WM OPEN id=\0");
        crate::hex(id);
        crate::newline();
    }
    fn close(&mut self, id: u64) {
        if id == NONE {
            return;
        }
        self.edit_window(id).order = 0;
        self.drag = NONE;
        say!(b"WM CLOSE id=\0");
        crate::hex(id);
        crate::newline();
    }
    fn switch(&mut self, desk: u64) {
        self.desk = desk;
        self.drag = NONE;
        say!(b"WM SPACE id=\0");
        crate::hex(desk);
        crate::newline();
    }
    fn submit(&mut self, frames: &mut Frames, kernel: u64) {
        if self.choice > 0 && self.choice <= 4 {
            let id = self.choice;
            self.choice = NONE;
            self.query.clear();
            self.raise(id);
        } else if self.query.len > 0 {
            let id = tasks::infer(frames, kernel, self.query.data, self.query.len);
            self.choice = if id > 0 && id <= 4 { id } else { UNKNOWN };
            say!(b"WM INTENT id=\0");
            crate::hex(id);
            crate::newline();
        }
    }
    fn save(&mut self) {
        if self.persistent && lumafs::save_note(self.note.data, self.note.len) {
            self.failed = false;
            self.note.dirty = false;
            say!(b"WM SAVED bytes=\0");
            crate::hex(self.note.len);
            crate::newline();
        } else {
            self.failed = true;
            self.persistent = lumafs::persistent();
        }
    }
    fn key(&mut self, k: u64, frames: &mut Frames, kernel: u64) {
        let f = self.front();
        match k {
            128 => self.raise(HELP),
            129 => self.raise(NOTES),
            130 => self.raise(SYSTEM_APP),
            131 => self.raise(FILES),
            132 => self.raise(LUMA),
            133 => self.switch(if self.desk == 3 { 1 } else { self.desk + 1 }),
            9 => self.raise(self.after(0)),
            27 => self.close(f),
            _ => match f {
                LUMA => {
                    if k == 13 {
                        self.submit(frames, kernel);
                    } else if self.query.edit(k) {
                        self.choice = NONE;
                    }
                }
                NOTES => {
                    if k == 19 {
                        self.save();
                    } else {
                        self.note.edit(k);
                    }
                }
                FILES => {
                    if k == 13 {
                        self.raise(NOTES);
                    }
                }
                HELP => {
                    if k == 13 {
                        self.raise(LUMA);
                    }
                }
                _ => {}
            },
        }
    }
    fn click(&mut self, frames: &mut Frames, kernel: u64) {
        let x = self.mx;
        let y = self.my;
        if inside(x, y, 470, 16, 420, 46) {
            self.switch(1 + div(x - 470, 140));
            return;
        }
        if inside(x, y, 18, 235, 66, 280) {
            self.raise(dock(div(y - 235, 56)));
            return;
        }
        let mut z = 0u64;
        let mut id = NONE;
        let mut i = 1u64;
        while i <= 5 {
            let win = self.window(i);
            if win.desk == self.desk && win.order > z && inside(x, y, win.x, win.y, W, H) {
                z = win.order;
                id = i;
            }
            i = i + 1;
        }
        if id == NONE {
            return;
        }
        let a = x - self.window(id).x;
        let b = y - self.window(id).y;
        if b < 54 && a >= W - 56 {
            self.close(id);
            return;
        }
        if self.front() != id {
            self.raise(id);
        }
        if b < 54 && a >= W - 135 {
            let win = self.edit_window(id);
            win.x = if a < W - 95 { 126 } else { 755 };
            win.y = 174;
            say!(b"WM SNAP x=\0");
            crate::hex(win.x);
            crate::newline();
            return;
        }
        if b < 54 {
            self.drag = id;
            self.dx = a;
            self.dy = b;
            return;
        }
        let button = inside(a, b, 362, 308, 182, 46);
        match id {
            LUMA => {
                if button {
                    self.submit(frames, kernel);
                } else if inside(a, b, 36, 176, 496, 50) {
                    self.query.click(a - 36, b - 176, 2);
                } else if inside(a, b, 26, 308, 112, 46) {
                    self.query.clear();
                    self.choice = NONE;
                }
            }
            NOTES => {
                if button {
                    self.save();
                } else if inside(a, b, 36, 80, 496, 207) {
                    self.note.click(a - 36, b - 80, 9);
                }
            }
            FILES => {
                if button || inside(a, b, 24, 118, 520, 46) {
                    self.raise(NOTES);
                }
            }
            HELP => {
                if button {
                    self.raise(LUMA);
                }
            }
            _ => {}
        }
    }
    fn pointer_event(&mut self, e: u64, frames: &mut Frames, kernel: u64) -> bool {
        self.mx = ((e & 65535) * WIDTH) >> 15;
        self.my = (((e >> 16) & 65535) * HEIGHT) >> 15;
        let down = (e >> 32) & 1 != 0;
        let mut changed = false;
        if down && !self.down {
            self.click(frames, kernel);
            changed = true;
        } else if self.drag != NONE {
            let x = clamp(self.mx, self.dx, 100, WIDTH - W - 12);
            let y = clamp(self.my, self.dy, 77, HEIGHT - H - 40);
            let w = self.edit_window(self.drag);
            w.x = x;
            w.y = y;
            changed = true;
            if !down {
                say!(b"WM MOVE x=\0");
                crate::hex(x);
                say!(b" y=\0");
                crate::hex(y);
                crate::newline();
                self.drag = NONE;
            }
        }
        self.down = down;
        changed
    }
    fn draw(&self) {
        begin();
        panel(18, 16, 177, 46, 16, INK);
        label!(40, 32, WHITE, b"LumaOS\0");
        label!(128, 32, PEACH, b"0.4\0");
        panel(470, 16, 420, 46, 16, INK);
        panel(475 + (self.desk - 1) * 140, 20, 130, 38, 12, LIT);
        rect(515 + (self.desk - 1) * 140, 56, 48, 3, PEACH);
        label!(486, 32, WHITE, b"01 Studio\0");
        label!(639, 32, WHITE, b"02 Code\0");
        label!(762, 32, WHITE, b"03 Modelle\0");
        panel(1106, 16, 236, 46, 16, INK);
        panel(1123, 34, 10, 10, 5, MINT);
        label!(1146, 32, WHITE, b"Lokal  /  ARM64\0");
        panel(18, 228, 66, 294, 19, INK);
        let front = self.front();
        let mut i = 0u64;
        while i < 5 {
            let n = dock(i);
            let y = 235 + 56 * i;
            if n == front {
                panel(26, y + 4, 50, 48, 12, LINE);
            }
            let win = self.window(n);
            if win.order != 0 && win.desk == self.desk {
                panel(20, y + 18, 4, 20, 2, PEACH);
            }
            symbol(39, y + 16, n);
            i = i + 1;
        }
        let mut id = self.after(0);
        while id != NONE {
            let win = self.window(id);
            self.draw_window(id, win.x, win.y, id == front);
            id = self.after(win.order);
        }
        label!(
            32,
            727,
            SOFT,
            b"F1 Hilfe     F2 Notizen     F3 System     F4 Dateien     F5 Luma     F6 Wechseln\0"
        );
        if self.persistent {
            label!(1160, 727, MINT, b"LumaFS aktiv\0");
        } else {
            label!(1160, 727, PEACH, b"Nur im RAM\0");
        }
        present();
    }
    fn draw_window(&self, id: u64, x: u64, y: u64, active: bool) {
        panel(x + 4, y + 7, W, H, 21, 0x0b1c22);
        panel(x, y, W, H, 21, if active { 0x709195 } else { LINE });
        panel(
            x + 1,
            y + 1,
            W - 2,
            H - 2,
            20,
            if active { CARD } else { INK },
        );
        symbol(x + 21, y + 15, id);
        text(x + 58, y + 21, name(id), WHITE, 2);
        if active {
            rect(x + 58, y + 51, 54, 3, PEACH);
        }
        panel(x + 441, y + 11, 32, 32, 10, LIT);
        panel(x + 481, y + 11, 32, 32, 10, LIT);
        panel(x + 521, y + 11, 32, 32, 10, LIT);
        label!(x + 452, y + 20, SOFT, b"<\0");
        label!(x + 492, y + 20, SOFT, b">\0");
        label!(x + 532, y + 19, WHITE, b"x\0");
        rect(x + 1, y + 54, W - 2, 1, LINE);
        let a = x + 26;
        if id == LUMA {
            text(
                a,
                y + 83,
                b"Was brauchst du?\0" as *const _ as u64,
                WHITE,
                3,
            );
            label!(a, y + 125, MINT, b"Lokales Modell  /  EL0  /  Offline\0");
            panel(x + 24, y + 158, 520, 78, 12, INK);
            if self.query.len == 0 {
                label!(x + 42, y + 177, SOFT, b"Zeig mir meine Dateien\0");
            }
            self.query.paint(x + 36, y + 177, 2, active);
            if self.choice == UNKNOWN {
                label!(a, y + 264, PEACH, b"Unklar. Bitte anders formulieren.\0");
            } else if self.choice == NONE {
                label!(a, y + 264, SOFT, b"Du entscheidest, welche App startet.\0");
            } else {
                label!(a, y + 264, SOFT, b"Vorschlag\0");
                text(x + 158, y + 264, name(self.choice), WHITE, 2);
            }
            panel(x + 26, y + 308, 112, 46, 12, LIT);
            label!(x + 46, y + 324, WHITE, b"Leeren\0");
            button(x, y);
            if self.choice > 0 && self.choice <= 4 {
                label!(x + 392, y + 324, INK, b"App starten\0");
            } else {
                label!(x + 393, y + 324, INK, b"Vorschlagen\0");
            }
        } else if id == NOTES {
            panel(x + 24, y + 68, 520, 222, 12, INK);
            if self.note.len == 0 {
                label!(x + 42, y + 80, SOFT, b"Deine Notiz ...\0");
            }
            self.note.paint(x + 36, y + 80, 9, active);
            if self.note.len == 4096 {
                label!(x + 300, y + 21, PEACH, b"4096 / 4096\0");
            }
            if self.failed {
                label!(a, y + 324, PEACH, b"Speichern fehlgeschlagen\0");
            } else if !self.persistent {
                label!(a, y + 324, PEACH, b"Nur im Arbeitsspeicher\0");
            } else if self.note.dirty {
                label!(a, y + 324, PEACH, b"Ungespeichert  /  Strg+S\0");
            } else {
                label!(a, y + 324, MINT, b"NOTE.TXT  /  Gespeichert\0");
            }
            button(x, y);
            label!(x + 400, y + 324, INK, b"Speichern\0");
        } else if id == FILES {
            label!(a, y + 82, MINT, b"LumaFS   /   32 MiB\0");
            label!(x + 421, y + 82, SOFT, b"Bytes\0");
            panel(x + 24, y + 118, 520, 46, 10, LIT);
            file(x, y + 134, b"NOTE.TXT\0" as *const _ as u64, 8);
            file(x, y + 174, b"WEIGHTS.BIN\0" as *const _ as u64, 11);
            file(x, y + 207, b"MODEL.IDX\0" as *const _ as u64, 9);
            file(x, y + 240, b"README.TXT\0" as *const _ as u64, 10);
            if self.persistent {
                file(x, y + 273, b"LUMA.SYS\0" as *const _ as u64, 8);
            }
            button(x, y);
            label!(x + 382, y + 324, INK, b"Notiz oeffnen\0");
        } else if id == SYSTEM_APP {
            text(a, y + 84, b"LumaOS 0.4\0" as *const _ as u64, WHITE, 3);
            label!(a, y + 136, MINT, b"ARM64     4 Kerne     8 GiB RAM\0");
            rect(a, y + 176, 515, 1, LINE);
            label!(a, y + 204, SOFT, b"Freie 4-KiB-Seiten\0");
            number(x + 407, y + 204, self.free, WHITE);
            label!(a, y + 239, SOFT, b"Modellspeicher\0");
            label!(x + 407, y + 239, WHITE, b"4 GiB Pool\0");
            label!(a, y + 274, SOFT, b"Netzwerk\0");
            label!(x + 407, y + 274, MINT, b"Offline\0");
            label!(a, y + 324, WHITE, b"VirtIO    Tastatur / Maus / Block\0");
        } else {
            label!(
                a,
                y + 88,
                WHITE,
                b"Titelleiste ziehen, um Fenster zu bewegen.\0"
            );
            label!(a, y + 132, SOFT, b"Tab       Fenster wechseln\0");
            label!(a, y + 167, SOFT, b"Esc       Fenster ausblenden\0");
            label!(a, y + 202, SOFT, b"Strg+S    Notiz auf LumaFS speichern\0");
            label!(a, y + 237, SOFT, b"F6        Arbeitsflaeche wechseln\0");
            label!(a, y + 272, SOFT, b"Enter     Vorschlag / App starten\0");
            button(x, y);
            label!(x + 389, y + 324, INK, b"Luma oeffnen\0");
        }
    }
}
fn file(x: u64, y: u64, path: u64, len: u64) {
    let size = lumafs::file_length(path, len);
    text(x + 39, y, path, WHITE, 2);
    if size == 0 {
        label!(x + 421, y, PEACH, b"RAM\0");
    } else {
        number(x + 421, y, size, SOFT);
    }
}
fn button(x: u64, y: u64) {
    panel(x + 362, y + 308, 182, 46, 12, PEACH);
}

// Mit maskierten IRQs aus WFI zurückkehren. Die lokale Timerleitung vor
// jedem EL0-Wechsel wieder deaktivieren und den Pending-Zustand löschen.
fn idle() {
    unsafe {
        asm!("mrs x9, cntfrq_el0","lsr x9,x9,#8","msr cntp_tval_el0,x9",
             "mov x9,#1","msr cntp_ctl_el0,x9","isb","wfi",
             "mov x9,#2","msr cntp_ctl_el0,x9","isb",
             "mov w9,#0x40000000","str w9,[{0}]","dsb sy",
             in(reg)0x08000280u64,out("x9") _,options(nostack));
    }
}
pub fn run(frames: &mut Frames, kernel: u64) -> ! {
    let count = input::init();
    let data = frames.need(SYSTEM);
    let query = frames.need(SYSTEM);
    let disk = lumafs::persistent();
    let size = if disk {
        lumafs::load_note(data, 4096)
    } else {
        0u64
    };
    let mut ui = Desktop {
        notes: Window::new(629, 213),
        system: Window::new(551, 126),
        help: Window::new(428, 173),
        files: Window::new(667, 151),
        agent: Window::new(137, 176),
        desk: 1,
        serial: 0,
        drag: 0,
        dx: 0,
        dy: 0,
        mx: 798,
        my: 551,
        down: false,
        note: Editor::new(data, size, 4096),
        query: Editor::new(query, 0, 64),
        choice: 0,
        persistent: disk,
        failed: false,
        free: frames.free,
    };
    wallpaper();
    ui.raise(LUMA);
    ui.draw();
    pointer(ui.mx, ui.my, true);
    say!(b"READY desktop devices=\0");
    crate::hex(count);
    say!(b" bytes=\0");
    crate::hex(size);
    crate::newline();
    loop {
        let mut n = 0u64;
        let mut dirty = false;
        let x = ui.mx;
        let y = ui.my;
        while n < 32 {
            let e = input::poll();
            if e == 0 {
                break;
            }
            if e >> 63 != 0 {
                if ui.pointer_event(e, frames, kernel) {
                    dirty = true;
                }
            } else {
                ui.key(e, frames, kernel);
                dirty = true;
            }
            n = n + 1;
        }
        if n == 0 {
            idle();
        } else {
            if dirty {
                ui.draw();
            } else {
                pointer(x, y, false);
            }
            pointer(ui.mx, ui.my, true);
        }
    }
}
