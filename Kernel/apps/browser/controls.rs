//! Navigation, Adressbearbeitung und Status. Protokoll und Freigabe
//! gehören immer zum empfangenen Dokument, nie zu einer URL-Vorschau.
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
        set(depth(ui, fwd), idx);
        set(ui.s + BACK, if fwd { 2 } else { 1 });
        request(ui, n);
    } else {
        set(ui.s + EDIT, if fwd { 4 } else { 3 });
    }
}
pub(super) fn receive(ui: &App) {
    javascript::reset(ui);
    find::cancel(ui);
    let d = ui.d + FIELD;
    let s = ui.s;
    let way = if ui.ev == LOAD { 0u64 } else { get(s + BACK) };
    if way == 0 {
        set(s + AHEAD, 0);
    }
    if way != 3 {
        remember(ui, way == 1);
    }
    set(s + BACK, 0);
    if ui.ev == LOAD {
        if ui.b == LOCAL_FILE {
            address(ui, ptr!(b"luma://dokument"), 15);
        } else {
            address(ui, ptr!(b"luma://start"), 12);
        }
    } else {
        set(s + EDIT_LEN, min(get(ui.d + LEN), URL_LIMIT));
    }
    let n = get(s + EDIT_LEN);
    copy(d + 512, d, n);
    set(s + CURRENT, n);
    set(s + SIZE, min(ui.a, BODY_LIMIT));
    set(s + STATUS_CODE, ui.b);
    set(s + SCROLL, 0);
    set(s + LAST, 0);
    set(s + EDIT, 0);
    css::prepare(ui);
}
fn cols(ui: &App) -> u64 {
    div(ui.w - 332, 12)
}
fn start(ui: &App) -> u64 {
    let pos = get(ui.s + CARET);
    if get(ui.s + EDIT) == 1 && pos > cols(ui) {
        pos - cols(ui)
    } else {
        0
    }
}
fn preview(ui: &App) -> bool {
    let edit = get(ui.s + EDIT);
    edit >= 2 && edit <= 4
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
        set(at, get(at) - 1);
        set(s + BACK, if edit == 4 { 2 } else { 1 });
    } else if edit == 0 || edit == 5 {
        if get(s + STATUS_CODE) == LOCAL_FILE {
            return;
        }
        set(s + BACK, 3);
    }
    request(ui, n);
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
        } else {
            let j = if ui.a > 207 {
                div(ui.a - 207 + 6, 12)
            } else {
                0
            };
            set(s + CARET, min(n, start(ui) + j));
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
    let offset = start(ui);
    ui.button(20, 70, 38, ptr!(b"<\0"), false);
    ui.button(65, 70, 38, ptr!(b">\0"), false);
    ui.button(110, 70, 78, ptr!(b"Start\0"), false);
    ui.panel(
        194,
        70,
        ui.w - 302,
        40,
        11,
        if edit != 0 { MINT } else { LINE },
    );
    ui.panel(
        195,
        71,
        ui.w - 304,
        38,
        10,
        if edit == 5 { LIT } else { INK },
    );
    if n == 0 && edit == 0 {
        label!(ui, 207, 83, SOFT, b"Adresse eingeben\0");
    } else {
        ui.text(
            207,
            83,
            WHITE,
            ui.d + FIELD + offset,
            min(n - offset, cols(ui)),
        );
    }
    if edit == 1 {
        ui.panel(206 + (get(s + CARET) - offset) * 12, 80, 2, 20, 0, MINT);
    }
    ui.button(ui.w - 100, 70, 80, ptr!(b"Los\0"), true);
    if find::active(ui) {
        find::draw(ui);
    } else {
        tabs::draw(ui);
    }
    if preview(ui) && n > cols(ui) {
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
pub(super) fn footer(ui: &App, last: u64, rows: u64) {
    let s = ui.s;
    let edit = get(s + EDIT);
    let code = get(s + STATUS_CODE);
    let y = ui.h - 36;
    ui.panel(24, ui.h - 60, ui.w - 48, 1, 0, LINE);
    if edit != 0 {
        let n = get(s + EDIT_LEN);
        if preview(ui) && n > div(ui.w - 60, 12) * rows {
            label!(ui, 30, y, SOFT, b"Zum Pr\xfcfen Fenster vergr\xf6\xdfern\0");
        } else if n >= 7 && eq(ui.d + FIELD, 7, ptr!(b"http://\0")) {
            ui.label(30, y, 0xa54a21, ptr!(b"HTTP ist unverschl\xfcsselt\0"));
        } else if preview(ui) {
            label!(ui, 30, y, MINT, b"Ziel pr\xfcfen und mit Enter \xf6ffnen\0");
        } else {
            label!(ui, 30, y, SOFT, b"Mit Enter \xf6ffnen\0");
        }
        return;
    }
    if code == LOCAL_PAGE {
        label!(ui, 30, y, SOFT, b"LumaOS\0");
    } else if code == LOCAL_FILE {
        label!(ui, 30, y, SOFT, b"Lokale Datei\0");
    } else if code >= 100 {
        let checked = get(ui.d + TLS_OK) == 1;
        ui.label(
            30,
            y,
            if checked { MINT } else { 0xa54a21 },
            if checked {
                ptr!(b"HTTPS  /  Zertifikat gepr\xfcft\0")
            } else {
                ptr!(b"HTTP  /  Unverschl\xfcsselt\0")
            },
        );
        if code != 200 {
            ui.num(310, y, SOFT, code);
        }
    } else if code == 0 {
        label!(ui, 30, y, SOFT, b"Neuer Tab\0");
    } else {
        label!(ui, 30, y, SOFT, b"Seite nicht geladen\0");
    }
    if !javascript::badge(ui) {
        ui.label(
            ui.w - 202,
            y,
            SOFT,
            match get(ui.d + NETWORK) {
                1 => ptr!(b"Verbunden\0"),
                3 => ptr!(b"Mac-WLAN\0"),
                2 => ptr!(b"WLAN\0"),
                _ => ptr!(b"Offline\0"),
            },
        );
    }
    if last > 0 && ui.w > 750 {
        label!(ui, ui.w - 410, y, SOFT, b"Zeile\0");
        ui.num(ui.w - 342, y, SOFT, min(get(s + SCROLL), last) + 1);
    }
}
