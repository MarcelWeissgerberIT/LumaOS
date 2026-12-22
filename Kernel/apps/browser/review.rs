//! Browser-owned confirmation, outside the document's drawing pass. Store
//! the resolved destination in the tab so a background reply cannot replace it.
use super::*;
const SHOWN: u64 = 8;
const LENGTH: u64 = 16;
const FIRST: u64 = 64;
const SECOND: u64 = FIRST + URL_LIMIT;
const RETURN_LEN: u64 = 24;
fn state(ui: &App) -> u64 {
    assets::fetch_base(ui) + 8192
}
pub(super) fn active(ui: &App) -> bool {
    get(state(ui)) != 0
}
pub(super) fn reset(i: u64) {
    tabs::erase(assets::chain(i) + 8192, 4096);
}
pub(super) fn oauth(ui: &App) {
    let a = state(ui);
    let p = ui.d + BODY;
    let n = get(ui.s + SIZE);
    let mut i = 0u64;
    while i < n && byte(p + i) != 10 {
        i = i + 1;
    }
    set(ui.s + SIZE, 0);
    if i == 0 || i > URL_LIMIT || n <= i + 1 || n - i - 1 > URL_LIMIT {
        return;
    }
    copy(a + FIRST, p, i);
    copy(a + SECOND, p + i + 1, n - i - 1);
    set(a + LENGTH, i);
    set(a + RETURN_LEN, n - i - 1);
    set(a, WEB_AUTHORIZE);
}
fn reject(ui: &App) {
    if javascript::pending(ui) {
        javascript::respond(ui, 0, 0, 0);
    }
}
pub(super) fn prepare(ui: &App) {
    if tabs::loading(ui) || active(ui) || !javascript::pending(ui) {
        return;
    }
    let a = state(ui);
    let p = a + SECOND;
    let len = javascript::target(ui, p);
    let n = if len > 0
        && len <= URL_LIMIT
        && matches_network(ui)
        && get(ui.d + TLS_OK) == 1
        && get(assets::document(ui)) != 0
    {
        assets::resolve(ui, p, len, a + FIRST)
    } else {
        0u64
    };
    if n == 0 {
        reject(ui);
        reset(tabs::index(ui));
        return;
    }
    set(a + LENGTH, n);
    set(a, WEB_FETCH_API);
    ui.request(WEB_FETCH_PROMPT, 0, 0);
}
fn lines(ui: &App, p: u64, n: u64, mut y: u64) -> u64 {
    let mut i = 0u64;
    while i < n && y + 24 <= ui.h - 60 {
        let count = fit(p + i, n - i, ui.w - 68);
        if count == 0 {
            break;
        }
        ui.words(CAPTION, 34, y, WHITE, p + i, count, 0);
        i = i + count;
        y = y + 22;
    }
    if i == n && n != 0 {
        y
    } else {
        0
    }
}
pub(super) fn draw(ui: &App) -> bool {
    let a = state(ui);
    if get(a) == 0 {
        return false;
    }
    set(a + SHOWN, 0);
    let oauth = get(a) == WEB_AUTHORIZE;
    ui.panel(18, 62, ui.w - 36, ui.h - 80, 14, INK);
    ui.panel(18, 62, ui.w - 36, 56, 12, 0xe3f6f1);
    ui.strong(
        38,
        82,
        MINT,
        if oauth {
            ptr!(b"OAuth 2.0\0")
        } else {
            ptr!(b"Fetch  /  GET\0")
        },
    );
    ui.button(ui.w - 234, 70, 126, web::POST_CANCEL.addr(), false);
    ui.label(
        34,
        136,
        WHITE,
        if oauth {
            web::OAUTH_CONFIRM.addr()
        } else {
            web::FETCH_CONFIRM.addr()
        },
    );
    let mut y = lines(ui, a + FIRST, get(a + LENGTH), 172);
    if y != 0 && oauth {
        if y + 66 <= ui.h - 60 {
            ui.label(34, y + 10, MINT, web::OAUTH_RETURN.addr());
            y = lines(ui, a + SECOND, get(a + RETURN_LEN), y + 44);
        } else {
            y = 0;
        }
    }
    if y != 0 {
        ui.button(ui.w - 100, 70, 80, web::APPROVE.addr(), true);
        ui.small(34, ui.h - 48, MINT, web::REVIEW_HINT.addr());
        set(a + SHOWN, 1);
    } else {
        ui.small(34, ui.h - 48, SOFT, web::ENLARGE_TO_VERIFY.addr());
    }
    true
}
pub(super) fn handle(ui: &App) {
    let a = state(ui);
    let op = get(a);
    if (ui.key(13) || ui.hit(ui.w - 100, 70, 80, 40)) && get(a + SHOWN) == 1 {
        let n = if op == WEB_AUTHORIZE {
            restore_address(ui);
            get(ui.s + CURRENT)
        } else {
            copy(ui.d + WEB_URL_PAGE * 4096, a + FIRST, get(a + LENGTH));
            get(a + LENGTH)
        };
        reset(tabs::index(ui));
        set(ui.d + WEB_PROOF, get(assets::document(ui)));
        set(
            ui.d + WEB_KIND,
            if op == WEB_FETCH_API {
                WEB_FETCH_KIND
            } else {
                0
            },
        );
        ui.request(op, tabs::begin(ui), n);
    } else if ui.key(8)
        || ui.key(27)
        || ui.hit(ui.w - 234, 70, 126, 40)
        || ui.key(20)
        || ui.key(23)
        || ui.key(12)
    {
        cancel(ui);
        if ui.key(20) || ui.key(23) {
            tabs::handle(ui);
        }
        if ui.key(12) {
            navigation(ui, 0);
        }
    }
}
pub(super) fn cancel(ui: &App) {
    if get(state(ui)) == WEB_AUTHORIZE {
        set(assets::document(ui), 0);
        set(ui.s + STATUS_CODE, 7);
    }
    reset(tabs::index(ui));
    reject(ui);
}
pub(super) fn arrived(ui: &App) {
    tabs::finish(ui);
    let p = assets::BUFFER;
    let n = assets::unpack(ui, p);
    let valid = n <= WEB_FETCH_LIMIT
        && (n != 0 || ui.a == 0)
        && (ui.b == 200 || ui.b == 204 || ui.b == 400 || ui.b == 401 || ui.b == 403 || ui.b == 404);
    if valid {
        javascript::respond(ui, ui.b, p, n);
    } else {
        reject(ui);
    }
    tabs::erase(p, BODY_LIMIT);
    set(ui.s + 128, 0);
}
