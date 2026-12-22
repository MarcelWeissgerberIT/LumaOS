//! Only the boot CPU owns this state. Account names are persisted in LumaFS.
//! The lock reuses the already mounted volume key. No password verifier is saved.
use super::{idle, input, local_minute, login_view, pointer, wallpaper};
use crate::memory::{byte, put, read, write};
use crate::vault::{clear, copy};
use crate::{account_kdf, pulse, vault};

const MODE: u64 = 0xc300_d078;
const NAME: u64 = 0xc300_d100; // kernel-only boot configuration page
const SALT: u64 = NAME + 32;
const FIELD: u64 = SALT + 32;
const FIRST: u64 = FIELD + 96;
const KEY: u64 = FIRST + 96;
const COUNT: u64 = KEY + 32;
const FAILURES: u64 = COUNT + 8;
const DELAY: u64 = FAILURES + 8;
const MIN: u64 = 15;
const MAX: u64 = 96;
pub(crate) const LOCK: u64 = 151;
pub(super) const IDLE_SECONDS: u64 = 300;

pub(crate) fn active() -> bool {
    let mode = unsafe { read(MODE) };
    mode == 1 || mode == 2
}

pub(crate) fn valid_boot(gui: bool, volume: bool) -> bool {
    match unsafe { read(MODE) } {
        0 => true,
        1 | 2 => gui && volume,
        3 => !gui && volume,
        _ => false,
    }
}

pub(crate) fn terminal_setup() -> bool {
    unsafe { read(MODE) == 3 }
}

pub(crate) fn terminal_name() {
    say!(b"ACCOUNT READY\r\n\0");
    clear(NAME, 32);
    let mut i = 0u64;
    while i < 20 {
        unsafe {
            put(NAME + i, crate::uart_get());
        }
        i = i + 1;
    }
    crate::ensure(valid_name(NAME), 0xc23);
}

pub(crate) fn creating() -> bool {
    unsafe { read(MODE) == 2 }
}

pub(super) fn devices() -> u64 {
    unsafe { read(COUNT) }
}

pub(crate) fn begin(salt: u64) {
    crate::ensure(unsafe { read(MODE) <= 2 }, 0xc20);
    clear(NAME, DELAY + 8 - NAME);
    copy(SALT, salt, 32);
    let count = input::init();
    crate::ensure(count > 0, 0xc21);
    unsafe {
        write(COUNT, count);
    }
    wallpaper(false);
}

fn allowed(c: u64) -> bool {
    (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 45 || c == 95
}
fn valid_name(name: u64) -> bool {
    let mut i = 0u64;
    while i < 20 && allowed(unsafe { byte(name + i) }) {
        i = i + 1;
    }
    i >= 3 && unsafe { byte(name + i) == 0 }
}

pub(crate) fn name() -> u64 {
    NAME
}

fn same(a: u64, b: u64, len: u64) -> bool {
    let mut diff = 0u64;
    let mut i = 0u64;
    while i < len {
        unsafe {
            diff = diff | (read(a + i) ^ read(b + i));
        }
        i = i + 8;
    }
    diff == 0
}

fn show(stage: u64, len: u64, err: u64) {
    login_view::draw(stage, NAME, len, err, local_minute());
}

// The desktop's event loop is not running while a prompt owns the keyboard.
// Never forward control combinations, pointer events or password text to apps.
fn prompt(stage: u64, initial: u64) -> u64 {
    input::login(true);
    let field = if stage == 0 { NAME } else { FIELD };
    let max = if stage == 0 { 20u64 } else { MAX };
    clear(field, if stage == 0 { 24 } else { MAX });
    let mut n = 0u64;
    let mut chars = 0u64;
    let mut err = initial;
    let mut minute = local_minute();
    let mut held = false;
    let pos = crate::display::last_cursor(false, 660, 540);
    let mut x = pos.x;
    let mut y = pos.y;
    let mut dirty = true;
    loop {
        if dirty || local_minute() != minute {
            minute = local_minute();
            show(stage, chars, err);
            pointer(x, y, true);
            dirty = false;
        }
        let mut key = input::poll();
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
            let submit = down && !held && cursor.inside && login_view::submit(x, y);
            held = down;
            if !submit {
                continue;
            }
            key = 13;
        }
        if key == 27 && (stage == 1 || stage == 2) {
            clear(FIELD, 2 * MAX);
            return 0;
        }
        let wide = key >= 256 + 192 && key <= 256 + 255;
        if key == 13 {
            if err == 1 || err == 7 {
                // A rejected character must never turn Enter into implicit
                // acceptance of a shorter name or password.
                clear(field, if stage == 0 { 24 } else { MAX });
                chars = 0;
                n = 0;
            } else if stage == 0 && !valid_name(NAME) {
                err = 1;
            } else if (stage == 1 || stage == 2) && chars < MIN {
                err = 2;
            } else if n == 0 {
                continue;
            } else {
                return n;
            }
        } else if key == 8 {
            if n > 0 {
                n = n - 1;
                chars = chars - 1;
                unsafe {
                    if byte(field + n) >= 128 && n > 0 {
                        put(field + n, 0);
                        n = n - 1;
                    }
                    put(field + n, 0);
                }
            }
            err = 0;
        } else if (key >= 32 && key <= 126) || wide {
            let bytes = if wide { 2u64 } else { 1 };
            if n + bytes > max || (stage == 0 && !allowed(key)) {
                err = if stage == 0 { 1 } else { 7 };
            } else {
                unsafe {
                    if wide {
                        put(field + n, 0xc3);
                        put(field + n + 1, 0x80 | (key & 63));
                    } else {
                        put(field + n, key);
                    }
                }
                n = n + bytes;
                chars = chars + 1;
                err = 0;
            }
        } else {
            continue;
        }
        dirty = true;
    }
}

pub(crate) fn choose_name() {
    say!(b"ACCOUNT NAME\r\n\0");
    prompt(0, 0);
}

fn derive(n: u64, out: u64) {
    show(4, 0, 0);
    account_kdf::derive(FIELD, n, SALT, out);
    clear(FIELD, 2 * MAX);
}

pub(crate) fn create(out: u64) {
    loop {
        choose_name();
        let mut err = 0u64;
        loop {
            say!(b"ACCOUNT PASSWORD\r\n\0");
            let n = prompt(1, err);
            if n == 0 {
                break;
            }
            copy(FIRST, FIELD, MAX);
            say!(b"ACCOUNT REPEAT\r\n\0");
            let m = prompt(2, 0);
            if m == 0 {
                err = 0;
                continue;
            }
            let valid = same(FIRST, FIELD, MAX) && n == m;
            clear(FIRST, MAX);
            if valid {
                derive(n, out);
                return;
            }
            clear(FIELD, MAX);
            err = 3;
            say!(b"ACCOUNT MISMATCH\r\n\0");
        }
    }
}

pub(crate) fn load_name(src: u64) -> bool {
    if !valid_name(src) {
        return false;
    }
    copy(NAME, src, 24);
    true
}

pub(crate) fn attempt(out: u64, locked: bool) {
    let attempts = unsafe { read(FAILURES) };
    if attempts >= 3 {
        show(if locked { 3 } else { 5 }, 0, 5);
        while pulse::now() < unsafe { read(DELAY) } {
            input::poll();
            idle();
        }
    }
    say!(b"ACCOUNT AUTH\r\n\0");
    let n = prompt(if locked { 3 } else { 5 }, if attempts > 0 { 4 } else { 0 });
    derive(n, out);
}

pub(crate) fn denied() {
    let attempts = unsafe { read(FAILURES) };
    let count = if attempts < 8 { attempts + 1 } else { 8u64 };
    unsafe {
        write(FAILURES, count);
        if count >= 3 {
            write(DELAY, pulse::now() + (pulse::hz() << (count - 3)));
        }
    }
    say!(b"ACCOUNT DENIED\r\n\0");
}
pub(crate) fn accepted() {
    clear(FAILURES, 16);
    clear(FIELD, 2 * MAX + 32);
    // Discard input queued during key derivation before handing focus back.
    let mut i = 0u64;
    while i < 256 && input::poll() != 0 {
        i = i + 1;
    }
    input::login(false);
    say!(b"ACCOUNT OPEN\r\n\0");
}
pub(crate) fn failed() {
    clear(FIELD, 2 * MAX + 32);
    show(4, 0, 6);
}

pub(super) fn lock() {
    say!(b"ACCOUNT LOCKED\r\n\0");
    loop {
        attempt(KEY, true);
        let valid = vault::session_matches(KEY);
        clear(KEY, 32);
        if valid {
            accepted();
            return;
        }
        denied();
    }
}

pub(super) fn lock_button(e: u64) -> bool {
    if e >> 63 == 0 || e >> 32 & 1 == 0 {
        return false;
    }
    let p = crate::display::cursor(e);
    p.inside && super::inside(p.x, p.y, 177, 10, 42, 42)
}
