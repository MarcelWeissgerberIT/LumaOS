//! Search the visible, wrapped text. The original document stays intact,
//! even when searching lines replaced by JavaScript.
use super::*;
const MODE: u64 = 2800;
const LENGTH: u64 = 2808;
const QUERY: u64 = 2816;
const HITS: u64 = 2880;
const SELECT: u64 = 2888;
const ROW: u64 = 2896;
const TARGET: u64 = 2904;
const CARD: u64 = 2912;
fn data(ui: &App) -> u64 {
    ui.d + tabs::FORWARD
}
pub(super) fn active(ui: &App) -> bool {
    get(data(ui) + MODE) != 0
}
pub(super) fn cancel(ui: &App) {
    set(data(ui) + MODE, 0);
    set(data(ui) + LENGTH, 0);
    set(data(ui) + HITS, 0);
    set(data(ui) + SELECT, 0);
}
pub(super) fn toggle(ui: &App) {
    let was = active(ui);
    cancel(ui);
    if !was {
        restore_address(ui);
        set(data(ui) + MODE, 1);
    }
}
fn fold(c: u64) -> u64 {
    if (c >= 65 && c <= 90) || c == 196 || c == 214 || c == 220 {
        c + 32
    } else {
        c
    }
}
pub(super) fn row(ui: &App, idx: u64, p: u64, n: u64, card: u64) {
    let d = data(ui);
    let len = get(d + LENGTH);
    if len == 0 || len > n {
        return;
    }
    let mut i = 0u64;
    while i + len <= n {
        let mut j = 0u64;
        while j < len && fold(byte(p + i + j)) == fold(byte(d + QUERY + j)) {
            j = j + 1;
        }
        if j == len {
            let count = get(d + HITS) + 1;
            set(d + HITS, count);
            if count == get(d + SELECT) {
                set(d + ROW, idx);
                set(d + TARGET, i);
                set(d + CARD, card);
            }
            return;
        }
        i = i + 1;
    }
}
pub(super) fn mark(
    ui: &App,
    idx: u64,
    x: u64,
    y: u64,
    fixed: bool,
    card: u64,
    p: u64,
    n: u64,
    begin: u64,
) -> bool {
    let d = data(ui);
    if active(ui) && get(d + HITS) > 0 && idx == get(d + ROW) && card == get(d + CARD) {
        let first = get(d + TARGET);
        let end = first + get(d + LENGTH);
        if end <= begin || first >= begin + n {
            return false;
        }
        let offset = if first > begin { first - begin } else { 0 };
        let len = min(n, end - begin) - offset;
        ui.panel(
            x + if fixed {
                utf8::fixed_width(p, offset)
            } else {
                measure(p, offset)
            },
            y - 3,
            if fixed {
                utf8::fixed_width(p + offset, len)
            } else {
                measure(p + offset, len)
            },
            20,
            2,
            0xffdf8d,
        );
        return true;
    }
    false
}
pub(super) fn search(ui: &App, rows: u64) {
    let d = data(ui);
    set(d + HITS, 0);
    let total = layout(ui, 0, 0, 3);
    if get(d + HITS) > 0 && get(d + SELECT) > get(d + HITS) {
        set(d + SELECT, 1);
        set(d + HITS, 0);
        layout(ui, 0, 0, 3);
    }
    if get(d + HITS) > 0 {
        let row = get(d + ROW);
        let half = rows >> 1;
        set(
            ui.s + SCROLL,
            min(
                if row > half { row - half } else { 0 },
                if total > rows { total - rows } else { 0 },
            ),
        );
    }
}
pub(super) fn handle(ui: &App, rows: u64) -> bool {
    if ui.key(6) {
        toggle(ui);
        return true;
    }
    if !active(ui) {
        return false;
    }
    if ui.key(20) || ui.key(23) || ui.key(12) {
        cancel(ui);
        return false;
    }
    let d = data(ui);
    let n = get(d + LENGTH);
    let hits = get(d + HITS);
    let index = get(d + SELECT);
    let mut selected = 1u64;
    if ui.key(13) || ui.key(143) || ui.hit(ui.w - 108, 116, 42, 30) {
        if index < hits {
            selected = index + 1;
        }
    } else if ui.key(141) || ui.hit(ui.w - 150, 116, 42, 30) {
        selected = if index <= 1 && hits > 0 {
            hits
        } else if index > 1 {
            index - 1
        } else {
            1
        };
    } else if ui.hit(ui.w - 66, 116, 46, 30) {
        cancel(ui);
        return true;
    } else if ui.key(8) && n > 0 {
        set(d + LENGTH, n - 1);
    } else if ui.ev == KEY && ui.a >= 32 && ui.a < 127 && n < 48 {
        put(d + QUERY + n, ui.a);
        set(d + LENGTH, n + 1);
    } else if ui.ev == CLICK && (ui.b < 116 || ui.b >= 146) {
        cancel(ui);
        return false;
    } else {
        return true;
    }
    set(d + SELECT, selected);
    search(ui, rows);
    true
}
pub(super) fn draw(ui: &App) {
    let d = data(ui);
    let n = get(d + LENGTH);
    let first = from_end(d + QUERY, n, ui.w - 410);
    ui.panel(20, 116, ui.w - 40, 30, 9, LIT);
    label!(ui, 30, 124, MINT, web::FIND.ptr());
    ui.words(CAPTION, 116, 124, WHITE, d + QUERY + first, n - first, 0);
    ui.panel(
        117 + measure(d + QUERY + first, n - first),
        122,
        2,
        18,
        0,
        MINT,
    );
    let hits = get(d + HITS);
    ui.num(
        ui.w - 290,
        124,
        SOFT,
        if hits == 0 { 0 } else { get(d + SELECT) },
    );
    label!(ui, ui.w - 235, 124, SOFT, web::MATCH_SEPARATOR.ptr());
    ui.num(ui.w - 214, 124, SOFT, hits);
    ui.control(ui.w - 150, 116, 42, 30, 8, LIT);
    ui.control(ui.w - 108, 116, 42, 30, 8, LIT);
    ui.control(ui.w - 66, 116, 46, 30, 8, LIT);
    label!(ui, ui.w - 135, 124, MINT, web::PREVIOUS_MATCH.ptr());
    label!(ui, ui.w - 94, 124, MINT, web::NEXT_MATCH.ptr());
    label!(ui, ui.w - 49, 124, MINT, web::CLOSE_FIND.ptr());
}
