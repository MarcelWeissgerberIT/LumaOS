//! Pulse controls. A process role is reusable. Every selection and action
//! must also identify the exact incarnation, including a stopped slot.
use super::*;
#[path = "../pulse_layout.rs"]
mod layout;
use crate::memory::{read, write};
use crate::{pulse, pulse_watch};
use layout::{Button, Table};

fn get(p: u64) -> u64 {
    unsafe { read(p) }
}

pub(super) struct Control {
    role: u64,
    serial: u64,
    pending: u64,
    result: u64,
    deadline: u64,
    shown: bool,
}
impl Control {
    pub(super) fn empty() -> Self {
        Self {
            role: 0,
            serial: 0,
            pending: 0,
            result: 0,
            deadline: 0,
            shown: false,
        }
    }
    pub(super) fn clear(&mut self) {
        *self = Self::empty();
    }
    pub(super) fn armed(&self) -> bool {
        self.pending != 0
    }
    pub(super) fn cancel(&mut self) {
        if self.armed() {
            say!(b"WM PULSE CANCEL\r\n\0");
        }
        self.clear();
    }
    pub(super) fn presented(&mut self) {
        self.shown = self.armed();
    }
    pub(super) fn expire(&mut self) -> bool {
        if self.deadline != 0 && pulse::now() >= self.deadline {
            self.cancel();
            return true;
        }
        false
    }
    fn finish(&mut self, result: u64) {
        self.clear();
        self.result = result;
        self.deadline = pulse::now() + pulse::hz() * 4;
    }
    fn deny(&mut self) -> bool {
        say!(b"WM PULSE DENIED\r\n\0");
        self.finish(PULSE_DENIED);
        true
    }
}

// System, the kernel and transient jobs have no controllable window.
// In particular role 6 is an inference job, not the Web window.
fn window_id(role: u64) -> u64 {
    match role {
        NOTES | HELP | FILES | LUMA => role,
        WEB_PROCESS => WEB,
        SCRIPT_A_PROCESS => SCRIPT_A,
        SCRIPT_B_PROCESS => SCRIPT_B,
        _ => NONE,
    }
}
fn process_id(id: u64) -> u64 {
    match id {
        WEB => WEB_PROCESS,
        SCRIPT_A => SCRIPT_A_PROCESS,
        SCRIPT_B => SCRIPT_B_PROCESS,
        _ => id,
    }
}

fn meter(role: u64, free: u64) {
    crate::hex(role);
    say!(b" serial=\0");
    crate::hex(pulse::sample(role, 0).serial);
    say!(b" free=\0");
    crate::hex(free);
    crate::newline();
}

impl Window {
    pub(super) fn stopped(&self) -> bool {
        self.proc.page(0) == 0
    }

    // Recompute the clicked row against the kernel list. Page and view
    // are layout hints only. Never accept a guest-provided row pointer.
    fn pick(&self, ev: u64, a: u64, b: u64) -> u64 {
        let s = self.proc.page(1);
        let page = get(s + layout::PAGE_AT);
        if page >= PULSE_LIMIT || get(s + layout::DETAILS) > 1 {
            return 0;
        }
        let table = Table::new(self.h, get(s + layout::DETAILS) == 1);
        let index = table.pick(self.w, ev, a, b);
        if index >= table.rows {
            return 0;
        }
        let mut at = page * table.rows + index;
        let mut role = 1u64;
        while role <= pulse::LAST {
            if pulse::known(role) {
                if at == 0 {
                    return role;
                }
                at = at - 1;
            }
            role = role + 1;
        }
        0
    }
}

impl Desktop {
    fn permissions(&self, role: u64) -> u64 {
        let id = window_id(role);
        if id == NONE {
            return 0;
        }
        let win = self.window(id);
        if win.stopped() {
            if is_script(id) && !self.script(id).current() {
                return 0;
            }
            return 10;
        }
        let d = win.proc.page(0);
        if get(d + UNSAVED) != 0 || ((id == FILES || id == LUMA) && get(d + MODAL) != 0) {
            6
        } else {
            3
        }
    }
    pub(super) fn project_controls(&self, d: u64) {
        let mut i = 0u64;
        while i < get(d + PULSE_COUNT) && i < PULSE_LIMIT {
            let at = d + PULSE_ROWS + i * PULSE_STRIDE;
            let flags = self.permissions(get(at));
            unsafe {
                write(at + 88, flags);
                if flags & 8 != 0 {
                    write(at + 32, 3);
                }
            }
            i = i + 1;
        }
        unsafe {
            write(d + PULSE_PENDING, self.control.pending);
            write(d + PULSE_TARGET, self.control.role);
            write(d + PULSE_SERIAL, self.control.serial);
            write(d + PULSE_RESULT, self.control.result);
        }
    }

    fn stop_window(&mut self, id: u64, frames: &mut Frames) {
        if id == WEB {
            crate::browser::cancel();
        }
        if is_script(id) {
            self.edit_script(id).stop(frames);
        } else {
            let win = self.edit_window(id);
            win.proc.destroy(frames);
            win.order = 0;
        }
        if id == FILES {
            self.folder = 0;
            self.clip = 0;
            self.source = 0;
            self.pending_op = 0;
            self.pending_id = 0;
            self.pending_life = 0;
        } else if id == NOTES {
            self.document = 0;
            self.offset = 0;
        } else if id == LUMA {
            crate::agent::end_desktop_session();
        }
        self.drag = NONE;
    }
    pub(super) fn start_window(
        &mut self,
        id: u64,
        frames: &mut Frames,
        kernel: u64,
        log: bool,
    ) -> bool {
        if id == NONE || id > SCRIPT_B {
            return false;
        }
        if !self.window(id).stopped() {
            return true;
        }
        let role = process_id(id);
        if !pulse::known(role) || self.permissions(role) & 8 == 0 {
            return false;
        }
        // The layout is fixed for the lifetime of a role. A script needs
        // a second, short-lived planner while reloading its saved state.
        let planner = if is_script(id) {
            pulse::sample(PLANNER, 0).allocated
        } else {
            0
        };
        if frames.free < pulse::sample(role, 0).allocated + planner {
            return false;
        }
        let proc = Program::create(frames, kernel, role);
        if proc.page(0) == 0 {
            return false;
        }
        let win = self.edit_window(id);
        win.proc = proc;
        win.failed = false;
        let ok = if id == NOTES {
            self.load(0)
        } else if is_script(id) {
            self.edit_script(id).reload(frames, kernel)
        } else {
            if id == WEB {
                self.home(frames.free);
            }
            true
        };
        if ok {
            self.prepare(id);
            self.edit_window(id).send(DRAW, 0, 0, false, frames.free);
        }
        if !ok || self.window(id).failed {
            self.stop_window(id, frames);
            return false;
        }
        if log {
            say!(b"WM PULSE START id=\0");
            meter(role, frames.free);
        }
        true
    }
    pub(super) fn launch(&mut self, id: u64, frames: &mut Frames, kernel: u64) {
        if self.start_window(id, frames, kernel, true) {
            self.raise(id);
        }
    }

    // Called only for input to the foreground System window while its
    // Pulse tab is active. Neither DRAW nor a background reply can arm.
    pub(super) fn control_input(
        &mut self,
        ev: u64,
        a: u64,
        b: u64,
        op: u64,
        frames: &mut Frames,
        kernel: u64,
    ) -> bool {
        if !self.pulse_visible() {
            self.control.clear();
            return false;
        }
        if (ev != KEY && ev != CLICK) || op == 0 {
            return false;
        }
        if op == PULSE_CANCEL {
            self.control.cancel();
            return true;
        }
        if op != PULSE_SELECT && op != PULSE_STOP && op != PULSE_RESTART {
            return self.control.armed();
        }
        let d = self.system.proc.page(0);
        let role = get(d + ARG);
        let serial = get(d + LEN);
        if role == 0
            || role > pulse::LAST
            || !pulse::known(role)
            || pulse::sample(role, 0).serial != serial
        {
            return self.control.deny();
        }
        if op == PULSE_SELECT {
            if self.control.armed() || self.system.pick(ev, a, b) != role {
                return self.control.deny();
            }
            self.control.clear();
            self.control.role = role;
            self.control.serial = serial;
            return true;
        }
        let need = if op == PULSE_STOP { 1 } else { 2 };
        if self.control.role != role
            || self.control.serial != serial
            || self.permissions(role) & need == 0
        {
            return self.control.deny();
        }
        if !self.control.armed() {
            if !Button::action(self.system.w, self.system.h, op).hit(ev, a, b) {
                return self.control.deny();
            }
            self.control.pending = op;
            self.control.deadline = pulse::now() + pulse::hz() * 10;
            self.control.shown = false;
            if op == PULSE_STOP {
                say!(b"WM PULSE ARM STOP id=\0");
            } else {
                say!(b"WM PULSE ARM RESTART id=\0");
            }
            meter(role, frames.free);
            return true;
        }
        if self.control.pending != op
            || !self.control.shown
            || pulse::now() >= self.control.deadline
            || !Button::confirm(self.system.w, self.system.h).hit(ev, a, b)
        {
            return self.control.deny();
        }
        let id = window_id(role);
        if op == PULSE_STOP {
            self.stop_window(id, frames);
            say!(b"WM PULSE STOP id=\0");
        } else {
            let ok = if self.window(id).stopped() {
                self.start_window(id, frames, kernel, false)
            } else {
                self.prepare(id);
                self.edit_window(id).replace(frames.free)
            };
            if !ok {
                return self.control.deny();
            }
            if self.window(id).order == 0 {
                self.raise(id);
                self.raise(SYSTEM_APP);
            }
            pulse_watch::count_restart(role);
            say!(b"WM PULSE RESTARTED id=\0");
        }
        meter(role, frames.free);
        self.control.finish(op);
        true
    }
}
