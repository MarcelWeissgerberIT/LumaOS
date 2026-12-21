//! EL1 owns both the disclosure and the host action. An isolated app may
//! show its Updates tab but cannot supply a URL, a payload or a request.
//! Boot flags are local to the VM. They never enter user pages or LumaFS.
use super::*;
use crate::memory::read;

const STATUS: u64 = 0xc300_d080;
const COOKIE: u64 = 0xc300_d050;
const CHECK_QUEUED: u64 = 9;
const PREPARE_QUEUED: u64 = 10;
pub(super) const HOVER: u64 = 26;

pub(super) struct Updates {
    state: u64,
    pub(super) presented: bool,
}

impl Window {
    pub(super) fn updates_open(&self) -> bool {
        !self.failed && !self.stopped() && unsafe { read(self.proc.page(1)) == UPDATES_TAB }
    }
}

struct Card {
    x: u64,
    y: u64,
    width: u64,
}

impl Card {
    fn new(win: &Window) -> Self {
        let width = bound(win.w - 48, 512, 650);
        Self {
            x: win.x + ((win.w - width) >> 1),
            y: win.y + 124 + ((win.h - 390) >> 1),
            width,
        }
    }

    fn line(&self, y: u64, message: u64) {
        let style = if measure(message, TEXT_BYTES, REGULAR) <= self.width - 48 {
            REGULAR
        } else {
            DETAIL
        };
        styled(self.x + 24, self.y + y, message, TEXT_BYTES, SOFT, style);
    }
}

impl Updates {
    pub(super) fn boot() -> Self {
        let status = unsafe { read(STATUS) };
        let enabled = status <= 8 && unsafe { read(COOKIE) != 0 };
        Self {
            state: if enabled { status } else { 0 },
            presented: false,
        }
    }

    fn action(&self) -> u64 {
        match self.state {
            1 | 2 | 5 | 6 | 8 => b'C' as u64,
            3 => b'P' as u64,
            _ => 0,
        }
    }

    pub(super) fn hit(&self, win: &Window, x: u64, y: u64) -> bool {
        let card = Card::new(win);
        let left = card.x + 24;
        let top = card.y + 184;
        let width = card.width - 48;
        if self.action() == 0 || !inside(x, y, left, top, width, 42) {
            return false;
        }
        // A click in the transparent corner of the button is not consent.
        let col = x - left;
        let row = y - top;
        coverage(
            if col < width >> 1 {
                col
            } else {
                width - 1 - col
            },
            if row < 21 { row } else { 41 - row },
            13,
        ) == 255
    }

    // Only the foreground pointer-down path reaches here, after present().
    // One fixed frame per boot, using the existing preference channel. No
    // app or model text, paths or filenames are forwarded to the launcher.
    pub(super) fn request(&mut self) {
        let cookie = unsafe { read(COOKIE) };
        let action = self.action();
        if action == 0 || cookie == 0 {
            return;
        }
        self.state = if self.state == 3 {
            PREPARE_QUEUED
        } else {
            CHECK_QUEUED
        };
        unsafe {
            crate::uart_byte(30);
            crate::hex(cookie);
            crate::uart_byte(action);
            crate::uart_byte(31);
        }
    }

    fn status(&self) -> u64 {
        match self.state {
            1 => desktop::UPDATE_UNCHECKED.addr(),
            2 => desktop::UPDATE_CURRENT.addr(),
            3 => desktop::UPDATE_AVAILABLE.addr(),
            4 => desktop::UPDATE_STAGED.addr(),
            5 => desktop::UPDATE_RESTORED.addr(),
            6 => desktop::UPDATE_FAILED.addr(),
            7 => desktop::UPDATE_TRIAL.addr(),
            8 => desktop::UPDATE_SUCCESS.addr(),
            CHECK_QUEUED => desktop::UPDATE_CHECK_PENDING.addr(),
            PREPARE_QUEUED => desktop::UPDATE_PREPARE_PENDING.addr(),
            _ => desktop::UPDATE_DISABLED.addr(),
        }
    }

    pub(super) fn draw(&self, win: &Window, hovered: bool) {
        let card = Card::new(win);
        let x = card.x;
        let y = card.y;
        let width = card.width;
        let accent = match self.state {
            0 => SOFT,
            5 | 6 => 0x984409,
            _ => PEACH,
        };
        panel(x, y, width, 246, 18, INK);
        panel(x + 24, y + 19, 46, 46, 23, 0x0b434b);
        emblem(x + 35, y + 30, 0, INK);
        styled(
            x + 84,
            y + 23,
            desktop::OS_VERSION.addr(),
            TEXT_BYTES,
            WHITE,
            BOLD,
        );
        styled(
            x + 84,
            y + 47,
            desktop::UPDATE_CHANNEL.addr(),
            TEXT_BYTES,
            SOFT,
            DETAIL,
        );
        rect(x + 24, y + 81, width - 48, 1, LINE);
        let title = self.status();
        let style = if measure(title, TEXT_BYTES, LARGE) <= width - 48 {
            LARGE
        } else {
            BOLD
        };
        let shift = if self.action() == 0 { 14 } else { 0 };
        styled(x + 24, y + 97 + shift, title, TEXT_BYTES, accent, style);
        let first = match self.state {
            0 => desktop::UPDATE_APP_HINT.addr(),
            3 | PREPARE_QUEUED => desktop::UPDATE_DOWNLOAD_HINT.addr(),
            4 => desktop::UPDATE_STAGE_HINT.addr(),
            7 => desktop::UPDATE_TRIAL_HINT.addr(),
            _ => desktop::UPDATE_CHECK_HINT.addr(),
        };
        let second = match self.state {
            0 => desktop::UPDATE_LOCAL_HINT.addr(),
            3 | 4 | 7 | PREPARE_QUEUED => desktop::UPDATE_ROLLBACK_HINT.addr(),
            _ => desktop::UPDATE_RESULT_HINT.addr(),
        };
        card.line(132 + shift, first);
        card.line(155 + shift, second);
        if self.action() != 0 {
            let caption = if self.state == 3 {
                desktop::UPDATE_PREPARE.addr()
            } else {
                desktop::UPDATE_CHECK.addr()
            };
            panel(
                x + 24,
                y + 184,
                width - 48,
                42,
                13,
                if hovered { 0x07524f } else { PEACH },
            );
            centered(x + 24, y + 198, width - 48, caption, INK);
        }
    }
}
