//! The window manager controls geometry, focus and display in EL1.
//! Each app handles events and generates drawing commands in EL0.
mod code;
mod control;
mod fullscreen;
pub(crate) mod login;
mod login_view;
pub(crate) mod passkey;
mod recovery;
mod script;
mod service;
mod surface;
mod updates;
use crate::app_abi::*;
use crate::display::{HEIGHT, WIDTH};
use crate::memory::Frames;
use crate::paint::*;
use crate::program::Program;
use crate::text::desktop;
use crate::{input, lumafs};
use control::Control;
use script::{is_script, Script, SCRIPT_A, SCRIPT_B};
use surface::*;
const NONE: u64 = 0;
const WORK_BOTTOM: u64 = 675;

fn minw(id: u64) -> u64 {
    if id == FILES {
        600
    } else {
        560
    }
}
fn minh(id: u64) -> u64 {
    if id == LUMA || is_script(id) {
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
        let proc = Program::create(frames, kernel, if id == WEB { WEB_PROCESS } else { id });
        Self::place(proc, x, y, w, h)
    }
    fn place(proc: Program, x: u64, y: u64, w: u64, h: u64) -> Self {
        Self {
            x,
            y,
            w,
            h,
            desk: 0,
            order: 0,
            proc,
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
            self.x = 70;
            self.y = 68;
            self.w = 1220;
            self.h = WORK_BOTTOM - 68;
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
    control: Control,
    updates: updates::Updates,
    notes: Window,
    system: Window,
    help: Window,
    files: Window,
    agent: Window,
    web: Window,
    placement: fullscreen::Placement,
    script_a: Script,
    script_b: Script,
    desk: u64,
    appearance: u64,
    search: bool,
    query: u64,
    selected: u64,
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
    pending_op: u64,
    pending_id: u64,
    pending_life: u64,
}
fn app_name(id: u64) -> crate::text::entry::Entry {
    match id {
        NOTES => desktop::APP_NOTES,
        SYSTEM_APP => desktop::APP_SYSTEM,
        HELP => desktop::APP_HELP,
        FILES => desktop::APP_FILES,
        WEB => desktop::APP_WEB,
        _ => desktop::APP_LUMA,
    }
}
fn name(id: u64) -> u64 {
    app_name(id).addr()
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
            SCRIPT_A => &self.script_a.win,
            SCRIPT_B => &self.script_b.win,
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
            SCRIPT_A => &mut self.script_a.win,
            SCRIPT_B => &mut self.script_b.win,
            _ => &mut self.agent,
        }
    }
    fn front(&self) -> u64 {
        let mut n = 1u64;
        let mut order = 0u64;
        let mut result = NONE;
        while n <= SCRIPT_B {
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
        while n <= SCRIPT_B {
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
        if id == NONE || id > SCRIPT_B || self.window(id).stopped() {
            return;
        }
        self.control.clear();
        if id != WEB {
            self.leave_full();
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
        // Show the first project in a window beside the response.
        // Preserve manual window arrangements on subsequent requests.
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
    fn request_close(&mut self, id: u64, frames: &mut Frames) {
        if is_script(id) && self.script(id).dirty() {
            // A failed renderer cannot confirm discarding a draft. Keep
            // the binding and checkpoint available for a Pulse restart.
            if self.window(id).failed {
                self.hide(id);
                return;
            }
            if self.front() != id {
                self.raise(id);
            }
            self.edit_window(id)
                .send(SHOW_INFO, 0, 0, true, frames.free);
            return;
        }
        self.close(id, frames);
    }
    fn close(&mut self, id: u64, frames: &mut Frames) {
        if id == WEB {
            crate::browser::stop(&self.web.proc);
            self.web.send(WEB_CANCEL, 0, 0, false, frames.free);
        }
        if is_script(id) {
            self.edit_script(id).release(frames);
        }
        self.hide(id);
    }
    fn hide(&mut self, id: u64) {
        if id == NONE {
            return;
        }
        self.control.clear();
        if id == WEB {
            self.leave_full();
        }
        self.edit_window(id).order = 0;
        self.drag = NONE;
        say!(b"WM CLOSE id=\0");
        crate::hex(id);
        crate::newline();
    }
    fn switch(&mut self, desk: u64) {
        self.leave_full();
        self.control.clear();
        self.desk = desk;
        self.drag = NONE;
        say!(b"WM SPACE id=\0");
        crate::hex(desk);
        crate::newline();
    }
    fn manage_passkeys(&mut self) {
        self.control.clear();
        self.drag = NONE;
        self.resizing = false;
        self.down = false;
        crate::vault::passkeys::manage();
    }
    fn secure(&mut self) {
        self.updates.presented = false;
        self.down = false;
        self.drag = NONE;
        self.resizing = false;
        self.control.clear();
        login::lock();
    }
    fn key(&mut self, k: u64, frames: &mut Frames, kernel: u64) {
        self.updates.presented = false;
        if k == 27 && self.control.armed() {
            self.control.cancel();
            return;
        }
        if k == 5 {
            if self.search {
                self.toggle_search();
            }
            self.launch(NOTES, frames, kernel);
            if self.front() == NOTES {
                self.dispatch(NOTES, KEY, k, 0, frames, kernel);
            }
            return;
        }
        if k == 152 {
            if !self.search && self.front() == WEB {
                self.manage_passkeys();
            }
            return;
        }
        if k == 16 {
            if self.search {
                self.toggle_search();
            }
            self.open_pulse(frames.free);
            return;
        }
        if k == 150 {
            self.toggle_search();
            return;
        }
        if self.search {
            if (k >= 128 && k <= 133) || (k >= 136 && k <= 139) {
                self.toggle_search();
            } else {
                self.search_key(k, frames, kernel);
                return;
            }
        }
        let f = self.front();
        match k {
            128 => self.launch(HELP, frames, kernel),
            129 => self.launch(NOTES, frames, kernel),
            130 => self.raise(SYSTEM_APP),
            131 => self.launch(FILES, frames, kernel),
            136 => self.launch(WEB, frames, kernel),
            137 => crate::agent::stop(),
            139 => {
                if crate::wifi::online() {
                    crate::browser::stop(&self.web.proc);
                    self.web.send(WEB_CANCEL, 0, 0, false, frames.free);
                }
                crate::wifi::disconnect();
            }
            132 => self.launch(LUMA, frames, kernel),
            133 => self.switch(if self.desk == 3 { 1 } else { self.desk + 1 }),
            138 if f == WEB => self.toggle_full(),
            138 => {
                self.control.clear();
                if f != 0 {
                    self.edit_window(f).maximize();
                }
            }
            9 | 151
                if f == WEB
                    && !self.web.stopped()
                    && unsafe { crate::memory::read(self.web.proc.page(0) + WEB_FORM_FOCUS) }
                        == 1 =>
            {
                self.dispatch(f, KEY, k, 0, frames, kernel);
            }
            9 | 151 => self.raise(self.after(0)),
            27 => {
                let loading = f == WEB
                    && !self.web.stopped()
                    && unsafe { crate::memory::read(self.web.proc.page(0) + WEB_PENDING) } != 0;
                if loading
                    || ((f == FILES || f == LUMA || f == WEB || is_script(f))
                        && unsafe { crate::memory::read(self.window(f).proc.page(0) + MODAL) } != 0)
                {
                    self.dispatch(f, KEY, k, 0, frames, kernel);
                } else {
                    if self.full() {
                        self.leave_full();
                    } else {
                        self.request_close(f, frames);
                    }
                }
            }
            _ => self.dispatch(f, KEY, k, 0, frames, kernel),
        }
    }
    fn luma_index(&self) -> u64 {
        if !self.agent.stopped()
            && !self.agent.failed
            && unsafe { crate::memory::read(self.agent.proc.page(0) + MODAL) } != 0
        {
            FLY_INDEX
        } else {
            0
        }
    }

    fn click(&mut self, frames: &mut Frames, kernel: u64) {
        let consent_visible = self.updates.presented;
        self.updates.presented = false;
        let x = self.mx;
        let y = self.my;
        if self.search {
            self.search_click(frames, kernel);
            return;
        }
        if self.hover() == 28 {
            self.toggle_full();
            return;
        }
        if self.full() {
            self.full_click(frames, kernel);
            return;
        }
        if inside(x, y, TABS_X, 10, 3 * TAB_W, 42) {
            self.switch(1 + div(x - TABS_X, TAB_W));
            return;
        }
        if self.hover() == 15 {
            self.raise(SYSTEM_APP);
            self.system.send(SHOW_INFO, 0, 0, true, frames.free);
            return;
        }
        if inside(x, y, 16, 10, 148, 42) {
            self.toggle_search();
            return;
        }
        if inside(x, y, APPS_X, APPS_Y, PITCH * DOCK_COUNT, 70) {
            let index = div(x - APPS_X, PITCH);
            let id = dock_target(index);
            self.launch(id, frames, kernel);
            // Both launcher entries share a session. Only switch modes when
            // needed, so clicking twice preserves the selected tab or draft.
            if id == LUMA && self.luma_index() != index {
                self.dispatch(LUMA, KEY, 20, 0, frames, kernel);
            }
            return;
        }
        let mut z = 0u64;
        let mut id = NONE;
        let mut i = 1u64;
        while i <= SCRIPT_B {
            let win = self.window(i);
            if win.desk == self.desk && win.order > z && inside(x, y, win.x, win.y, win.w, win.h) {
                z = win.order;
                id = i;
            }
            i = i + 1;
        }
        if id == NONE {
            self.control.clear();
            return;
        }
        if consent_visible
            && id == SYSTEM_APP
            && self.front() == id
            && self.system.updates_open()
            && self.updates.hit(&self.system, x, y)
        {
            self.updates.request();
            return;
        }
        let a = x - self.window(id).x;
        let b = y - self.window(id).y;
        let w = self.window(id).w;
        let h = self.window(id).h;
        let control = button_at(a, b, w);
        if id != SYSTEM_APP || b < 54 || (a + 28 >= w && b + 28 >= h) {
            self.control.clear();
        }
        if control == 4 {
            self.request_close(id, frames);
            return;
        }
        if self.front() != id {
            self.raise(id);
        }
        if control == 3 {
            self.edit_window(id).maximize();
            say!(b"WM MAX\r\n\0");
            return;
        }
        if control == 1 || control == 2 {
            self.snap(id, control == 1);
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
    fn snap(&mut self, id: u64, left: bool) {
        let win = self.edit_window(id);
        win.old_w = 0;
        win.w = 648;
        win.h = WORK_BOTTOM - 68;
        win.x = if left { 22 } else { 690 };
        win.y = 68;
        say!(b"WM SNAP x=\0");
        crate::hex(win.x);
        crate::newline();
    }
    fn pointer_event(&mut self, e: u64, frames: &mut Frames, kernel: u64) -> bool {
        let old_hover = self.hover();
        let cursor = crate::display::project(e, self.full());
        self.mx = cursor.x;
        self.my = cursor.y;
        let wheel = input::wheel(e);
        if wheel != 0 {
            let w = &self.web;
            if cursor.inside
                && !self.down
                && !self.search
                && self.front() == WEB
                && inside(self.mx, self.my, w.x + 18, w.y + 149, w.w - 36, w.h - 215)
            {
                // Wheel input carries no authority to dispatch service requests.
                self.web
                    .send(WEB_SCROLL, wheel, input::ticks(e), true, frames.free);
                return true;
            }
            return old_hover != self.hover();
        }
        let down = (e >> 32) & 1 != 0;
        if !cursor.inside {
            // A press that began in a margin cannot become a click on
            // re-entry. Releasing a drag there must not trigger a snap.
            self.down = down;
            if !down {
                self.drag = NONE;
                self.resizing = false;
            }
            return old_hover != self.hover();
        }
        let mut changed = false;
        if down && !self.down {
            if self.hover() == 27 {
                self.manage_passkeys();
                return true;
            }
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
            let old_x = win.x;
            let old_y = win.y;
            let old_w = win.w;
            let old_h = win.h;
            if resize {
                let w = if mx < win.x { 0u64 } else { mx - win.x + dx };
                let h = if my < win.y { 0u64 } else { my - win.y + dy };
                win.w = bound(w, minw(id), bound(WIDTH - 18 - win.x, minw(id), 1220));
                win.h = bound(h, minh(id), bound(WORK_BOTTOM - win.y, minh(id), 630));
            } else {
                win.x = clamp(mx, dx, 18, WIDTH - win.w - 18);
                win.y = clamp(my, dy, 68, WORK_BOTTOM - win.h);
            }
            // A click without movement preserves the geometry from before maximization.
            if win.x != old_x || win.y != old_y || win.w != old_w || win.h != old_h {
                win.old_w = 0;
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
                if !resize && (mx < 9 || mx + 9 >= WIDTH) {
                    self.snap(id, mx < 9);
                }
            }
        }
        self.down = down;
        changed || old_hover != self.hover()
    }
    fn draw(&mut self, free: u64) {
        if self.full() && (self.front() != WEB || self.search) {
            self.leave_full();
        }
        let cursor = crate::display::last_cursor(self.full(), 798, 551);
        self.mx = cursor.x;
        self.my = cursor.y;
        if self.full() {
            self.updates.presented = false;
            self.prepare(WEB);
            self.web.send(DRAW, 0, 0, true, free);
            begin_full();
            self.draw_window(WEB, 0, 0, true);
            present();
            return;
        }
        begin();
        if self.pulse_visible() {
            crate::pulse_ram::project(self.system.proc.page(0), free);
        }
        self.draw_bar();
        let front = self.front();
        let mut id = self.after(0);
        while id != NONE {
            self.prepare(id);
            let focused = id == front && !self.search;
            self.edit_window(id).send(DRAW, 0, 0, focused, free);
            let win = self.window(id);
            self.draw_window(id, win.x, win.y, id == front);
            id = self.after(win.order);
        }
        self.draw_dock();
        if !lumafs::persistent() {
            glass(22, 692, 232, 58, 18, 0xffefe3, 222);
            centered(22, 701, 232, desktop::TEMPORARY_FILES.addr(), 0x893210);
            centered(22, 725, 232, desktop::UNTIL_SHUTDOWN.addr(), 0x893210);
        }
        self.draw_search();
        present();
        self.updates.presented =
            self.front() == SYSTEM_APP && !self.search && self.system.updates_open();
        if self.front() == SYSTEM_APP && self.pulse_visible() && !self.search {
            self.control.presented();
        }
    }
    fn draw_window(&self, id: u64, x: u64, y: u64, active: bool) {
        let win = self.window(id);
        let w = win.w;
        let h = win.h;
        let hover = if active { self.hover() } else { 0 };
        if !self.full() {
            shadow(x, y, w, h, 22);
            if self.appearance & 2 != 0 {
                panel(x, y, w, h, 22, if active { CARD } else { 0xe7eff1 });
            } else {
                glass(x, y, w, h, 22, CARD, if active { 207 } else { 178 });
            }
        }
        if id == LUMA
            && self.appearance & 2 == 0
            && !win.failed
            && unsafe { crate::memory::read(win.proc.page(0) + WELCOME) } == 1
        {
            highlight(x, y, w);
        }
        // The layout controls share a single target strip. Keep the
        // dismissal button visually separate from reversible placement.
        if active {
            if self.appearance & 2 == 0 {
                sheen(x, y, w, 22);
            }
            lens(x + w - 169, y + 10, 116, 34, 17, INK, 123);
            shade(x + w - 131, y + 20, 1, 14, SOFT, 48);
            shade(x + w - 91, y + 20, 1, 14, SOFT, 48);
            lens(x + w - 48, y + 10, 34, 34, 17, INK, 123);
        }
        let ink = if active { WHITE } else { SOFT };
        if is_script(id) {
            tile(x + 20, y + 14, 26, FLY_ICON);
            self.script(id).draw_title(x + 57, y + 21, w - 240, ink);
        } else {
            tile(x + 20, y + 14, 26, id);
            let title = if id == NOTES
                && !win.failed
                && unsafe { crate::memory::read(win.proc.page(1) + CODE_VIEW) } != 0
            {
                desktop::CODE_NAME.addr()
            } else {
                name(id)
            };
            // At minimum width the browser icon alone identifies the app.
            if id != WEB || !active || 57 + measure(title, 32, BOLD) + 10 <= w - 456 {
                styled(x + 57, y + 21, title, 32, ink, BOLD);
            }
        }
        let mut i = 0u64;
        while i < 4 {
            let bx = x + w - 167 + 40 * i;
            let by = y + 11;
            let over = hover == 21 + i;
            let c = if i == 3 && over {
                INK
            } else if over {
                PEACH
            } else if active {
                0x385267
            } else {
                SOFT
            };
            if over {
                panel(bx, by, 32, 32, 16, if i == 3 { 0xc4434c } else { INK });
            }
            if i < 2 {
                panel(bx + 8, by + 10, 17, 13, 3, c);
                panel(
                    bx + 9,
                    by + 11,
                    15,
                    11,
                    2,
                    if active { INK } else { 0xeaf0f3 },
                );
                panel(bx + 10 + i * 7, by + 12, 6, 9, 1, c);
            } else if i == 2 {
                if win.old_w == 0 && !self.full() {
                    panel(bx + 9, by + 9, 14, 14, 3, c);
                    panel(
                        bx + 11,
                        by + 11,
                        10,
                        10,
                        1,
                        if active { INK } else { 0xeaf0f3 },
                    );
                } else {
                    panel(bx + 12, by + 8, 12, 12, 2, c);
                    panel(bx + 13, by + 9, 10, 10, 1, INK);
                    panel(bx + 9, by + 11, 12, 12, 2, c);
                    panel(bx + 10, by + 12, 10, 10, 1, INK);
                }
            } else {
                let mut j = 0u64;
                while j < 11 {
                    panel(bx + 10 + j, by + 10 + j, 2, 2, 1, c);
                    panel(bx + 20 - j, by + 10 + j, 2, 2, 1, c);
                    j = j + 1;
                }
            }
            i = i + 1;
        }
        if id != LUMA {
            rect(x + 20, y + 54, w - 40, 1, LINE);
        }
        win.content(if hover > 100 { hover - 100 } else { 0 });
        if id == WEB && active {
            self.full_button(x, y, w, hover == 28);
            passkey::toolbar(x, y, w, hover == 27);
        }
        if id == SYSTEM_APP && win.updates_open() {
            self.updates.draw(win, hover == updates::HOVER);
        }
        let mut j = 0u64;
        while !self.full() && j < 3 {
            panel(
                x + w - 14 - j * 4,
                y + h - 22 + j * 4,
                3,
                3,
                1,
                if hover == 25 { PEACH } else { 0x91a7af },
            );
            j = j + 1;
        }
        if hover >= 21 && hover <= 24 && !self.down {
            let p = match hover {
                21 => desktop::SNAP_LEFT.addr(),
                22 => desktop::SNAP_RIGHT.addr(),
                23 => {
                    if win.old_w == 0 && !self.full() {
                        desktop::MAXIMIZE.addr()
                    } else {
                        desktop::RESTORE.addr()
                    }
                }
                _ if is_script(id) => desktop::SCRIPT_CLOSE.addr(),
                _ => desktop::HIDE.addr(),
            };
            let left = x + w - 218 + (hover - 21) * 26;
            glass(left, y + 47, 142, 30, 11, 0x112d35, 226);
            styled(
                left + ((142 - measure(p, 24, DETAIL)) >> 1),
                y + 57,
                p,
                24,
                INK,
                DETAIL,
            );
        }
    }
}
pub(crate) fn utc() -> u64 {
    let epoch = unsafe { crate::memory::read(0xc300d058) };
    let elapsed = div(crate::pulse::now(), crate::pulse::hz());
    if epoch < 946684800 || epoch > 253402300799 || elapsed >= 253402300800 - epoch {
        0
    } else {
        epoch + elapsed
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
// Return from WFI with IRQs masked. Disable the local timer interrupt
// and clear pending state before each transition to EL0.
pub fn idle() {
    let before = crate::pulse::now();
    unsafe {
        extern "C" {
            fn timer_idle(ticks: u64);
        }
        let hz: u64;
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
        timer_idle(hz >> 8);
    }
    crate::pulse_cpu::idle(before);
}
pub fn run(frames: &mut Frames, kernel: u64) -> ! {
    let session = login::active();
    let count = if session {
        login::devices()
    } else {
        input::init()
    };
    let origin = crate::display::last_cursor(false, 798, 551);
    let mut ui = Desktop {
        control: Control::empty(),
        updates: updates::Updates::boot(),
        notes: Window::new(frames, kernel, NOTES, 628, 164, 644, 468),
        system: Window::new(frames, kernel, SYSTEM_APP, 575, 133, 584, 403),
        help: Window::new(frames, kernel, HELP, 450, 172, 624, 418),
        files: Window::new(frames, kernel, FILES, 446, 113, 776, 520),
        web: Window::new(frames, kernel, WEB, 364, 99, 862, 576),
        agent: Window::new(frames, kernel, LUMA, 133, 129, 620, 526),
        placement: fullscreen::Placement::empty(),
        script_a: Script::empty(),
        script_b: Script::empty(),
        desk: 1,
        appearance: if has_evening() { 1 } else { 0 },
        search: false,
        query: 0,
        selected: 0,
        serial: 0,
        drag: 0,
        dx: 0,
        dy: 0,
        mx: origin.x,
        my: origin.y,
        down: false,
        resizing: false,
        document: 0,
        offset: 0,
        folder: 0,
        clip: 0,
        source: 0,
        pending_op: 0,
        pending_id: 0,
        pending_life: 0,
    };
    ui.home(frames.free);
    ui.load(0);
    wallpaper(ui.appearance & 1 != 0);
    ui.raise(LUMA);
    ui.draw(frames.free);
    pointer(ui.mx, ui.my, true);
    say!(b"READY desktop devices=\0");
    crate::hex(count);
    say!(b" apps=6 isolated=6\r\n\0");
    // A trial may paint its first frame, but cannot take user input
    // until the independent supervisor has committed both disk and image.
    if session && unsafe { crate::memory::read(0xc300_d080) } == 7 {
        if count != 2 {
            crate::fail(0x751);
        }
        say!(b"UPDATE COMMIT READY\r\n\0");
        if unsafe { crate::uart_get() } != 0x59 {
            crate::fail(0x752);
        }
        unsafe { crate::memory::write(0xc300_d080, 8) };
        ui.updates = updates::Updates::boot();
        say!(b"UPDATE COMMIT PASS\r\n\0");
    }
    let mut minute = local_minute();
    let mut refreshed = crate::pulse::now();
    let mut skipped = false;
    let period = crate::pulse::hz();
    let mut activity = refreshed;
    loop {
        if session && crate::pulse::now() - activity >= period * login::IDLE_SECONDS {
            ui.secure();
            activity = crate::pulse::now();
            ui.draw(frames.free);
            pointer(ui.mx, ui.my, true);
            continue;
        }
        let mut n = 0u64;
        let mut dirty = crate::agent::tick(frames, kernel);
        if ui.control.expire() {
            dirty = true;
        }
        if crate::pulse_watch::notice() {
            dirty = true;
        }
        let current = local_minute();
        if minute != current {
            minute = current;
            dirty = true;
        }
        let x = ui.mx;
        let y = ui.my;
        while n < 32 {
            let e = input::poll_ui();
            if e == 0 {
                break;
            }
            if session {
                if e == login::LOCK || (!ui.full() && !ui.down && login::lock_button(e)) {
                    ui.secure();
                    activity = crate::pulse::now();
                    dirty = true;
                    break;
                }
                activity = crate::pulse::now();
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
        if ui.web.stopped() || ui.web.failed {
            crate::browser::cancel();
        } else {
            let page = crate::browser::poll(&ui.web.proc);
            if page.status != 0 {
                ui.browser_reply(page.n, page.status, frames.free);
                dirty = true;
            }
        }
        let generation = crate::lumadb::epoch();
        let working = crate::lumadb::service();
        if generation != crate::lumadb::epoch() {
            dirty = true;
        }
        // Only coalesce passive monitor refreshes. Input, alarms, expiry
        // and completed jobs have already had their chance to force a draw.
        if ui.pulse_visible() {
            let now = crate::pulse::now();
            if dirty || now - refreshed >= crate::pulse_opt::refresh_period(period) {
                refreshed = now;
                skipped = false;
                dirty = true;
            } else if !skipped && now - refreshed >= period {
                crate::pulse_opt::spared();
                skipped = true;
            }
        }
        if n == 0 && !dirty && working {
            continue;
        } else if n == 0 && !dirty {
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
