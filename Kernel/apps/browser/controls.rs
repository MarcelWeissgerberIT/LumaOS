//! Navigation, address editing and status. Protocol and permissions always
//! belong to the received document and never to an address preview.
use super::*;

pub(super) fn restore_address(ui: &App) {
    address(ui, ui.d + FIELD + URL_LIMIT, get(ui.s + CURRENT));
    set(ui.s + EDIT, 0);
}
fn lengths(ui: &App, fwd: bool) -> u64 {
    ui.s + if fwd { FUTURE } else { HISTORY }
}
fn depth(ui: &App, fwd: bool) -> u64 {
    ui.s + if fwd { AHEAD } else { DEPTH }
}
fn entries(ui: &App, fwd: bool) -> u64 {
    ui.d + if fwd { tabs::FORWARD } else { FIELD + 1024 }
}
fn remember(ui: &App, fwd: bool) {
    let n = get(ui.s + CURRENT);
    if n == 0 || n > URL_LIMIT || get(ui.s + STATUS_CODE) == LOCAL_FILE {
        return;
    }
    let mut i = get(depth(ui, fwd));
    let p = entries(ui, fwd);
    let lens = lengths(ui, fwd);
    if i == 5 {
        copy(p, p + 512, 2048);
        copy(lens, lens + 8, 32);
        i = 4;
    }
    copy(p + i * 512, ui.d + FIELD + 512, n);
    set(lens + i * 8, n);
    set(depth(ui, fwd), i + 1);
}
fn travel(ui: &App, fwd: bool) {
    let count = get(depth(ui, fwd));
    if count == 0 {
        return;
    }
    let idx = count - 1;
    let n = get(lengths(ui, fwd) + 8 * idx);
    address(ui, entries(ui, fwd) + idx * 512, n);
    if n >= 7 && eq(ui.d + FIELD, 7, ptr!(b"luma://\0")) {
        set(ui.s + BACK, if fwd { 2 } else { 1 });
        request(ui, n);
    } else {
        set(ui.s + EDIT, if fwd { 4 } else { 3 });
    }
}
pub(super) fn receive(ui: &App) {
    tabs::finish(ui);
    javascript::reset(ui);
    find::cancel(ui);
    let d = ui.d + FIELD;
    let s = ui.s;
    let way = if ui.ev == LOAD { 0u64 } else { get(s + BACK) };
    // Keep history intact until a reply commits the navigation. Closing
    // or stopping a pending request can therefore simply discard its draft.
    if way == 0 {
        set(s + AHEAD, 0);
    } else if way == 1 || way == 2 {
        let at = depth(ui, way == 2);
        if get(at) > 0 {
            set(at, get(at) - 1);
        }
    }
    if way != 3 {
        remember(ui, way == 1);
    }
    set(s + BACK, 0);
    if ui.ev == LOAD {
        if ui.b == LOCAL_FILE {
            address(ui, ptr!(b"luma://document"), 15);
        } else {
            address(ui, ptr!(b"luma://start"), 12);
        }
    } else {
        set(s + EDIT_LEN, min(get(ui.d + LEN), URL_LIMIT));
    }
    let n = get(s + EDIT_LEN);
    copy(d + 512, d, n);
    set(s + CURRENT, n);
    let size = assets::unpack(ui, ui.d + BODY);
    if size == 0 && ui.a > 0 {
        // None of a rejected expansion can enter saved tab state.
        tabs::erase(ui.d + BODY, DOCUMENT_LIMIT);
    }
    set(s + SIZE, min(size, DOCUMENT_LIMIT));
    set(
        s + STATUS_CODE,
        if ui.b == 200 && ui.a > 0 && size == 0 {
            7
        } else {
            ui.b
        },
    );
    set(s + SCROLL, 0);
    set(s + LAST, 0);
    set(s + EDIT, 0);
    css::prepare(ui);
}
const FIELD_X: u64 = 194;
const ADDRESS_X: u64 = FIELD_X + 15;
fn area(ui: &App) -> u64 {
    ui.w - 332
}
fn start(ui: &App) -> u64 {
    if get(ui.s + EDIT) == 1 {
        from_end(ui.d + FIELD, get(ui.s + CARET), area(ui))
    } else {
        0
    }
}
fn preview(ui: &App) -> bool {
    let edit = get(ui.s + EDIT);
    edit >= 2 && edit <= 4
}
// This is an address bar, never a remote search field. Only a typed
// hostname receives a default scheme. Links keep their original protocol.
fn with_scheme(ui: &App, n: u64) -> u64 {
    let field = ui.d + FIELD;
    if n >= 8 && eq(field, 8, ptr!(b"https://\0")) {
        copy(field, ptr!(b"https://"), 8);
        return n;
    }
    if n >= 7 && eq(field, 7, ptr!(b"luma://\0")) {
        copy(field, ptr!(b"luma://"), 7);
        return n;
    }
    if n >= 7 && eq(field, 7, ptr!(b"http://\0")) {
        copy(field, ptr!(b"http://"), 7);
        return n;
    }
    let mut i = 0u64;
    let mut dotted = false;
    while i < n {
        let c = byte(field + i);
        if c == 47 || c == 63 || c == 35 {
            break;
        }
        if c == 46 {
            dotted = true;
        } else if c == 58 {
            if i + 1 == n || byte(field + i + 1) < 48 || byte(field + i + 1) > 57 {
                return n;
            }
        } else if c != 45
            && !(c >= 48 && c <= 57)
            && !(c >= 65 && c <= 90)
            && !(c >= 97 && c <= 122)
        {
            return n;
        }
        i = i + 1;
    }
    if !dotted || n + 8 > URL_LIMIT {
        return n;
    }
    i = n;
    while i > 0 {
        i = i - 1;
        put(field + i + 8, byte(field + i));
    }
    copy(field, ptr!(b"https://"), 8);
    set(ui.s + EDIT_LEN, n + 8);
    set(ui.s + CARET, n + 8);
    n + 8
}
fn commit(ui: &App, n: u64, rows: u64) {
    let s = ui.s;
    let edit = get(s + EDIT);
    if n == 0 || (preview(ui) && n > div(ui.w - 60, 12) * rows) {
        return;
    }
    if edit == 3 || edit == 4 {
        let at = depth(ui, edit == 4);
        if get(at) == 0 {
            return;
        }
        set(s + BACK, if edit == 4 { 2 } else { 1 });
    } else if edit == 0 || edit == 5 {
        if get(s + STATUS_CODE) == LOCAL_FILE {
            return;
        }
        set(s + BACK, 3);
    }
    let len = if edit == 1 { with_scheme(ui, n) } else { n };
    request(ui, len);
}
pub(super) fn cancel_address(d: u64) {
    let s = d + 4096;
    let n = get(s + CURRENT);
    copy(d + FIELD, d + FIELD + URL_LIMIT, n);
    set(s + EDIT_LEN, n);
    set(s + EDIT, 0);
    set(s + BACK, 0);
}
pub(super) fn loading_input(ui: &App) {
    let home = ui.hit(110, 70, 78, 40);
    if home || ui.hit(ui.w - 100, 70, 80, 40) || ui.key(27) || ui.key(12) {
        review::cancel(ui);
        assets::cancel(tabs::index(ui));
        tabs::finish(ui);
        cancel_address(ui.d);
        if home || ui.key(12) {
            navigation(ui, 0);
        }
    }
}
pub(super) fn network_click(ui: &App) -> bool {
    let net = get(ui.d + NETWORK);
    if (net != 1 && net != 4) || !ui.hit(ui.w - 198, ui.h - 48, 178, 38) {
        return false;
    }
    if net == 1 {
        tabs::cancel_all(ui);
    }
    ui.request(WEB_CONNECT, if net == 1 { 0 } else { 1 }, 0);
    true
}
pub(super) fn navigation(ui: &App, rows: u64) -> bool {
    let s = ui.s;
    let field = ui.d + FIELD;
    let edit = get(s + EDIT);
    let mut n = get(s + EDIT_LEN);
    let mut pos = if edit == 1 { min(n, get(s + CARET)) } else { n };
    if ui.hit(110, 70, 78, 40) {
        address(ui, ptr!(b"luma://start"), 12);
        request(ui, 12);
    } else if ui.hit(ui.w - 100, 70, 80, 40) || ui.key(13) {
        commit(ui, n, rows);
    } else if ui.hit(20, 70, 38, 40) {
        travel(ui, false);
    } else if ui.hit(65, 70, 38, 40) {
        travel(ui, true);
    } else if ui.key(12) {
        restore_address(ui);
        set(s + EDIT, 5);
    } else if ui.hit(194, 70, ui.w - 302, 40) {
        if preview(ui) {
            restore_address(ui);
        } else if start::visible(ui) && edit == 0 {
            set(s + CARET, 0);
            set(s + EDIT_LEN, 0);
            set(s + EDIT, 1);
        } else {
            let mut j = start(ui);
            let stop = j + fit(field + j, n - j, area(ui));
            let mut x = ADDRESS_X;
            while j < stop {
                let step = widths::advance(byte(field + j));
                if ui.a < x + (step >> 1) {
                    break;
                }
                x = x + step;
                j = j + 1;
            }
            set(s + CARET, j);
            set(s + EDIT, 1);
        }
    } else if ui.key(140) || ui.key(142) {
        if edit == 1 || edit == 5 {
            let next = if edit == 5 {
                if ui.a == 140 {
                    0u64
                } else {
                    n
                }
            } else if ui.a == 142 {
                min(n, pos + 1)
            } else if pos > 0 {
                pos - 1
            } else {
                0
            };
            set(s + CARET, next);
            set(s + EDIT, 1);
        } else {
            travel(ui, ui.a == 142);
        }
    } else if (ui.key(8) || ui.key(127)) && preview(ui) {
        restore_address(ui);
    } else if ui.ev == KEY && (ui.a == 8 || ui.a == 127 || (ui.a >= 32 && ui.a < 127)) {
        let remove = ui.a == 8 || ui.a == 127;
        if edit == 5 || (edit != 1 && !remove) {
            n = 0;
            pos = 0;
            if remove {
                set(s + EDIT_LEN, 0);
                set(s + CARET, 0);
                set(s + EDIT, 1);
                return true;
            }
        }
        if remove {
            if ui.a == 8 && pos == 0 {
                return true;
            }
            if ui.a == 8 {
                pos = pos - 1;
            }
            if pos < n {
                copy(field + pos, field + pos + 1, n - pos - 1);
                n = n - 1;
            }
        } else if n < URL_LIMIT {
            let mut j = n;
            while j > pos {
                put(field + j, byte(field + j - 1));
                j = j - 1;
            }
            put(field + pos, ui.a);
            pos = pos + 1;
            n = n + 1;
        }
        set(s + EDIT, 1);
        set(s + CARET, pos);
        set(s + EDIT_LEN, n);
    } else {
        return false;
    }
    true
}
pub(super) fn toolbar(ui: &App, rows: u64) -> bool {
    let s = ui.s;
    let n = get(s + EDIT_LEN);
    let edit = get(s + EDIT);
    let pending = tabs::loading(ui);
    let offset = if pending { 0 } else { start(ui) };
    let p = ui.d + FIELD;
    let shown = fit(p + offset, n - offset, area(ui));
    let back = !pending && get(s + DEPTH) > 0;
    let forward = !pending && get(s + AHEAD) > 0;
    if back {
        ui.control(20, 70, 38, 40, 11, INK);
    }
    if forward {
        ui.control(65, 70, 38, 40, 11, INK);
    }
    ui.center(
        20,
        83,
        38,
        if back { WHITE } else { 0x879aab },
        web::BACK.addr(),
    );
    ui.center(
        65,
        83,
        38,
        if forward { WHITE } else { 0x879aab },
        web::FORWARD.addr(),
    );
    ui.control(110, 70, 78, 40, 11, INK);
    ui.center(110, 83, 78, WHITE, web::HOME.addr());
    ui.panel(
        FIELD_X,
        70,
        ui.w - 302,
        40,
        13,
        if edit != 0 { MINT } else { LINE },
    );
    ui.panel(FIELD_X + 1, 71, ui.w - 304, 38, 12, INK);
    if !pending && edit == 0 && (n == 0 || start::visible(ui)) {
        ui.label(ADDRESS_X, 83, SOFT, web::ADDRESS_PLACEHOLDER.addr());
    } else {
        if edit == 5 && shown > 0 {
            ui.panel(
                ADDRESS_X - 3,
                78,
                measure(p + offset, shown) + 6,
                24,
                5,
                0xcbede8,
            );
        }
        ui.words(CAPTION, ADDRESS_X, 83, WHITE, p + offset, shown, 0);
    }
    if edit == 1 && !pending {
        let x = ADDRESS_X + measure(p + offset, get(s + CARET) - offset);
        ui.panel(x, 80, 2, 20, 1, MINT);
    }
    if pending {
        ui.control(ui.w - 100, 70, 80, 40, 12, 0xffe6db);
        ui.center(ui.w - 100, 83, 80, 0x993615, web::STOP.addr());
        tabs::draw(ui);
        if assets::pending(ui) {
            return false;
        }
        ui.panel(18, 149, ui.w - 36, ui.h - 215, 8, INK);
        let y = (ui.h >> 1) + 35;
        ui.panel((ui.w >> 1) - 23, y - 25, 10, 10, 5, MINT);
        ui.panel((ui.w >> 1) - 5, y - 25, 10, 10, 5, 0x70b6ab);
        ui.panel((ui.w >> 1) + 13, y - 25, 10, 10, 5, 0xb7dcd6);
        ui.center(20, y, ui.w - 40, WHITE, web::LOADING.addr());
        return true;
    }
    ui.button(ui.w - 100, 70, 80, web::GO.addr(), true);
    if find::active(ui) {
        find::draw(ui);
    } else {
        tabs::draw(ui);
    }
    if preview(ui) && n > shown {
        ui.panel(20, 149, ui.w - 40, ui.h - 219, 10, INK);
        ui.wrap(30, 162, ui.d + FIELD, n, rows);
        let mut i = 0u64;
        while i < rows {
            set(s + ROWS + i * 8, 0);
            i = i + 1;
        }
        return true;
    }
    false
}
pub(super) fn footer(ui: &App, rows: u64) {
    let s = ui.s;
    let edit = get(s + EDIT);
    let code = get(s + STATUS_CODE);
    let y = ui.h - 36;
    let net = get(ui.d + NETWORK);
    if net == 4 || net == 1 {
        let enable = net == 4;
        ui.control(
            ui.w - 198,
            y - 12,
            178,
            38,
            12,
            if enable { MINT } else { INK },
        );
        ui.center(
            ui.w - 198,
            y,
            178,
            if enable { INK } else { MINT },
            if enable {
                web::ENABLE_NETWORK.addr()
            } else {
                web::DISABLE_NETWORK.addr()
            },
        );
    } else {
        ui.small(
            ui.w - 119,
            y + 1,
            SOFT,
            match net {
                3 => web::MAC_WIFI.addr(),
                2 => web::WIFI.addr(),
                _ => web::OFFLINE.addr(),
            },
        );
    }
    if tabs::loading(ui) {
        ui.small(30, y + 1, SOFT, web::LOAD_HINT.addr());
        return;
    }
    if edit != 0 {
        let n = get(s + EDIT_LEN);
        if preview(ui) && n > div(ui.w - 60, 12) * rows {
            label!(ui, 30, y, SOFT, web::ENLARGE_TO_VERIFY.ptr());
        } else if net == 4 && !(n >= 7 && eq(ui.d + FIELD, 7, ptr!(b"luma://\0"))) {
            ui.small(30, y + 1, MINT, web::ENABLE_HINT.addr());
        } else if n >= 7 && eq(ui.d + FIELD, 7, ptr!(b"http://\0")) {
            if preview(ui) {
                ui.small(30, y + 1, 0xa54a21, web::HTTP_CONFIRM.addr());
            } else {
                ui.label(30, y, 0xa54a21, web::HTTP_WARNING.addr());
            }
        } else if preview(ui) {
            ui.small(30, y + 1, MINT, web::CONFIRM_DESTINATION.addr());
        } else {
            label!(ui, 30, y, SOFT, web::OPEN_HINT.ptr());
        }
        return;
    }
    if get(ui.d + COOKIES_CLEARED) != 0 {
        ui.small(30, y + 1, MINT, web::COOKIES_CLEARED.addr());
    } else if code == LOCAL_PAGE || (code == 0 && start::visible(ui)) {
        ui.panel(30, y + 3, 8, 8, 4, MINT);
        ui.small(47, y + 1, SOFT, web::ON_THIS_DEVICE.addr());
    } else if code == LOCAL_FILE {
        label!(ui, 30, y, SOFT, web::LOCAL_FILE.ptr());
    } else if code >= 100 {
        let checked = get(ui.d + TLS_OK) == 1;
        let compact = ui.w < 700;
        ui.small(
            30,
            y + 1,
            if checked { MINT } else { 0xa54a21 },
            if checked {
                if compact {
                    web::HTTPS_SHORT.addr()
                } else {
                    web::HTTPS_VERIFIED.addr()
                }
            } else {
                web::HTTP_UNENCRYPTED.addr()
            },
        );
        if code != 200 {
            ui.num(if compact { 232 } else { 310 }, y, SOFT, code);
        }
    } else if code == 0 {
        label!(ui, 30, y, SOFT, web::NEW_TAB.ptr());
    } else {
        label!(ui, 30, y, SOFT, web::PAGE_NOT_LOADED.ptr());
    }
    javascript::badge(ui);
}
pub(super) fn css_hit(ui: &App) -> bool {
    ui.w >= 790
        && !tabs::loading(ui)
        && get(ui.s + EDIT) == 0
        && ui.hit(ui.w - 554, ui.h - 45, 128, 32)
}
pub(super) fn clear_hit(ui: &App) -> bool {
    tabs::cookie_button(ui) && ui.hit(ui.w - 350, 116, 230, 31)
}
pub(super) fn scroll_position(ui: &App, last: u64) {
    if assets::has_css(ui) && ui.w >= 790 && get(ui.s + EDIT) == 0 && !tabs::loading(ui) {
        let failed = assets::css_error(ui);
        ui.control(ui.w - 554, ui.h - 45, 128, 32, 12, INK);
        if failed {
            ui.small(ui.w - 548, ui.h - 35, 0xa54a21, web::CSS_FAILED.addr());
        } else {
            ui.center(ui.w - 554, ui.h - 36, 128, MINT, web::CSS_HINT.addr());
        }
        return;
    }
    if last > 0 && ui.w > 850 && get(ui.s + EDIT) == 0 {
        ui.small(ui.w - 526, ui.h - 35, SOFT, web::LINE.addr());
        ui.num(
            ui.w - 481,
            ui.h - 36,
            SOFT,
            min(get(ui.s + SCROLL), last) + 1,
        );
    }
}
