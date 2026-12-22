//! Exclusive PIN entry in EL1. Neither the web process nor the renderer
//! receives digit values. The origin comes from the approved EL1 document.
use super::*;
use crate::memory::{put, read};
use crate::{pulse, vault};

#[path = "passkey_list.rs"]
mod list;
pub(crate) use self::list::{choose, unavailable};
pub(super) use self::list::{hit, toolbar};

const LEFT: u64 = 426;
const W: u64 = 508;
const Y: u64 = 491;
const H: u64 = 54;

fn button(x: u64, w: u64, label: u64, fill: u64, ink: u64) {
    panel(x, Y, w, H, 16, fill);
    styled(
        x + ((w - measure(label, 80, BOLD)) >> 1),
        Y + 20,
        label,
        80,
        ink,
        BOLD,
    );
}

fn draw(url: u64, len: u64, stage: u64, typed: u64, error: u64) {
    begin();
    shadow(386, 180, 588, 404, 32);
    glass(386, 180, 588, 404, 32, 0xf5fbfe, 204);
    sheen(386, 180, 588, 32);
    panel(LEFT, 217, 46, 46, 23, 0x0b434b);
    emblem(LEFT + 11, 228, 0, INK);
    styled(LEFT + 60, 233, desktop::OS_NAME.addr(), 20, WHITE, BOLD);
    let title = match stage {
        0 => desktop::PIN_CREATE.addr(),
        1 => desktop::PIN_REPEAT.addr(),
        _ => desktop::PIN_ENTER.addr(),
    };
    let style = if measure(title, 104, LARGE) > W {
        BOLD
    } else {
        LARGE
    };
    styled(LEFT, 291, title, 104, WHITE, style);
    styled(LEFT, 337, url, len, MINT, REGULAR);
    let accent = if error == 0 { MINT } else { 0x983722 };
    panel(LEFT, 379, W, 60, 17, accent);
    panel(LEFT + 2, 381, W - 4, 56, 15, INK);
    let mut i = 0u64;
    while i < typed {
        panel(LEFT + 22 + i * 19, 404, 10, 10, 5, WHITE);
        i = i + 1;
    }
    panel(LEFT + 22 + typed * 19, 397, 2, 24, 1, accent);
    let message = match error {
        1 => desktop::PIN_MISMATCH.addr(),
        2 => desktop::PIN_WRONG.addr(),
        3 => desktop::PIN_EXPIRED.addr(),
        5 => desktop::PIN_LOCKED.addr(),
        _ => desktop::PIN_HINT.addr(),
    };
    styled(
        LEFT,
        455,
        message,
        120,
        if error == 0 { SOFT } else { accent },
        DETAIL,
    );
    button(LEFT, 188, desktop::SCRIPT_CANCEL.addr(), INK, WHITE);
    if error != 3 && error != 5 {
        button(
            LEFT + 202,
            W - 202,
            desktop::LOGIN_NEXT.addr(),
            if typed < 6 { SOFT } else { PEACH },
            INK,
        );
    }
    present();
}

fn field(url: u64, len: u64, dst: u64, stage: u64, mut err: u64, deadline: u64) -> u64 {
    vault::clear(dst, 16);
    let mut n = 0u64;
    let lock_at = pulse::now() + pulse::hz() * login::IDLE_SECONDS;
    let pos = crate::display::last_cursor(false, 992, 566);
    let mut x = pos.x;
    let mut y = pos.y;
    let mut held = false;
    let mut dirty = true;
    loop {
        if pulse::now() >= deadline && err != 3 {
            // Keep consuming digits on expiry until explicit dismissal.
            vault::clear(dst, 16);
            n = 0;
            err = 3;
            dirty = true;
        }
        if dirty {
            draw(url, len, stage, n, err);
            pointer(x, y, true);
            dirty = false;
        }
        let mut key = input::poll();
        if login::active() && (key == login::LOCK || pulse::now() >= lock_at) {
            vault::clear(dst, 16);
            login::lock();
            return 0;
        }
        if key == 0 {
            idle();
            continue;
        }
        if key >> 63 != 0 {
            pointer(x, y, false);
            let cursor = crate::display::cursor(key);
            x = cursor.x;
            y = cursor.y;
            pointer(x, y, true);
            let down = key >> 32 & 1 != 0;
            let click = down && !held && cursor.inside;
            held = down;
            if !click {
                continue;
            }
            if inside(x, y, LEFT, Y, 188, H) {
                return 0;
            }
            if !inside(x, y, LEFT + 202, Y, W - 202, H) || err == 3 {
                continue;
            }
            key = 13;
        }
        if key == 27 || (key == 13 && err == 3) {
            return 0;
        }
        if err == 3 {
            continue;
        }
        if key == 13 {
            if n >= 6 && err == 0 {
                return n;
            }
            n = 0;
            vault::clear(dst, 16);
            err = 4;
        } else if key == 8 {
            if n > 0 {
                n = n - 1;
                unsafe { put(dst + n, 0) }
            }
            err = 0;
        } else if key >= 48 && key <= 57 && n < 12 {
            unsafe { put(dst + n, key) }
            n = n + 1;
            err = 0;
        } else if (key >= 32 && key <= 126) || key >= 256 {
            // An out-of-range digit or a rejected character must not
            // silently turn into acceptance of a shorter PIN.
            vault::clear(dst, 16);
            n = 0;
            err = 4;
        } else {
            continue;
        }
        dirty = true;
    }
}

pub(crate) fn prompt(url: u64, len: u64, dst: u64, setup: bool, retry: bool, deadline: u64) -> u64 {
    if measure(url, len, REGULAR) > W || pulse::now() >= deadline {
        return 0;
    }
    input::login(true);
    if !setup {
        if retry {
            say!(b"PASSKEY RETRY\r\n\0");
        } else {
            say!(b"PASSKEY PIN\r\n\0");
        }
        return field(url, len, dst, 2, if retry { 2 } else { 0 }, deadline);
    }
    let mut error = 0u64;
    loop {
        say!(b"PASSKEY SETUP\r\n\0");
        let n = field(url, len, dst, 0, error, deadline);
        if n == 0 {
            return 0;
        }
        say!(b"PASSKEY REPEAT\r\n\0");
        let m = field(url, len, dst + 16, 1, 0, deadline);
        if m == 0 {
            return 0;
        }
        let diff = unsafe { (read(dst) ^ read(dst + 16)) | (read(dst + 8) ^ read(dst + 24)) };
        vault::clear(dst + 16, 16);
        if diff == 0 && n == m {
            return n;
        }
        say!(b"PASSKEY MISMATCH\r\n\0");
        error = 1;
    }
}

pub(crate) fn locked(url: u64, len: u64) {
    if measure(url, len, REGULAR) > W {
        return;
    }
    draw(url, len, 2, 0, 5);
    let until = pulse::now() + 2 * pulse::hz();
    while pulse::now() < until {
        let key = input::poll();
        if key == login::LOCK && login::active() {
            login::lock();
            break;
        }
        if key == 27 || key == 13 || (key >> 63 != 0 && key >> 32 & 1 != 0) {
            break;
        }
        idle();
    }
}

pub(crate) fn finish() {
    // Drop keystrokes queued during the last key derivation.
    let mut i = 0u64;
    while i < 256 && input::poll() != 0 {
        i = i + 1;
    }
    input::login(false);
}
