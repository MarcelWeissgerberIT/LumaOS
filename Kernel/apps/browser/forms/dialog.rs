//! Browser-owned confirmation replaces the entire page. Only the resolved
//! action is displayed. The document cannot draw over the destination.
use super::*;

pub(super) fn draw(ui: &App, d: u64, rows: u64) -> bool {
    if get(d + PENDING) == 0 {
        return false;
    }
    set(d + SHOWN, 0);
    ui.panel(18, 62, ui.w - 36, ui.h - 80, 14, INK);
    ui.panel(18, 62, ui.w - 36, 56, 12, 0xe3f6f1);
    ui.strong(38, 82, MINT, ptr!(b"POST\0"));
    ui.button(ui.w - 234, 70, 126, web::POST_CANCEL.addr(), false);
    ui.label(34, 136, WHITE, web::POST_CONFIRM.addr());
    let target = d + TARGET;
    let n = get(d + URL_BYTES);
    let mut at = 0u64;
    let mut i = 0u64;
    while at < n && i < rows {
        let len = fit(target + at, n - at, ui.w - 68);
        ui.words(CAPTION, 34, 172 + i * 22, WHITE, target + at, len, 0);
        at = at + len;
        i = i + 1;
    }
    if at == n && n > 0 {
        ui.button(ui.w - 100, 70, 80, web::FORM_SEND.addr(), true);
        ui.small(34, ui.h - 48, MINT, web::POST_HINT.addr());
        set(d + SHOWN, 1);
    } else {
        ui.small(34, ui.h - 48, SOFT, web::ENLARGE_TO_VERIFY.addr());
    }
    true
}

pub(super) fn handle(ui: &App, d: u64) -> bool {
    if ui.key(13) || ui.hit(ui.w - 100, 70, 80, 40) {
        query::send(ui, d);
    } else if ui.key(8) || ui.key(27) || ui.hit(ui.w - 234, 70, 126, 40) {
        leave(ui);
    } else if ui.key(20) || ui.key(23) {
        leave(ui);
        tabs::handle(ui);
    } else if ui.key(12) {
        leave(ui);
        navigation(ui, 0);
    }
    true
}
