//! Local account setup and unlock. The renderer never receives the password.
use super::*;

const LEFT: u64 = 168;
const FORM: u64 = 432;
const ACTION_Y: u64 = 508;
const ACTION_H: u64 = 54;
const ALERT: u64 = 0x983722;

pub(super) fn submit(x: u64, y: u64) -> bool {
    inside(x, y, LEFT, ACTION_Y, FORM, ACTION_H)
}

fn clock(minutes: u64) {
    if minutes >= 1440 {
        return;
    }
    let h = div(minutes, 60);
    let m = minutes - h * 60;
    let ht = div(h, 10);
    let mt = div(m, 10);
    let digits = (48 + ht)
        | ((48 + h - ht * 10) << 8)
        | (58 << 16)
        | ((48 + mt) << 24)
        | ((48 + m - mt * 10) << 32);
    let p = &digits as *const u64 as u64;
    styled(WIDTH - 48 - measure(p, 5, LARGE), 38, p, 5, INK, LARGE);
}

fn card(y: u64, h: u64, stage: u64) {
    shadow(128, y, 512, h, 32);
    glass(128, y, 512, h, 32, 0xf5fbfe, 185);
    sheen(128, y, 512, 32);
    panel(LEFT, y + 36, 46, 46, 23, 0x0b434b);
    emblem(LEFT + 11, y + 47, 0, INK);
    styled(LEFT + 59, y + 52, desktop::OS_NAME.addr(), 20, WHITE, BOLD);
    if stage < 3 && crate::desktop::login::creating() {
        let mut i = 0u64;
        while i < 3 {
            let color = if i <= stage { MINT } else { 0xb3cdd0 };
            panel(486 + i * 40, y + 57, 34, 5, 2, color);
            i = i + 1;
        }
    }
}

fn message(error: u64) -> u64 {
    match error {
        1 => desktop::LOGIN_NAME_HINT.addr(),
        2 => desktop::LOGIN_MIN.addr(),
        3 => desktop::LOGIN_MISMATCH.addr(),
        4 => desktop::LOGIN_WRONG.addr(),
        5 => desktop::LOGIN_RETRY.addr(),
        6 => desktop::LOGIN_FAILED.addr(),
        7 => desktop::LOGIN_MAX.addr(),
        _ => 0u64,
    }
}

fn heading(stage: u64, name: u64) {
    let show_name = stage == 3 && measure(name, 20, REGULAR) > 0;
    let title = match stage {
        0 => desktop::LOGIN_WELCOME.addr(),
        1 => desktop::LOGIN_CREATE.addr(),
        2 => desktop::LOGIN_CONFIRM.addr(),
        _ if show_name => name,
        _ => desktop::LOGIN_RETURN.addr(),
    };
    let subtitle = match stage {
        0 => desktop::LOGIN_LOCAL.addr(),
        1 => desktop::LOGIN_KEEP.addr(),
        2 => desktop::LOGIN_REPEAT.addr(),
        5 => desktop::LOGIN_EXISTING.addr(),
        _ if show_name => desktop::LOGIN_RETURN.addr(),
        _ => 0u64,
    };
    let limit = if show_name { 20 } else { 104 };
    let style = if measure(title, limit, LARGE) > FORM {
        BOLD
    } else {
        LARGE
    };
    styled(LEFT, 274, title, limit, WHITE, style);
    if subtitle != 0 {
        styled(LEFT, 318, subtitle, 104, SOFT, REGULAR);
    }
}

fn field_label(stage: u64) {
    let label = match stage {
        0 => desktop::LOGIN_NAME.addr(),
        2 => desktop::LOGIN_AGAIN.addr(),
        _ => desktop::LOGIN_PASSWORD.addr(),
    };
    styled(LEFT, 366, label, 80, WHITE, BOLD);
    if stage != 0 {
        let layout = desktop::LOGIN_LAYOUT.addr();
        let x = LEFT + measure(label, 80, BOLD) + 12;
        let w = measure(layout, 40, DETAIL);
        lens(x, 361, w + 16, 24, 7, INK, 159);
        styled(x + 8, 367, layout, 40, SOFT, DETAIL);
    }
    if stage == 1 || stage == 2 {
        let back = desktop::FLY_BACK.addr();
        let esc = desktop::ESCAPE_KEY.addr();
        let x = LEFT + FORM - measure(back, 40, DETAIL);
        let w = measure(esc, 40, DETAIL);
        lens(x - w - 24, 361, w + 16, 24, 7, INK, 159);
        styled(x - w - 16, 367, esc, 40, SOFT, DETAIL);
        styled(x, 367, back, 40, SOFT, DETAIL);
    }
}

fn masked(typed: u64) -> u64 {
    let count = bound(typed, 0, 96);
    if count == 0 {
        return 0;
    }
    // Fit all 96 marks and the caret without scrolling or exposing any glyphs.
    let step = bound(div(388, count), 4, 13);
    let r = if step >= 10 {
        4
    } else if step >= 6 {
        2
    } else {
        1
    };
    let mut i = 0u64;
    while i < count {
        panel(LEFT + 18 + i * step, 420 - r, r * 2, r * 2, r, WHITE);
        i = i + 1;
    }
    count * step
}

fn field(stage: u64, name: u64, typed: u64, warning: u64) {
    field_label(stage);
    let accent = if warning == 0 { MINT } else { ALERT };
    panel(LEFT, 391, FORM, 58, 16, accent);
    panel(LEFT + 2, 393, FORM - 4, 54, 14, INK);
    let advance = if stage == 0 {
        styled(LEFT + 18, 413, name, 20, WHITE, REGULAR);
        measure(name, 20, REGULAR)
    } else {
        masked(typed)
    };
    panel(LEFT + 18 + advance, 408, 2, 24, 1, accent);
    if warning != 0 {
        styled(LEFT, 466, warning, 104, ALERT, DETAIL);
    } else if stage == 0 {
        styled(
            LEFT,
            466,
            desktop::LOGIN_NAME_HINT.addr(),
            104,
            SOFT,
            DETAIL,
        );
    } else if stage == 1 {
        styled(LEFT, 466, desktop::LOGIN_SIZE.addr(), 104, SOFT, DETAIL);
    }
}

fn action(stage: u64) {
    let label = match stage {
        0 if !crate::desktop::login::creating() => desktop::LOGIN_FINISH.addr(),
        0 | 1 => desktop::LOGIN_NEXT.addr(),
        2 => desktop::LOGIN_FINISH.addr(),
        5 => desktop::LOGIN_SIGN_IN.addr(),
        _ => desktop::LOGIN_UNLOCK.addr(),
    };
    panel(LEFT, ACTION_Y, FORM, ACTION_H, 16, 0x006c62);
    let w = measure(label, 80, BOLD);
    styled(
        LEFT + ((FORM - w) >> 1),
        ACTION_Y + 20,
        label,
        80,
        INK,
        BOLD,
    );
    let enter = desktop::ENTER_KEY.addr();
    let w = measure(enter, 40, DETAIL);
    lens(522, ACTION_Y + 13, 66, 28, 8, INK, 33);
    styled(555 - (w >> 1), ACTION_Y + 21, enter, 40, INK, DETAIL);
}

pub(super) fn draw(stage: u64, name: u64, typed: u64, error: u64, minutes: u64) {
    begin();
    clock(minutes);
    let warning = message(error);
    if stage == 4 {
        card(255, 258, stage);
        if warning == 0 {
            styled(LEFT, 367, desktop::LOGIN_WAIT.addr(), 80, WHITE, LARGE);
            styled(LEFT, 416, desktop::LOGIN_PREPARE.addr(), 80, SOFT, REGULAR);
            panel(LEFT, 465, 10, 10, 5, MINT);
            panel(LEFT + 21, 465, 10, 10, 5, 0x619c9a);
            panel(LEFT + 42, 465, 10, 10, 5, 0xaccacb);
        } else {
            styled(LEFT, 383, warning, 104, ALERT, BOLD);
        }
    } else {
        card(170, 428, stage);
        heading(stage, name);
        field(stage, name, typed, warning);
        action(stage);
    }
    present();
}
