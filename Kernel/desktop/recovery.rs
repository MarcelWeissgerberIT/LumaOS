//! CPU 0 delivers exactly one window event at a time. Preserve its private
//! data in an EL1-only checkpoint until the app returns. A timeout can
//! leave partial edits or a pending request, neither of which may escape.
use super::*;
use crate::memory::{clear_page, copy_region, read, write, PAGE};
use crate::pulse_watch as watch;

// 0xcd20_0000..0xcd73_f000. Zunder keeps its documents, form fields,
// script text, layout state and rendered images. Resource input and decode scratch
// are disposable and must never be treated as live state on restart.
// The request slot is empty when captured. Registers, stacks and page
// tables belong to a single incarnation and never enter this buffer.
const CHECKPOINT: u64 = 0xcd20_0000;
// Keep clear of the Linux session at 0xcd80_0000.

impl Window {
    // Keep edits across a user-requested replacement but discard pending
    // operations. No key, click, reply, fetch or file write is redelivered.
    pub(super) fn replace(&mut self, free: u64) -> bool {
        let pages = if self.proc.mode() == WEB_PROCESS {
            WEB_BUFFER
        } else {
            5
        };
        self.header(DRAW, 0, 0, false, free);
        self.transfer_state(pages, false);
        let fresh = self.proc.replace_desktop();
        self.transfer_state(pages, true);
        let ok = fresh && self.check_replacement(DRAW);
        if fresh && !ok {
            self.transfer_state(pages, true);
        }
        unsafe {
            write(self.proc.page(0) + OP, 0);
        }
        self.failed = !ok;
        wipe_checkpoint(pages);
        ok
    }

    fn transfer_state(&self, pages: u64, restore: bool) {
        crate::ensure(CHECKPOINT + pages * PAGE <= 0xcd80_0000, 0xb4a);
        let mut i = 0u64;
        while i < pages {
            let addr = self.proc.page(i);
            let copy = CHECKPOINT + i * PAGE;
            if restore {
                copy_region(addr, copy, PAGE);
            } else {
                copy_region(copy, addr, PAGE);
            }
            // Pages 5..7 are ephemeral drawing commands and JS scratch.
            i = if i == 4 { 8 } else { i + 1 };
        }
    }

    fn check_replacement(&mut self, ev: u64) -> bool {
        // A new document must consume its length, and a completed save
        // must update the dirty bit. Only redeliver passive notifications.
        // Never repeat a key, click, script action or request to EL1.
        let d = self.proc.page(0);
        if ev == WEB_ARRIVED {
            write_cancel(d);
            if self.proc.run() != 0 {
                return false;
            }
        }
        if (ev == LOAD || ev == REPLY || ev == SHOW_INFO) && self.proc.run() != 0 {
            return false;
        }
        unsafe {
            write(d + EVENT, DRAW);
            write(d + A, 0);
            write(d + B, 0);
            write(d + OP, 0);
            write(d + ARG, 0);
            write(d + LEN, 0);
            write(d + NPAINT, 0);
        }
        // Direct call under the normal deadline. A second hang must stop
        // here rather than entering the restart path recursively.
        self.proc.run() == 0
    }

    fn recover(&mut self, id: u64, pages: u64, ev: u64) {
        let attempt = self.proc.timed_out() && watch::allow_restart(id);
        let fresh = attempt && self.proc.restart();
        self.transfer_state(pages, true);
        if fresh && self.check_replacement(ev) {
            unsafe {
                write(self.proc.page(0) + OP, 0);
            }
            watch::restarted(id);
            say!(b"WM PULSE RESTART id=\0");
            crate::hex(id);
            crate::newline();
            return;
        }
        if fresh {
            self.transfer_state(pages, true);
        }
        if attempt {
            watch::restart_failed(id);
        }
        self.failed = true;
        say!(b"APP STOP isolated\r\n\0");
    }

    pub(super) fn run_event(&mut self, ev: u64) -> u64 {
        let id = self.proc.mode();
        let pages = if id == WEB_PROCESS { WEB_BUFFER } else { 5 };
        self.transfer_state(pages, false);
        let op = if self.proc.run() == 0 {
            unsafe { read(self.proc.page(0) + OP) }
        } else {
            self.recover(id, pages, ev);
            0
        };
        wipe_checkpoint(pages);
        op
    }
}

fn wipe_checkpoint(pages: u64) {
    let mut i = 0u64;
    while i < pages {
        clear_page(CHECKPOINT + i * PAGE);
        i = i + 1;
    }
}

// A failed decoder may have consumed part of an untrusted resource.
// Drop the transfer rather than replaying that input on restart.
fn write_cancel(d: u64) {
    unsafe {
        write(d + EVENT, WEB_CANCEL);
    }
}
