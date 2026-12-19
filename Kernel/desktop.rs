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
fn minw(id: u64) -> u64 {
    if id == FILES {
        600
    } else {
        560
    }
}
fn minh(id: u64) -> u64 {
    if id == LUMA || id == WEB {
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
            self.h = 630;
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
        3 => SYSTEM_APP,
        4 => HELP,
        _ => WEB,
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
        if inside(x, y, 18, 235, 66, 336) {
            self.raise(dock(div(y - 235, 56)));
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
                win.h = bound(h, minh(id), bound(HEIGHT - 56 - win.y, minh(id), 630));
            } else {
                win.x = clamp(mx, dx, 100, WIDTH - win.w - 18);
                win.y = clamp(my, dy, 76, HEIGHT - win.h - 56);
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
        panel(18, 16, 196, 46, 16, INK);
        brand(38, 27);
        label!(74, 32, WHITE, b"LumaOS\0");
        label!(158, 32, PEACH, b"0.8\0");
        panel(470, 16, 420, 46, 16, INK);
        panel(475 + (self.desk - 1) * 140, 20, 130, 38, 12, LIT);
        rect(515 + (self.desk - 1) * 140, 56, 48, 3, PEACH);
        label!(486, 32, WHITE, b"01 Studio\0");
        label!(639, 32, WHITE, b"02 Code\0");
        label!(762, 32, WHITE, b"03 Modelle\0");
        panel(1106, 16, 236, 46, 16, INK);
        panel(1123, 34, 10, 10, 5, MINT);
        match crate::browser::network() {
            2 => label!(1146, 32, WHITE, b"WLAN   /  ARM64\0"),
            1 => label!(1146, 32, WHITE, b"Netz   /  ARM64\0"),
            _ => label!(1146, 32, WHITE, b"Lokal  /  ARM64\0"),
        }
        panel(18, 228, 66, 350, 19, INK);
        let front = self.front();
        let mut i = 0u64;
        while i < WEB {
            let n = dock(i);
            let y = 235 + 56 * i;
            if n == front {
                panel(26, y + 4, 50, 48, 12, LINE);
            }
            let win = self.window(n);
            if win.order != 0 && win.desk == self.desk {
                panel(20, y + 18, 4, 20, 2, PEACH);
            }
            if n == WEB {
                label!(34, y + 21, MINT, b"Web\0");
            } else {
                symbol(39, y + 16, n);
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
        label!(
            32,
            727,
            SOFT,
            b"F1 Hilfe   F2 Notizen   F3 System   F4 Dateien   F5 Luma   F6 Wechseln   F9 Web\0"
        );
        if lumafs::persistent() && lumafs::encrypted() {
            label!(1060, 727, MINT, b"LumaFS verschluesselt\0");
        } else if lumafs::persistent() {
            label!(1160, 727, MINT, b"LumaFS aktiv\0");
        } else {
            label!(1160, 727, PEACH, b"Nur im RAM\0");
        }
        present();
    }
    fn draw_window(&self, id: u64, x: u64, y: u64, active: bool) {
        let win = self.window(id);
        let w = win.w;
        let h = win.h;
        panel(x + 4, y + 7, w, h, 21, 0x0b1c22);
        panel(x, y, w, h, 21, if active { 0x709195 } else { LINE });
        panel(
            x + 1,
            y + 1,
            w - 2,
            h - 2,
            20,
            if active { CARD } else { INK },
        );
        if id == WEB {
            label!(x + 18, y + 21, MINT, b"//\0");
        } else {
            symbol(x + 21, y + 15, id);
        }
        text(x + 58, y + 21, name(id), WHITE, 2);
        if active {
            rect(x + 58, y + 51, 54, 3, PEACH);
        }
        label!(x + 176, y + 20, MINT, b"EL0\0");
        let mut i = 0u64;
        while i < 4 {
            let bx = x + w - 167 + 40 * i;
            panel(bx, y + 11, 32, 32, 10, LIT);
            let c = match i {
                0 => 60u64,
                1 => 62,
                2 => {
                    if win.old_w == 0 {
                        43
                    } else {
                        45
                    }
                }
                _ => 120,
            };
            letter(bx + 11, y + 20, c, if i == 3 { WHITE } else { SOFT }, 2);
            i = i + 1;
        }
        rect(x + 1, y + 54, w - 2, 1, LINE);
        win.content();
        // Anfasser zum Vergrößern und Verkleinern.
        let mut j = 0u64;
        while j < 3 {
            rect(x + w - 14 - j * 4, y + h - 22 + j * 4, 3, 3, SOFT);
            rect(x + w - 14 - j * 4, y + h - 16 + j * 4, 3, 3, SOFT);
            j = j + 1;
        }
    }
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
    loop {
        let mut n = 0u64;
        let mut dirty = crate::agent::tick(frames, kernel);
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
