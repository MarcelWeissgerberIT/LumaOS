//! Geometry shared by System (EL0) and the window manager (EL1). The
//! kernel recomputes these hit tests from the actual input and window size.
use super::{div, CLICK, KEY, PULSE_STOP};

// System's private page 1. Neither value grants authority over a process.
pub const PAGE_AT: u64 = 80;
pub const DETAILS: u64 = 104;

fn cap(value: u64, limit: u64) -> u64 {
    if value > limit {
        limit
    } else {
        value
    }
}

pub struct Table {
    pub height: u64,
    pub available: u64,
    pub rows: u64,
    pub stride: u64,
}
impl Table {
    pub fn new(h: u64, details: bool) -> Self {
        // The window manager enforces a minimum System height of 390.
        let height = if details {
            112 + cap((h - 390) >> 3, 22)
        } else {
            82 + cap((h - 390) >> 2, 52)
        };
        let available = h - 57 - (191 + height);
        let rows = cap(div(available, 24), 8);
        Self {
            height,
            available,
            rows,
            stride: div(available, rows),
        }
    }
    pub fn start(&self) -> u64 {
        191 + self.height
    }
    pub fn pick(&self, w: u64, ev: u64, a: u64, b: u64) -> u64 {
        let start = self.start();
        if ev == KEY && a >= 49 && a < 49 + self.rows {
            a - 49
        } else if ev == CLICK && a >= 24 && a < w - 24 && b >= start && b < start + self.available {
            div(b - start, self.stride)
        } else {
            self.rows
        }
    }
}

pub fn modal_x(w: u64) -> u64 {
    (w - 464) >> 1
}
pub fn modal_y(h: u64) -> u64 {
    118 + ((h - 366) >> 1)
}

pub struct Button {
    pub x: u64,
    pub y: u64,
    pub w: u64,
    pub h: u64,
    key: u64,
}
impl Button {
    pub fn action(w: u64, h: u64, op: u64) -> Self {
        if op == PULSE_STOP {
            Self {
                x: w - 290,
                y: h - 48,
                w: 124,
                h: 36,
                key: 115,
            }
        } else {
            Self {
                x: w - 154,
                y: h - 48,
                w: 130,
                h: 36,
                key: 114,
            }
        }
    }
    pub fn confirm(w: u64, h: u64) -> Self {
        Self {
            x: modal_x(w) + 238,
            y: modal_y(h) + 158,
            w: 202,
            h: 40,
            key: 13,
        }
    }
    pub fn hit(&self, ev: u64, a: u64, b: u64) -> bool {
        (ev == KEY && a == self.key)
            || (ev == CLICK
                && a >= self.x
                && a < self.x + self.w
                && b >= self.y
                && b < self.y + self.h)
    }
}
