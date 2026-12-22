//! Only the window manager can request full screen. Keep the native
//! address bar and all permission controls, including the exit button.
use super::*;

pub(super) struct Placement {
    x: u64,
    y: u64,
    w: u64,
    h: u64,
}
impl Placement {
    pub(super) fn empty() -> Self {
        Self {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        }
    }
}

pub(super) fn hit(x: u64, y: u64, width: u64) -> bool {
    inside(x, y, width - 456, 10, 126, 34)
}

impl Desktop {
    pub(super) fn full(&self) -> bool {
        self.placement.w != 0
    }

    pub(super) fn leave_full(&mut self) {
        if !self.full() {
            return;
        }
        self.web.x = self.placement.x;
        self.web.y = self.placement.y;
        self.web.w = self.placement.w;
        self.web.h = self.placement.h;
        self.placement.w = 0;
        say!(b"WM WEB WINDOW\r\n\0");
    }

    pub(super) fn toggle_full(&mut self) {
        if self.full() {
            self.leave_full();
            return;
        }
        if self.front() != WEB || self.search {
            return;
        }
        self.control.clear();
        self.drag = NONE;
        self.resizing = false;
        let w = &mut self.web;
        self.placement = Placement {
            x: w.x,
            y: w.y,
            w: w.w,
            h: w.h,
        };
        let frame = crate::display::layout();
        w.x = 0;
        w.y = 0;
        w.w = frame.width;
        w.h = frame.height;
        say!(b"WM WEB FULL\r\n\0");
    }

    pub(super) fn full_button(&self, x: u64, y: u64, w: u64, over: bool) {
        let p = if self.full() {
            desktop::WEB_WINDOW.addr()
        } else {
            desktop::WEB_FULL.addr()
        };
        let left = x + w - 456;
        panel(left, y + 10, 126, 34, 17, if over { MINT } else { INK });
        let width = measure(p, 32, REGULAR);
        if width <= 126 {
            styled(
                left + ((126 - width) >> 1),
                y + 21,
                p,
                32,
                if over { INK } else { WHITE },
                REGULAR,
            );
        }
    }

    // Only the browser is visible. Desktop shortcuts, snap controls, the
    // credentials manager and the OS lock shortcut still belong to EL1.
    pub(super) fn full_click(&mut self, frames: &mut Frames, kernel: u64) {
        let x = self.mx;
        let y = self.my;
        let button = button_at(x, y, self.web.w);
        if button != 0 {
            self.leave_full();
            match button {
                1 => self.snap(WEB, true),
                2 => self.snap(WEB, false),
                4 => self.request_close(WEB, frames),
                _ => {}
            }
        } else if y >= 54 {
            self.dispatch(WEB, CLICK, x, y, frames, kernel);
        }
    }
}
