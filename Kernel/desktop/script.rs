//! Script windows are independent of the Studio session. Only EL1 binds an
//! instance to a source. The renderer cannot choose a file or change its title.
use super::*;
use crate::script_abi as ls;
use crate::text::fly;
use crate::{agent, pulse_resources, vault};

pub(super) const SCRIPT_A: u64 = WEB + 1;
pub(super) const SCRIPT_B: u64 = WEB + 2;
pub(super) fn is_script(id: u64) -> bool {
    id == SCRIPT_A || id == SCRIPT_B
}

pub(super) struct Script {
    pub(super) win: Window,
    pub(super) file: u64,
    life: u64,
    rev: u64,
    title: [u64; 5],
}
impl Script {
    // Keep the two slot initializations separate on the freestanding target.
    #[inline(never)]
    pub(super) fn empty() -> Self {
        Self {
            win: Window::place(Program::empty(), 34, 82, 620, 580),
            file: 0,
            life: 0,
            rev: 0,
            title: [0u64; 5],
        }
    }

    pub(super) fn release(&mut self, frames: &mut Frames) {
        self.stop(frames);
        self.file = 0;
        self.life = 0;
        self.rev = 0;
    }

    pub(super) fn stop(&mut self, frames: &mut Frames) {
        self.win.proc.destroy(frames);
        self.win.order = 0;
        vault::clear((&raw mut self.title) as u64, ls::STRIDE);
    }

    pub(super) fn reload(&mut self, frames: &mut Frames, kernel: u64) -> bool {
        let view = self.win.proc.page(3);
        if !self.current() {
            return false;
        }
        let previous = pulse_resources::enter(self.win.proc.mode());
        let loaded = agent::script_reload(frames, kernel, self.file, view, self.win.proc.page(4));
        pulse_resources::leave(previous);
        if !loaded {
            return false;
        }
        vault::copy((&raw mut self.title) as u64, view + ls::TITLE, ls::STRIDE);
        self.win.send(LOAD, 0, 0, false, frames.free);
        !self.win.failed
    }

    pub(super) fn dirty(&self) -> bool {
        self.file != 0
            && !self.win.stopped()
            && unsafe { crate::memory::read(self.win.proc.page(0) + UNSAVED) } != 0
    }

    pub(super) fn current(&self) -> bool {
        self.file != 0
            && lumafs::generation(self.file) == self.life
            && lumafs::revision(self.file) == self.rev
    }

    pub(super) fn draw_title(&self, x: u64, y: u64, width: u64, ink: u64) {
        let p = (&raw const self.title) as u64;
        let mut size = 0u64;
        let mut pixels = 0u64;
        while size < ls::STRIDE {
            let ch = crate::utf8::decode(p + size, ls::STRIDE - size);
            if ch.code == 0 {
                break;
            }
            pixels = pixels + measure(p + size, ch.len, BOLD);
            if pixels > width {
                break;
            }
            size = size + ch.len;
        }
        styled(x, y, p, size, ink, BOLD);
    }
}

fn message(dst: u64, text: crate::text::entry::Entry) -> u64 {
    vault::clear(dst, 256);
    vault::copy(dst, text.addr(), text.len());
    text.len()
}

impl Desktop {
    pub(super) fn script(&self, id: u64) -> &Script {
        if id == SCRIPT_A {
            &self.script_a
        } else {
            &self.script_b
        }
    }
    pub(super) fn edit_script(&mut self, id: u64) -> &mut Script {
        if id == SCRIPT_A {
            &mut self.script_a
        } else {
            &mut self.script_b
        }
    }

    // Opening the same document again should not erase a form draft.
    // A changed source, however, requires a fresh address space.
    pub(super) fn open_script(&mut self, frames: &mut Frames, kernel: u64) -> u64 {
        let file = agent::script_file();
        let err = self.agent.proc.page(4);
        let view = self.agent.proc.page(3);
        agent::script_view(view, ls::WINDOW);
        self.present_script(file, view, err, frames, kernel)
    }

    pub(super) fn present_script(
        &mut self,
        file: u64,
        view: u64,
        err: u64,
        frames: &mut Frames,
        kernel: u64,
    ) -> u64 {
        if file == 0 {
            return message(err, fly::LS_WINDOW_STALE);
        }
        let id = if self.script_a.file == file {
            SCRIPT_A
        } else if self.script_b.file == file {
            SCRIPT_B
        } else if self.script_a.win.stopped() {
            SCRIPT_A
        } else if self.script_b.win.stopped() {
            SCRIPT_B
        } else {
            say!(b"WM SCRIPT FULL\r\n\0");
            return message(err, fly::LS_WINDOW_FULL);
        };

        // A replaced file must not silently discard a draft bound to the old one.
        if self.script(id).dirty() && self.window(id).failed {
            return message(err, fly::FLOW_KEPT);
        }
        if self.script(id).dirty() && !self.script(id).current() {
            self.request_close(id, frames);
            return message(err, fly::LS_WINDOW_STALE);
        }

        // This synchronous projection is created by EL1. No guest can run
        // between preparing the descriptor and taking the private title copy.
        let slot = self.edit_script(id);
        if slot.win.stopped() || slot.win.failed || !slot.current() {
            slot.release(frames);
            let mode = if id == SCRIPT_A {
                SCRIPT_A_PROCESS
            } else {
                SCRIPT_B_PROCESS
            };
            let proc = Program::create(frames, kernel, mode);
            if proc.page(0) == 0 {
                return message(err, fly::LS_WINDOW_FULL);
            }
            slot.file = file;
            slot.life = lumafs::generation(file);
            slot.rev = lumafs::revision(file);
            slot.win = Window::place(proc, if id == SCRIPT_A { 706 } else { 34 }, 82, 620, 580);
        }
        // An explicit reopen can carry changes made in the Studio or terminal.
        // Refresh clean views in place, preserving their size and position.
        if !slot.dirty() {
            vault::copy((&raw mut slot.title) as u64, view + ls::TITLE, ls::STRIDE);
            vault::copy(slot.win.proc.page(3), view, ls::WINDOW_BYTES);
            slot.win.send(LOAD, 0, 0, true, frames.free);
            if slot.win.failed {
                slot.release(frames);
                return message(err, fly::LS_WINDOW_STALE);
            }
        }
        self.raise(id);
        0
    }

    pub(super) fn script_request(
        &mut self,
        id: u64,
        op: u64,
        arg: u64,
        n: u64,
        frames: &mut Frames,
        kernel: u64,
    ) {
        let slot = self.script(id);
        let file = slot.file;
        let src = slot.win.proc.page(2);
        let dst = slot.win.proc.page(3);
        let err = slot.win.proc.page(4);
        vault::clear(err, 256);
        let failed = if !slot.current() {
            message(err, fly::LS_WINDOW_STALE)
        } else if op == ls::ACT_SOURCE && arg == 0 && n == 0 {
            if self.open_script_source(file, frames, kernel) {
                0
            } else {
                message(err, fly::FLOW_KEPT)
            }
        } else if op >= ls::ACT_BUTTON && op <= ls::ACT_RESET && n <= ls::INPUT_BYTES {
            let previous = pulse_resources::enter(slot.win.proc.mode());
            let error = agent::script_action(frames, kernel, file, op, arg, src, n, dst, err);
            pulse_resources::leave(previous);
            error
        } else {
            say!(b"WM DENIED\r\n\0");
            message(err, fly::LS_WINDOW_STALE)
        };
        vault::clear(src, ls::INPUT_BYTES);
        say!(b"WM SCRIPT ACTION id=\0");
        crate::hex(id);
        say!(b" op=\0");
        crate::hex(op);
        say!(b" failed=\0");
        crate::hex(if failed == 0 { 0 } else { 1 });
        crate::newline();
        let focused = self.front() == id;
        self.edit_window(id)
            .send(REPLY, failed, 0, focused, frames.free);
    }
}
