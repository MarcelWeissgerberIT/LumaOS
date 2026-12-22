//! The window manager owns this view, including every hit target.
//! Neither the tab nor a script can request an inventory or an edit.
use super::*;
use crate::memory::byte;

const DANGER: u64 = 0xa53d28;
const FIRST: u64 = 248;
const ROW: u64 = 62;
const FOOTER: u64 = 552;
const PAGE: u64 = 4;
const CHANGE_PIN: u64 = 256;

fn label(x: u64, y: u64, w: u64, text: u64, color: u64, style: u64) {
    let n = measure(text, 104, style);
    if n <= w {
        styled(x + ((w - n) >> 1), y, text, 104, color, style);
    }
}

pub(in crate::desktop) fn hit(x: u64, y: u64, w: u64) -> bool {
    inside(x, y, w - 322, 10, 140, 34)
}

pub(in crate::desktop) fn toolbar(x: u64, y: u64, w: u64, hover: bool) {
    let left = x + w - 322;
    panel(
        left,
        y + 10,
        140,
        34,
        17,
        if hover { MINT } else { 0xd9eeeb },
    );
    label(
        left,
        y + 21,
        140,
        desktop::KEYS_TITLE.addr(),
        if hover { INK } else { PEACH },
        BOLD,
    );
}

fn action(x: u64, y: u64, w: u64, h: u64, text: u64, fill: u64, ink: u64) {
    panel(x, y, w, h, 14, fill);
    label(x, y + (h >> 1) - 7, w, text, ink, BOLD);
}

fn card(y: u64, h: u64) {
    begin();
    shadow(310, y, 740, h, 32);
    glass(310, y, 740, h, 32, 0xf5fbfe, 214);
    sheen(310, y, 740, 32);
}

fn row(index: u64, y: u64, selected: bool) {
    let item = vault::passkeys::entry(index);
    let dark = if selected { INK } else { WHITE };
    let secondary = if selected { 0xbfeae2 } else { SOFT };
    panel(350, y, 660, 56, 14, if selected { 0x09695f } else { INK });
    let mode = if item.resident {
        desktop::KEYS_RESIDENT.addr()
    } else {
        desktop::KEYS_BY_ID.addr()
    };
    let mut name = item.host;
    let mut n = item.len;
    if n == 0 || measure(name, n, REGULAR) > 430 {
        name = desktop::KEYS_UNKNOWN.addr();
        n = 104;
    }
    styled(368, y + 11, name, n, dark, REGULAR);
    // Six public ID bytes distinguish credentials at the same host.
    let mut short = 0u64;
    let mut i = 0u64;
    let hex = b"0123456789ABCDEF" as *const _ as u64;
    while i < 12 {
        let v = unsafe { byte(item.short_id + (i >> 1)) };
        let ch = unsafe { byte(hex + ((v >> (4 - ((i & 1) << 2))) & 15)) };
        short = short | (ch << ((i & 3) * 8));
        if i & 3 == 3 {
            styled(
                368 + (i >> 2) * 47,
                y + 34,
                &short as *const u64 as u64,
                4,
                secondary,
                DETAIL,
            );
            short = 0;
        }
        i = i + 1;
    }
    label(809, y + 22, 185, mode, dark, DETAIL);
}

fn confirm(index: u64) {
    card(218, 332);
    styled(350, 260, desktop::KEYS_CONFIRM.addr(), 104, WHITE, LARGE);
    row(index, 318, false);
    styled(350, 403, desktop::KEYS_WARN.addr(), 104, SOFT, DETAIL);
    action(350, 465, 300, 52, desktop::SCRIPT_CANCEL.addr(), INK, WHITE);
    action(665, 465, 345, 52, desktop::KEYS_DELETE.addr(), DANGER, INK);
    present();
}

fn draw_list(count: u64, selected: u64, notice: u64) {
    card(128, 512);
    panel(350, 157, 50, 50, 25, 0x0b434b);
    emblem(363, 170, 0, INK);
    styled(417, 158, desktop::KEYS_TITLE.addr(), 104, WHITE, LARGE);
    styled(418, 202, desktop::KEYS_LOCAL.addr(), 104, SOFT, DETAIL);
    action(864, 157, 146, 40, desktop::SCRIPT_CLOSE.addr(), INK, WHITE);
    if count == 0 {
        label(
            350,
            350,
            660,
            if notice == 3 {
                desktop::KEYS_ERROR.addr()
            } else {
                desktop::KEYS_EMPTY.addr()
            },
            if notice == 3 { DANGER } else { WHITE },
            if notice == 3 { DETAIL } else { BOLD },
        );
    } else {
        let first = selected & 0xfc;
        let mut i = 0u64;
        while i < PAGE && first + i < count {
            row(first + i, FIRST + i * ROW, first + i == selected);
            i = i + 1;
        }
        let hint = if notice == 1 {
            desktop::KEYS_PIN_OK.addr()
        } else if notice == 2 {
            desktop::KEYS_REMOVED.addr()
        } else {
            desktop::KEYS_HINT.addr()
        };
        styled(
            350,
            511,
            hint,
            104,
            if notice == 0 { SOFT } else { MINT },
            DETAIL,
        );
        action(
            350,
            FOOTER,
            48,
            48,
            b"<\0" as *const _ as u64,
            INK,
            if selected > 0 { WHITE } else { LINE },
        );
        action(
            406,
            FOOTER,
            48,
            48,
            b">\0" as *const _ as u64,
            INK,
            if selected + 1 < count { WHITE } else { LINE },
        );
        number(470, FOOTER + 16, selected + 1, SOFT);
        styled(499, FOOTER + 17, b"/" as *const _ as u64, 1, SOFT, DETAIL);
        number(515, FOOTER + 16, count, SOFT);
        action(
            575,
            FOOTER,
            245,
            48,
            desktop::KEYS_CHANGE.addr(),
            PEACH,
            INK,
        );
        action(
            838,
            FOOTER,
            172,
            48,
            desktop::KEYS_DELETE.addr(),
            0xffe6de,
            DANGER,
        );
    }
    present();
}

fn click(x: u64, y: u64, confirm: bool) -> u64 {
    if confirm {
        if inside(x, y, 350, 465, 300, 52) {
            return 27;
        }
        if inside(x, y, 665, 465, 345, 52) {
            return 13;
        }
        return 0;
    }
    if inside(x, y, 864, 157, 146, 40) {
        return 27;
    }
    if inside(x, y, 350, FOOTER, 48, 48) {
        return 141;
    }
    if inside(x, y, 406, FOOTER, 48, 48) {
        return 143;
    }
    if inside(x, y, 575, FOOTER, 245, 48) {
        return 112;
    }
    if inside(x, y, 838, FOOTER, 172, 48) {
        return 127;
    }
    if inside(x, y, 350, FIRST, 660, PAGE * ROW) {
        let i = div(y - FIRST, ROW);
        if y - FIRST - i * ROW < 56 {
            return 200 + i;
        }
    }
    0
}

// Return a one-based index only after a separate delete confirmation.
// Bit 8 selects a PIN change instead. Zero cancels the management session.
pub(crate) fn choose(count: u64, mut selected: u64, mut notice: u64) -> u64 {
    let pos = crate::display::last_cursor(false, 1062, 618);
    let mut x = pos.x;
    let mut y = pos.y;
    let mut held = false;
    let mut dirty = true;
    let mut confirming = false;
    let mut last = pulse::now();
    loop {
        if dirty {
            if confirming {
                confirm(selected);
                say!(b"PASSKEY CONFIRM\r\n\0");
            } else {
                draw_list(count, selected, notice);
                if count == 0 {
                    say!(b"PASSKEY EMPTY\r\n\0");
                } else {
                    say!(b"PASSKEY LIST\r\n\0");
                }
            }
            pointer(x, y, true);
            dirty = false;
        }
        let mut key = input::poll_ui();
        if key == login::LOCK && login::active() {
            login::lock();
            return 0;
        }
        if pulse::now() - last >= pulse::hz() * 60 {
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
            let wheel = input::wheel(key);
            if wheel != 0 {
                if confirming
                    || held
                    || !cursor.inside
                    || !inside(x, y, 350, FIRST, 660, PAGE * ROW)
                {
                    continue;
                }
                key = if wheel == 1 { 141 } else { 143 };
            } else {
                let down = key >> 32 & 1 != 0;
                let press = down && !held && cursor.inside;
                held = down;
                if !press {
                    continue;
                }
                key = click(x, y, confirming);
            }
        }
        if key == 27 {
            if !confirming {
                return 0;
            }
            confirming = false;
        } else if count == 0 {
            continue;
        } else if confirming {
            if key == 13 {
                return selected + 1;
            }
            continue;
        } else if key == 127 {
            confirming = true;
        } else if key == 112 || key == 80 {
            return CHANGE_PIN | (selected + 1);
        } else if (key == 140 || key == 141) && selected != 0 {
            selected = selected - 1;
        } else if (key == 142 || key == 143) && selected + 1 < count {
            selected = selected + 1;
        } else if key >= 200 && key < 204 && (selected & 0xfc) + key - 200 < count {
            selected = (selected & 0xfc) + key - 200;
        } else {
            continue;
        }
        last = pulse::now();
        notice = 0;
        dirty = true;
    }
}

pub(crate) fn unavailable() {
    choose(0, 0, 3);
}
