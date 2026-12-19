//! Der Fenstermanager verwaltet Geometrie, Fokus und den Bildschirm in EL1.
//! Jede Anwendung verarbeitet Ereignisse und erzeugt Zeichenaufträge in EL0.
mod service;
use crate::app_abi::*;
use crate::display::{HEIGHT, WIDTH};
use crate::memory::Frames;
use crate::paint::*;
use crate::program::Program;
use crate::{input, lumafs};
const NONE: u64 = 0;
const APPS_X: u64 = 284;
const APPS_Y: u64 = 696;
const PITCH: u64 = 132;
const WORK_BOTTOM: u64 = 685;

fn minw(id: u64) -> u64 {
    if id == FILES {
        600
    } else {
        560
    }
}
fn minh(id: u64) -> u64 {
    if id == LUMA {
        524
    } else if id == WEB {
        508
    } else if id == FILES {
        488
    } else {
        390
    }
}
fn bound(value: u64, lo: u64, hi: u64) -> u64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}
struct Window {
    x: u64,
    y: u64,
    w: u64,
    h: u64,
    desk: u64,
    order: u64,
    proc: Program,
    failed: bool,
    old_x: u64,
    old_y: u64,
    old_w: u64,
    old_h: u64,
}
impl Window {
    fn new(frames: &mut Frames, kernel: u64, id: u64, x: u64, y: u64, w: u64, h: u64) -> Self {
        Self {
            x,
            y,
            w,
            h,
            desk: 0,
            order: 0,
            proc: Program::create(frames, kernel, if id == WEB { WEB_PROCESS } else { id }),
            failed: false,
            old_x: 0,
            old_y: 0,
            old_w: 0,
            old_h: 0,
        }
    }
    fn maximize(&mut self) {
        if self.old_w == 0 {
            self.old_x = self.x;
            self.old_y = self.y;
            self.old_w = self.w;
            self.old_h = self.h;
            self.x = 110;
            self.y = 76;
            self.w = 1220;
            self.h = WORK_BOTTOM - 76;
        } else {
            self.x = self.old_x;
            self.y = self.old_y;
            self.w = self.old_w;
            self.h = self.old_h;
            self.old_w = 0;
        }
    }
}
struct Desktop {
    notes: Window,
    system: Window,
    help: Window,
    files: Window,
    agent: Window,
    web: Window,
    desk: u64,
    serial: u64,
    drag: u64,
    dx: u64,
    dy: u64,
    mx: u64,
    my: u64,
    down: bool,
    resizing: bool,
    document: u64,
    offset: u64,
    folder: u64,
    clip: u64,
    source: u64,
}
fn name(id: u64) -> u64 {
    match id {
        NOTES => b"Notizen\0" as *const _ as u64,
        SYSTEM_APP => b"System\0" as *const _ as u64,
        HELP => b"Hilfe\0" as *const _ as u64,
        FILES => b"Dateien\0" as *const _ as u64,
        WEB => b"Web\0" as *const _ as u64,
        _ => b"Luma\0" as *const _ as u64,
    }
}
fn dock(i: u64) -> u64 {
    match i {
        0 => LUMA,
        1 => FILES,
        2 => NOTES,
        3 => WEB,
        4 => SYSTEM_APP,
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
            WEB => &self.web,
            _ => &self.agent,
        }
    }
    fn edit_window(&mut self, id: u64) -> &mut Window {
        match id {
            NOTES => &mut self.notes,
            SYSTEM_APP => &mut self.system,
            HELP => &mut self.help,
            FILES => &mut self.files,
            WEB => &mut self.web,
            _ => &mut self.agent,
        }
    }
    fn front(&self) -> u64 {
        let mut n = 1u64;
        let mut order = 0u64;
        let mut result = NONE;
        while n <= WEB {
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
        while n <= WEB {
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
        if id == NONE || id > WEB {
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
    fn show_project(&mut self) {
        // Das erste Projekt erhält ein Fenster neben der Antwort.
        // Manuelle Fensteranordnungen bleiben bei Folgeaufträgen erhalten.
        if self.files.order == 0
            && self.files.old_w == 0
            && self.agent.old_w == 0
            && self.agent.x == 133
            && self.agent.y == 129
            && self.agent.w == 620
            && self.agent.h == 526
            && self.files.x == 446
            && self.files.y == 113
            && self.files.w == 776
            && self.files.h == 520
        {
            self.agent.x = 41;
            self.files.x = 679;
            self.files.y = self.agent.y;
            self.files.w = 640;
            self.files.h = self.agent.h;
        }
        self.raise(FILES);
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
    fn key(&mut self, k: u64, frames: &mut Frames, kernel: u64) {
        let f = self.front();
        match k {
            128 => self.raise(HELP),
            129 => self.raise(NOTES),
            130 => self.raise(SYSTEM_APP),
            131 => self.raise(FILES),
            136 => self.raise(WEB),
            137 => crate::agent::stop(),
            139 => crate::wifi::disconnect(),
            132 => self.raise(LUMA),
            133 => self.switch(if self.desk == 3 { 1 } else { self.desk + 1 }),
            138 => {
                if f != 0 {
                    self.edit_window(f).maximize();
                }
            }
            9 => self.raise(self.after(0)),
            27 => {
                if f == FILES
                    && unsafe { crate::memory::read(self.files.proc.page(0) + MODAL) } != 0
                {
                    self.dispatch(f, KEY, k, 0, frames, kernel);
                } else {
                    self.close(f);
                }
            }
            _ => self.dispatch(f, KEY, k, 0, frames, kernel),
        }
    }
    fn click(&mut self, frames: &mut Frames, kernel: u64) {
        let x = self.mx;
        let y = self.my;
        if inside(x, y, 470, 16, 420, 46) {
            self.switch(1 + div(x - 470, 140));
            return;
        }
        if inside(
            x,
            y,
            if local_minute() < 1440 { 1090 } else { 1184 },
            18,
            if local_minute() < 1440 { 248 } else { 154 },
            46,
        ) {
            self.raise(SYSTEM_APP);
            return;
        }
        if inside(x, y, 22, 18, 142, 46) {
            self.raise(LUMA);
            return;
        }
        if inside(x, y, APPS_X, APPS_Y, PITCH * WEB, 50) {
            self.raise(dock(div(x - APPS_X, PITCH)));
            return;
        }
        let mut z = 0u64;
        let mut id = NONE;
        let mut i = 1u64;
        while i <= WEB {
            let win = self.window(i);
            if win.desk == self.desk && win.order > z && inside(x, y, win.x, win.y, win.w, win.h) {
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
        let w = self.window(id).w;
        let h = self.window(id).h;
        if b < 54 && a >= w - 56 {
            self.close(id);
            return;
        }
        if self.front() != id {
            self.raise(id);
        }
        if b < 54 && a >= w - 95 {
            self.edit_window(id).maximize();
            say!(b"WM MAX\r\n\0");
            return;
        }
        if b < 54 && a >= w - 175 {
            let win = self.edit_window(id);
            win.old_w = 0;
            win.w = 600;
            win.h = bound(488, minh(id), 630);
            win.x = if a < w - 135 { 110 } else { WIDTH - 22 - win.w };
            win.y = 153;
            say!(b"WM SNAP x=\0");
            crate::hex(win.x);
            crate::newline();
            return;
        }
        self.resizing = a + 28 >= w && b + 28 >= h;
        if b < 54 || self.resizing {
            self.drag = id;
            self.dx = if self.resizing { w - a } else { a };
            self.dy = if self.resizing { h - b } else { b };
            return;
        }
        self.dispatch(id, CLICK, a, b, frames, kernel);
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
            let id = self.drag;
            let mx = self.mx;
            let my = self.my;
            let dx = self.dx;
            let dy = self.dy;
            let resize = self.resizing;
            let win = self.edit_window(id);
            win.old_w = 0;
            if resize {
                let w = if mx < win.x { 0u64 } else { mx - win.x + dx };
                let h = if my < win.y { 0u64 } else { my - win.y + dy };
                win.w = bound(w, minw(id), bound(WIDTH - 18 - win.x, minw(id), 1220));
                win.h = bound(h, minh(id), bound(WORK_BOTTOM - win.y, minh(id), 630));
            } else {
                win.x = clamp(mx, dx, 18, WIDTH - win.w - 18);
                win.y = clamp(my, dy, 76, WORK_BOTTOM - win.h);
            }
            changed = true;
            if !down {
                if resize {
                    say!(b"WM RESIZE w=\0");
                    crate::hex(win.w);
                    say!(b" h=\0");
                    crate::hex(win.h);
                } else {
                    say!(b"WM MOVE x=\0");
                    crate::hex(win.x);
                    say!(b" y=\0");
                    crate::hex(win.y);
                }
                crate::newline();
                self.drag = NONE;
            }
        }
        self.down = down;
        changed
    }
    fn draw(&mut self, free: u64) {
        begin();
        glass(22, 18, 142, 46, 22, 0x0b3034, 170);
        emblem(40, 29, 0, INK);
        label!(76, 34, INK, b"LumaOS\0");
        glass(470, 16, 420, 48, 24, 0xf6faf7, 115);
        panel(476 + (self.desk - 1) * 140, 22, 128, 36, 18, INK);
        let mut i = 0u64;
        while i < 3 {
            centered(
                470 + i * 140,
                33,
                140,
                match i {
                    0 => b"Studio\0" as *const _ as u64,
                    1 => b"Code\0" as *const _ as u64,
                    _ => b"Modelle\0" as *const _ as u64,
                },
                if i + 1 == self.desk { PEACH } else { WHITE },
            );
            i = i + 1;
        }
        let minute = local_minute();
        let has_clock = minute < 1440;
        let left = if has_clock { 1090 } else { 1184 };
        glass(left, 18, 1338 - left, 46, 23, 0xf6faf7, 142);
        let net = crate::browser::network();
        panel(left + 19, 37, 8, 8, 4, if net != 0 { MINT } else { SOFT });
        let status = if net == 2 {
            b"WLAN\0" as *const _ as u64
        } else if net == 3 {
            b"Mac-WLAN\0" as *const _ as u64
        } else if net == 1 {
            b"Netzwerk\0" as *const _ as u64
        } else {
            b"Offline\0" as *const _ as u64
        };
        centered(left + 30, 34, 116, status, WHITE);
        if has_clock {
            rect(1241, 31, 1, 20, 0xaabdbc);
            let hh = div(minute, 60);
            let mm = minute - hh * 60;
            digit_pair(1258, 34, hh);
            label!(1284, 34, WHITE, b":\0");
            digit_pair(1292, 34, mm);
        }
        let front = self.front();
        // Feste Startleiste außerhalb des für Fenster nutzbaren Bereichs.
        // Die Beschriftungen stehen neben den Symbolen, auch bei inaktiven Apps.
        glass(
            APPS_X - 7,
            APPS_Y - 6,
            PITCH * WEB + 14,
            62,
            31,
            0xf4faf7,
            184,
        );
        i = 0;
        while i < WEB {
            let id = dock(i);
            let win = self.window(id);
            let left = APPS_X + i * PITCH;
            let name = name(id);
            let n = width(name, 24, false);
            let x = left + ((PITCH - n - 32) >> 1);
            let active = id == front;
            if active {
                panel(left, APPS_Y, PITCH, 50, 25, 0x125e51);
            }
            let color = if active { INK } else { WHITE };
            emblem(x, APPS_Y + 13, id, color);
            text(x + 32, APPS_Y + 18, name, color, 2);
            if !active && win.order != 0 && win.desk == self.desk {
                panel(left + (PITCH >> 1) - 9, APPS_Y + 41, 18, 3, 1, MINT);
            }
            i = i + 1;
        }
        let mut id = self.after(0);
        while id != NONE {
            self.prepare(id);
            self.edit_window(id).send(DRAW, 0, 0, id == front, free);
            let win = self.window(id);
            self.draw_window(id, win.x, win.y, id == front);
            id = self.after(win.order);
        }
        if !lumafs::persistent() {
            glass(22, 692, 232, 58, 18, 0xffefe3, 222);
            centered(
                22,
                701,
                232,
                b"Tempor\xe4re Dateien\0" as *const _ as u64,
                0x893210,
            );
            centered(
                22,
                725,
                232,
                b"Bis zum Ausschalten\0" as *const _ as u64,
                0x893210,
            );
        }
        present();
    }
    fn draw_window(&self, id: u64, x: u64, y: u64, active: bool) {
        let win = self.window(id);
        let w = win.w;
        let h = win.h;
        shadow(x, y, w, h, 26);
        glass(x, y, w, h, 26, CARD, if active { 178 } else { 165 });
        emblem(x + 20, y + 15, id, PEACH);
        text(x + 52, y + 21, name(id), WHITE, 2);
        // Links und rechts anordnen, maximieren, ausblenden.
        let mut i = 0u64;
        while i < 4 {
            let bx = x + w - 167 + 40 * i;
            let by = y + 11;
            let c = if i == 3 { 0x944632 } else { SOFT };
            panel(bx, by, 32, 32, 16, if i == 3 { 0xffe6dc } else { LIT });
            if i < 2 {
                letter(bx + 10, by + 9, if i == 0 { 60 } else { 62 }, c, 2);
            } else if i == 2 {
                letter(bx + 10, by + 9, if win.old_w == 0 { 43 } else { 45 }, c, 2);
            } else {
                letter(bx + 10, by + 7, 120, c, 2);
            }
            i = i + 1;
        }
        if id != LUMA {
            rect(x + 20, y + 54, w - 40, 1, LINE);
        }
        win.content();
        let mut j = 0u64;
        while j < 3 {
            panel(x + w - 16 - j * 4, y + h - 24 + j * 4, 3, 3, 1, 0x839d98);
            j = j + 1;
        }
    }
}
fn local_minute() -> u64 {
    let start = unsafe { crate::memory::read(0xc300d028) };
    if start == 0 || start > 86400 {
        return 1440;
    }
    let now: u64;
    let hz: u64;
    unsafe {
        asm!("mrs {},cntpct_el0",out(reg)now,options(nostack));
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    let m = div(start - 1 + div(now, hz), 60);
    m - div(m, 1440) * 1440
}
fn digit_pair(x: u64, y: u64, n: u64) {
    let hi = div(n, 10);
    letter(x, y, 48 + hi, WHITE, 2);
    letter(x + 12, y, 48 + n - hi * 10, WHITE, 2);
}
// Mit maskierten IRQs aus WFI zurückkehren. Die lokale Timerleitung vor
// jedem EL0-Wechsel wieder deaktivieren und den Pending-Zustand löschen.
pub fn idle() {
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
    let mut ui = Desktop {
        notes: Window::new(frames, kernel, NOTES, 628, 164, 644, 468),
        system: Window::new(frames, kernel, SYSTEM_APP, 575, 133, 584, 403),
        help: Window::new(frames, kernel, HELP, 450, 172, 624, 418),
        files: Window::new(frames, kernel, FILES, 446, 113, 776, 520),
        web: Window::new(frames, kernel, WEB, 364, 101, 862, 576),
        agent: Window::new(frames, kernel, LUMA, 133, 129, 620, 526),
        desk: 1,
        serial: 0,
        drag: 0,
        dx: 0,
        dy: 0,
        mx: 798,
        my: 551,
        down: false,
        resizing: false,
        document: 0,
        offset: 0,
        folder: 0,
        clip: 0,
        source: 0,
    };
    ui.home(frames.free);
    ui.load(0);
    wallpaper();
    ui.raise(LUMA);
    ui.draw(frames.free);
    pointer(ui.mx, ui.my, true);
    say!(b"READY desktop devices=\0");
    crate::hex(count);
    say!(b" apps=6 isolated=6\r\n\0");
    let mut minute = local_minute();
    loop {
        let mut n = 0u64;
        let mut dirty = crate::agent::tick(frames, kernel);
        let current = local_minute();
        if minute != current {
            minute = current;
            dirty = true;
        }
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
        if n == 0 && !dirty {
            idle();
        } else {
            if dirty {
                ui.draw(frames.free);
            } else {
                pointer(x, y, false);
            }
            pointer(ui.mx, ui.my, true);
        }
    }
}
