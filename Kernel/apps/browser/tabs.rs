//! Three documents share one EL0 process. Pages 0 to 2 hold active state,
//! page 8 tracks tabs and page 9 holds forward history. Each tab has a
//! private copy including JS bindings from page 10 and HTML above the stack.
//! Kernel events and drawing commands stay in place during tab switches.
use super::*;
const INDEX: u64 = 8 * 4096;
const COUNT_TABS: u64 = INDEX + 8;
const NEXT_TICKET: u64 = INDEX + 16;
const FIRST: u64 = 10 * 4096;
const SAVED_FORWARD: u64 = 3 * 4096;
const SPAN: u64 = SAVED_FORWARD + 4096;
const FIND_W: u64 = 90;
const TITLE: u64 = 768;
const TITLE_LEN: u64 = 224;
const TAB_Y: u64 = 116;
const MAX_TABS: u64 = 3;
pub(super) const FORWARD: u64 = 9 * 4096;
pub(super) fn index(ui: &App) -> u64 {
    get(ui.d + INDEX)
}
fn addr(ui: &App, i: u64) -> u64 {
    ui.d + FIRST + i * SPAN
}
pub(super) fn body(i: u64) -> u64 {
    WEB_BASE + (WEB_SAVED - WEB_EXTRA) * 4096 + i * DOCUMENT_LIMIT
}
fn ticket(ui: &App, i: u64) -> u64 {
    ui.d + WEB_LIVE + i * 8
}
pub(super) fn loading(ui: &App) -> bool {
    get(ui.d + WEB_PENDING) != 0
}
pub(super) fn begin(ui: &App) -> u64 {
    let mut next = get(ui.d + NEXT_TICKET) + 1;
    if next == 0 {
        next = 1;
    }
    set(ui.d + NEXT_TICKET, next);
    set(ticket(ui, get(ui.d + INDEX)), next);
    set(ui.d + WEB_PENDING, next);
    next
}
pub(super) fn finish(ui: &App) {
    set(ticket(ui, get(ui.d + INDEX)), 0);
    set(ui.d + WEB_PENDING, 0);
}
pub(super) fn cancel_all(ui: &App) {
    review::cancel(ui);
    forms::leave(ui);
    let mut i = 0u64;
    while i < get(ui.d + COUNT_TABS) {
        review::reset(i);
        javascript::discard(assets::chain(i));
        if get(ticket(ui, i)) != 0 {
            let d = if i == get(ui.d + INDEX) {
                ui.d
            } else {
                addr(ui, i)
            };
            assets::cancel(i);
            cancel_address(d);
            set(ticket(ui, i), 0);
        }
        i = i + 1;
    }
    set(ui.d + WEB_PENDING, 0);
}
pub(super) fn move64(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set(dst + i, get(src + i));
        i = i + 8;
    }
}
pub(super) fn erase(dst: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set(dst + i, 0);
        i = i + 8;
    }
}
fn save(ui: &App) {
    forms::leave(ui);
    let i = get(ui.d + INDEX);
    let p = addr(ui, i);
    move64(body(i), ui.d + BODY, DOCUMENT_LIMIT);
    set(p, get(ui.d + TLS_OK));
    move64(p + 512, ui.d + 512, SAVED_FORWARD - 512);
    move64(p + SAVED_FORWARD, ui.d + FORWARD, 4096);
}
fn restore(ui: &App, i: u64) {
    let p = addr(ui, i);
    set(ui.d + INDEX, i);
    set(ui.d + WEB_PENDING, get(ticket(ui, i)));
    move64(ui.d + BODY, body(i), DOCUMENT_LIMIT);
    erase(body(i), DOCUMENT_LIMIT);
    set(ui.d + TLS_OK, get(p));
    move64(ui.d + 512, p + 512, SAVED_FORWARD - 512);
    move64(ui.d + FORWARD, p + SAVED_FORWARD, 4096);
    erase(p, SPAN);
    set(ui.d + LEN, get(ui.s + EDIT_LEN));
    set(ui.s + 128, 0);
    css::prepare(ui);
}
pub(super) fn init(ui: &App) {
    if get(ui.d + COUNT_TABS) == 0 {
        set(ui.d + COUNT_TABS, 1);
    }
}
pub(super) fn room(ui: &App) -> bool {
    get(ui.d + COUNT_TABS) < MAX_TABS
}
pub(super) fn shortcut(ui: &App, new_tab: bool) {
    if new_tab {
        create(ui);
    } else {
        close(ui, get(ui.d + INDEX));
    }
}
fn create(ui: &App) {
    let count = get(ui.d + COUNT_TABS);
    if count >= MAX_TABS {
        return;
    }
    save(ui);
    set(ui.d + COUNT_TABS, count + 1);
    restore(ui, count);
}
fn close(ui: &App, idx: u64) {
    let count = get(ui.d + COUNT_TABS);
    let active = get(ui.d + INDEX);
    if idx >= count {
        return;
    }
    if active != idx {
        save(ui);
    }
    forms::close(ui, idx, count);
    assets::close(ui, idx, count);
    let mut i = idx;
    while i + 1 < count {
        move64(addr(ui, i), addr(ui, i + 1), SPAN);
        move64(body(i), body(i + 1), DOCUMENT_LIMIT);
        set(ticket(ui, i), get(ticket(ui, i + 1)));
        i = i + 1;
    }
    erase(addr(ui, count - 1), SPAN);
    erase(body(count - 1), DOCUMENT_LIMIT);
    set(ticket(ui, count - 1), 0);
    if count > 1 {
        set(ui.d + COUNT_TABS, count - 1);
        restore(
            ui,
            if active > idx {
                active - 1
            } else {
                min(active, count - 2)
            },
        );
    } else {
        restore(ui, 0);
    }
}
pub(super) fn cookie_button(ui: &App) -> bool {
    get(ui.d + WEB_COOKIES) != 0 && ui.w >= 790 && !find::active(ui)
}
fn width(ui: &App) -> u64 {
    let count = get(ui.d + COUNT_TABS);
    let add = if count < MAX_TABS { 42u64 } else { 0 };
    min(
        244,
        div(
            ui.w - FIND_W - 44 - add - if cookie_button(ui) { 246 } else { 0 },
            count,
        ),
    )
}
pub(super) fn handle(ui: &App) -> bool {
    if ui.key(20) || ui.key(23) {
        shortcut(ui, ui.key(20));
        return true;
    }
    let active = get(ui.d + INDEX);
    if !ui.hit(20, TAB_Y, ui.w - 40, 31) {
        return false;
    }
    let w = width(ui);
    let i = div(ui.a - 20, w);
    let count = get(ui.d + COUNT_TABS);
    if i < count {
        let start = 20 + i * w;
        if ui.a >= start + w - 32 {
            close(ui, i);
        } else if active != i {
            save(ui);
            restore(ui, i);
        }
    } else if count < MAX_TABS && ui.a < 20 + w * count + 40 {
        create(ui);
    } else if ui.a >= ui.w - 20 - FIND_W && !loading(ui) {
        find::toggle(ui);
    }
    true
}
pub(super) fn title(ui: &App, mut start: u64, end: u64) {
    if get(ui.s + TITLE_LEN) != 0 {
        return;
    }
    let mut n = 0u64;
    let mut gap = false;
    while start < end && n < 48 {
        let ch = next_text(start, end);
        start = start + ch.len;
        let c = ch.code;
        if c <= 32 {
            gap = n > 0;
            continue;
        }
        let size = encoded_size(c);
        if n + size > 48 || (gap && n + size == 48) {
            break;
        }
        if gap {
            put(ui.s + TITLE + n, 32);
            n = n + 1;
            gap = false;
        }
        encode(ui.s + TITLE + n, c);
        n = n + size;
    }
    set(ui.s + TITLE_LEN, n);
}
pub(super) fn reset_title(ui: &App) {
    set(ui.s + TITLE_LEN, 0);
}
pub(super) fn draw(ui: &App) {
    let active = get(ui.d + INDEX);
    let count = get(ui.d + COUNT_TABS);
    let w = width(ui);
    let y = TAB_Y;
    if cookie_button(ui) {
        ui.control(ui.w - 350, y, 230, 30, 10, LIT);
        ui.center(ui.w - 350, y + 9, 230, MINT, web::SESSION_END.addr());
    }
    let mut i = 0u64;
    while i < count {
        let d = if i == active { ui.d } else { addr(ui, i) };
        let s = d + 4096;
        let x = 20 + i * w;
        let mut p = s + TITLE;
        let mut n = get(s + TITLE_LEN);
        let pending = get(ticket(ui, i)) != 0;
        if !pending && get(s + STATUS_CODE) == LOCAL_FILE {
            p = web::TAB_DOCUMENT.addr();
            n = web::TAB_DOCUMENT.len();
        } else if !pending && get(s + STATUS_CODE) == LOCAL_PAGE {
            p = d + FIELD + URL_LIMIT + 7;
            let len = get(s + CURRENT);
            if len >= 7 {
                n = len - 7;
            }
            if n == 5 && eq(p, 5, ptr!(b"start\0")) {
                p = web::TAB_HOME.addr();
                n = web::TAB_HOME.len();
            } else if (n == 6 && eq(p, n, ptr!(b"models\0")))
                || (n == 7 && eq(p, n, ptr!(b"modelle\0")))
            {
                p = web::TAB_MODELS.addr();
                n = web::TAB_MODELS.len();
            } else if (n == 4 && eq(p, n, ptr!(b"help\0")))
                || (n == 5 && eq(p, n, ptr!(b"hilfe\0")))
            {
                p = web::TAB_HELP.addr();
                n = web::TAB_HELP.len();
            } else if n == 5 && eq(p, n, ptr!(b"agent\0")) {
                p = web::TAB_LUMA.addr();
                n = web::TAB_LUMA.len();
            }
        } else if pending || n == 0 {
            n = 0;
            let url = d + FIELD + if pending { 0 } else { URL_LIMIT };
            let len = get(s + if pending { EDIT_LEN } else { CURRENT });
            let mut j = if len >= 8 && eq(url, 8, ptr!(b"https://\0")) {
                8u64
            } else if len >= 7 && eq(url, 7, ptr!(b"http://\0")) {
                7
            } else {
                0
            };
            p = url + j;
            while j < len && byte(url + j) != 47 && byte(url + j) != 63 && byte(url + j) != 35 {
                j = j + 1;
                n = n + 1;
            }
        }
        if n == 0 {
            p = web::TAB_UNTITLED.addr();
            n = web::TAB_UNTITLED.len();
        }
        let current = i == active;
        if current {
            ui.panel(x, y, w - 5, 36, 11, INK);
            ui.panel(x, y + 20, w - 5, 24, 0, INK);
        } else {
            ui.control(x, y, w - 5, 30, 10, LIT);
        }
        let inset = if pending {
            ui.panel(x + 10, y + 10, 10, 10, 5, MINT);
            26u64
        } else if w < 180 {
            10
        } else {
            ui.record(EMBLEM, x + 7, y + 4, if current { MINT } else { SOFT }, WEB);
            36
        };
        let available = w - inset - 33;
        let color = if current { WHITE } else { SOFT };
        let mut visible = fit(p, n, available);
        if visible < n {
            visible = fit(p, n, available - 14);
            ui.label(
                x + inset + measure(p, visible),
                y + 9,
                color,
                ptr!(b"...\0"),
            );
        }
        ui.words(CAPTION, x + inset, y + 9, color, p, visible, 0);
        if current {
            ui.control(x + w - 32, y + 4, 22, 22, 11, INK);
        }
        ui.label(x + w - 25, y + 8, SOFT, web::CLOSE_TAB_BUTTON.addr());
        i = i + 1;
    }
    if count < MAX_TABS {
        ui.control(23 + w * count, y + 2, 34, 26, 9, LIT);
        ui.center(20 + w * count, y + 9, 40, WHITE, web::ADD_TAB_BUTTON.addr());
    }
    if !loading(ui) {
        ui.control(ui.w - 20 - FIND_W, y + 2, FIND_W, 26, 9, LIT);
        ui.center(ui.w - 20 - FIND_W, y + 9, FIND_W, MINT, web::FIND.addr());
    }
}
