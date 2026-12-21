//! The local home page and empty tabs share shortcuts.
//! The home page HTML stays available for text search.
use super::*;

pub(super) fn visible(ui: &App) -> bool {
    let code = get(ui.s + STATUS_CODE);
    !find::active(ui)
        && (code == 0
            || (code == LOCAL_PAGE
                && eq(
                    ui.d + FIELD + URL_LIMIT,
                    get(ui.s + CURRENT),
                    ptr!(b"luma://start\0"),
                )))
}

fn shortcut(ui: &App, x: u64, y: u64, key: u64, name: u64) {
    ui.control(x, y, 62, 26, 7, LIT);
    ui.center(x, y + 6, 62, WHITE, key);
    ui.small(x + 73, y + 7, SOFT, name);
}

// Use the same geometry for drawing and hit testing.
// These shortcuts can open only the three built-in addresses.
pub(super) fn page(ui: &App) {
    let wide = ui.w >= 700;
    let left = if wide { 56u64 } else { 38u64 };
    let gap = if wide { 16u64 } else { 10u64 };
    let width = div(ui.w - left * 2 - gap * 2, 3);
    let top = 254 + ((ui.h - 508) >> 2);
    let height = ui.h - top - 134;
    let inset = if wide { 20u64 } else { 13u64 };
    let keys = ui.h - 113;
    let more = tabs::room(ui);
    if ui.hit(left, keys, 62, 26) {
        restore_address(ui);
        set(ui.s + EDIT, 5);
        return;
    }
    if ui.hit(left + width + gap, keys, 62, 26) {
        tabs::shortcut(ui, more);
        return;
    }
    if ui.hit(left + 2 * (width + gap), keys, 62, 26) {
        find::toggle(ui);
        return;
    }
    if ui.ev == DRAW {
        set(ui.s + LAST, 0);
        set(ui.s + SCROLL, 0);
        ui.title(left, top - 74, WHITE, web::WELCOME_TITLE.addr());
        ui.label(
            left,
            top - 34,
            SOFT,
            if wide {
                web::WELCOME_HINT.addr()
            } else {
                web::WELCOME_HINT_SHORT.addr()
            },
        );
        shortcut(
            ui,
            left,
            keys,
            web::ADDRESS_SHORTCUT.addr(),
            web::ADDRESS.addr(),
        );
        if more {
            shortcut(
                ui,
                left + width + gap,
                keys,
                web::NEW_TAB_SHORTCUT.addr(),
                web::NEW_TAB.addr(),
            );
        } else {
            shortcut(
                ui,
                left + width + gap,
                keys,
                web::CLOSE_TAB_SHORTCUT.addr(),
                web::CLOSE_TAB.addr(),
            );
        }
        shortcut(
            ui,
            left + 2 * (width + gap),
            keys,
            web::FIND_SHORTCUT.addr(),
            web::FIND.addr(),
        );
    }
    let mut i = 0u64;
    while i < 3 {
        let x = left + i * (width + gap);
        if ui.hit(x, top, width, height) {
            let url = match i {
                0 => ptr!(b"luma://agent\0"),
                1 => ptr!(b"luma://models\0"),
                _ => ptr!(b"luma://help\0"),
            };
            let n = string(url);
            address(ui, url, n);
            request(ui, n);
            return;
        }
        if ui.ev == DRAW {
            ui.control(
                x,
                top,
                width,
                height,
                16,
                match i {
                    0 => 0xe9f5f2,
                    1 => 0xeff3fa,
                    _ => 0xf3f1fa,
                },
            );
            let size = if height >= 150 { 44u64 } else { 36u64 };
            ui.icon(
                x + inset,
                top + inset,
                size,
                match i {
                    0 => LUMA,
                    1 => SYSTEM_APP,
                    _ => HELP,
                },
            );
            ui.label(
                x + width - inset - 8,
                top + inset + 4,
                SOFT,
                web::START_ARROW.addr(),
            );
            ui.strong(
                x + inset,
                top + height - 55,
                WHITE,
                match i {
                    0 => {
                        if wide {
                            web::LUMA_GUIDE.addr()
                        } else {
                            web::LUMA.addr()
                        }
                    }
                    1 => web::MODELS_GUIDE.addr(),
                    _ => web::BROWSING_GUIDE.addr(),
                },
            );
            ui.small(
                x + inset,
                top + height - 30,
                SOFT,
                match i {
                    0 => web::PROJECT_HINT.addr(),
                    1 => web::MODELS_HINT.addr(),
                    _ => web::BROWSING_HINT.addr(),
                },
            );
        }
        i = i + 1;
    }
}
