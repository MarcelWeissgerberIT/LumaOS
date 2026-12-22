//! Browser-owned confirmation, outside the document's drawing pass. Store
//! the resolved destination in the tab so a background reply cannot replace it.
use super::*;
const SHOWN: u64 = 8;
const LENGTH: u64 = 16;
const FIRST: u64 = 64;
const SECOND: u64 = FIRST + URL_LIMIT;
const RETURN_LEN: u64 = 24;
const PIN_EXPECTED: u64 = 24; // Only for WebAuthn, mutually exclusive with OAuth.
const POST_META: u64 = 32;
const PAGE_NO: u64 = 40;
const PAGES: u64 = 48;
const VIEW: u64 = 56;
// SECOND holds the OAuth return URL or a 1024-byte POST snapshot.
// The interpreter owns the top half of this 4096-byte tab region.
const SCRATCH: u64 = SECOND + 1024;
fn state(ui: &App) -> u64 {
    assets::fetch_base(ui) + 8192
}
pub(super) fn active(ui: &App) -> bool {
    get(state(ui)) != 0
}
pub(super) fn reset(i: u64) {
    tabs::erase(assets::chain(i) + 8192, 2048);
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
    let packet = javascript::credential(ui, p);
    if packet != 0 {
        let kind = packet >> 32;
        let url = ui.d + FIELD + URL_LIMIT;
        let len = get(ui.s + CURRENT);
        if (packet & 0xffffffff) != WEB_AUTH_BYTES
            || (kind != 1 && kind != 2)
            || !matches_network(ui)
            || get(ui.d + TLS_OK) != 1
            || get(ui.d + IS_SEALED) != 1
            || get(assets::document(ui)) == 0
            || len < 9
            || len > URL_LIMIT
            || !exact(url, 8, ptr!(b"https://\0"))
        {
            reset(tabs::index(ui));
            reject(ui);
            return;
        }
        let mut size = 8u64;
        while size < len
            && byte(url + size) != 47
            && byte(url + size) != 63
            && byte(url + size) != 35
        {
            size = size + 1;
        }
        copy(a + FIRST, url, size);
        copy(ui.d + WEB_URL_PAGE * 4096, url, size);
        copy(ui.d + WEB_POST_PAGE * 4096, p, WEB_AUTH_BYTES);
        // An explicit ID can refer to either a legacy key or a passkey.
        // Do not probe the credential store until the user consents.
        set(
            a + PIN_EXPECTED,
            (get(p + 48) != 0 || (kind == 2 && get(p + 32) == 0)) as u64,
        );
        tabs::erase(p, WEB_AUTH_BYTES);
        set(a + LENGTH, size);
        set(a + POST_META, kind);
        set(a, WEB_AUTH_PROMPT);
        set(ui.d + WEB_PROOF, get(assets::document(ui)));
        ui.request(WEB_AUTH_PROMPT, kind, size);
        return;
    }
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
    let meta = javascript::post(ui, a + SECOND);
    if (meta & 0xffffffff) > 1024 || meta >> 32 > 3 || (meta != 0 && meta >> 32 == 0) {
        reset(tabs::index(ui));
        reject(ui);
        return;
    }
    set(a + POST_META, meta);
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
// Compare the entire endpoint as supplied by the kernel, including case.
// This affects the heading only. Both full URLs are still displayed.
fn exact(p: u64, n: u64, word: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if byte(word + i) == 0 || byte(word + i) != byte(p + i) {
            return false;
        }
        i = i + 1;
    }
    byte(word + i) == 0
}
fn provider(a: u64) -> u64 {
    let p = a + FIRST;
    let n = get(a + LENGTH);
    if exact(
        p,
        n,
        ptr!(b"https://accounts.google.com/o/oauth2/v2/auth\0"),
    ) || exact(
        p,
        n,
        ptr!(b"https://accounts.google.com:443/o/oauth2/v2/auth\0"),
    ) {
        ptr!(b"OAuth 2.0  /  Google\0")
    } else if exact(p, n, ptr!(b"https://github.com/login/oauth/authorize\0"))
        || exact(
            p,
            n,
            ptr!(b"https://github.com:443/login/oauth/authorize\0"),
        )
    {
        ptr!(b"OAuth 2.0  /  GitHub\0")
    } else {
        ptr!(b"OAuth 2.0\0")
    }
}
fn content_type(kind: u64) -> u64 {
    match kind {
        1 => ptr!(b"text/plain;charset=UTF-8\0"),
        2 => ptr!(b"application/json\0"),
        _ => ptr!(b"application/x-www-form-urlencoded\0"),
    }
}
// Keep only printable ASCII and Latin letters covered by the fixed face.
// Everything else, including bidi marks, NUL and malformed UTF-8, has a
// visible byte escape. Escape backslashes too so the notation is unique.
fn latin(c: u64) -> bool {
    match c {
        192 | 193 | 194 | 196 | 199 | 200 | 201 | 202 | 210 | 211 | 212 | 214 | 217 | 218 | 219
        | 220 | 223 | 224 | 225 | 226 | 228 | 231 | 232 | 233 | 234 | 235 | 236 | 237 | 238
        | 239 | 242 | 243 | 244 | 246 | 249 | 250 | 251 | 252 => true,
        _ => false,
    }
}
fn hex_digit(x: u64) -> u64 {
    if x < 10 {
        48 + x
    } else {
        55 + x
    }
}
fn escaped(dst: u64, cols: u64, p: u64, n: u64) -> u64 {
    let mut i = 0u64;
    let mut used = 0u64;
    let mut cells = 0u64;
    while i < n && cells < cols {
        let c = byte(p + i);
        if (c >= 33 && c <= 126 && c != 92)
            || (c == 32 && cells > 0 && cells + 1 < cols && i + 1 < n && byte(p + i + 1) > 32)
        {
            if used >= TEXT_BYTES {
                break;
            }
            put(dst + used, c);
            used = used + 1;
            cells = cells + 1;
        } else if c == 195 && i + 1 < n && latin(utf8::decode(p + i, n - i).code) {
            if used + 2 > TEXT_BYTES {
                break;
            }
            put(dst + used, c);
            put(dst + used + 1, byte(p + i + 1));
            used = used + 2;
            cells = cells + 1;
            i = i + 1;
        } else {
            let count = if c == 92 { 2u64 } else { 4u64 };
            if used + count > TEXT_BYTES || cells + count > cols {
                break;
            }
            put(dst + used, 92);
            if c == 92 {
                put(dst + used + 1, 92);
            } else {
                put(dst + used + 1, 120);
                put(dst + used + 2, hex_digit(c >> 4));
                put(dst + used + 3, hex_digit(c & 15));
            }
            used = used + count;
            cells = cells + count;
        }
        i = i + 1;
    }
    i | (used << 32)
}
// Use the same byte walker for pagination and paint. A token never straddles
// an IPC command or a page. An empty body receives a visible zero-byte row.
fn rows(ui: &App, src: u64, n: u64, skip: u64, count: u64, y: u64) -> u64 {
    if n == 0 {
        if count != 0 {
            ui.label(48, y, SOFT, web::FETCH_EMPTY.addr());
        }
        return 1;
    }
    let scratch = state(ui) + SCRATCH;
    let cols = min(TEXT_BYTES, div(ui.w - 96, 12));
    let mut r = 0u64;
    let mut i = 0u64;
    while i < n {
        let line = escaped(scratch, cols, src + i, n - i);
        if line == 0 {
            return 0;
        }
        if r >= skip && r - skip < count {
            ui.text(48, y + (r - skip) * 22, WHITE, scratch, line >> 32);
        }
        i = i + (line & 0xffffffff);
        r = r + 1;
    }
    r
}
fn digits(dst: u64, mut n: u64) -> u64 {
    let mut d = 1u64;
    while d * 10 <= n {
        d = d * 10;
    }
    let mut i = 0u64;
    while d != 0 {
        let v = div(n, d);
        put(dst + i, 48 + v);
        i = i + 1;
        n = n - v * d;
        d = div(d, 10);
    }
    i
}
fn section(ui: &App, a: u64, body: bool, y: u64, skip: u64, count: u64) -> u64 {
    let h = 46 + count * 22;
    ui.panel(
        34,
        y,
        ui.w - 68,
        h,
        10,
        if body { 0xf1f5f8 } else { 0xf0f8f6 },
    );
    if body {
        let meta = get(a + POST_META);
        let len = meta & 0xffffffff;
        ui.strong(48, y + 10, MINT, web::FETCH_PAYLOAD.addr());
        ui.small(144, y + 12, SOFT, content_type(meta >> 32));
        let p = a + SCRATCH;
        let n = digits(p, len);
        put(p + n, 32);
        put(p + n + 1, 66);
        ui.text(ui.w - 48 - (n + 2) * 12, y + 11, SOFT, p, n + 2);
        rows(ui, a + SECOND, len, skip, count, y + 35);
    } else {
        ui.strong(48, y + 10, MINT, web::FETCH_TARGET.addr());
        rows(ui, a + FIRST, get(a + LENGTH), skip, count, y + 35);
    }
    y + h + 8
}
fn dimensions(ui: &App) -> u64 {
    ui.w | (ui.h << 32)
}
fn post_review(ui: &App, a: u64) {
    ui.label(34, 132, WHITE, web::FETCH_POST_CONFIRM.addr());
    if ui.w < 520 || ui.h < 390 || get(ui.d + NPAINT) + 64 > ui.command_limit {
        ui.small(34, ui.h - 48, SOFT, web::ENLARGE_TO_VERIFY.addr());
        return;
    }
    // If wrapping changes, return to the first page. Progress only moves
    // one step after a complete paint at the current viewport dimensions.
    if get(a + VIEW) != dimensions(ui) {
        set(a + PAGE_NO, 0);
        set(a + VIEW, dimensions(ui));
    }
    let page = get(a + PAGE_NO);
    let dest = rows(ui, a + FIRST, get(a + LENGTH), 0, 0, 0);
    let data = rows(ui, a + SECOND, get(a + POST_META) & 0xffffffff, 0, 0, 0);
    if dest == 0 || data == 0 {
        return;
    }
    let capacity = min(44, div(ui.h - 345, 22));
    // Keep a short destination on every page. For an unusually long URL
    // give it its own opening pages before showing the submitted bytes.
    let pages;
    if dest < capacity {
        let per = capacity - dest;
        pages = div(data + per - 1, per);
        if page >= pages {
            return;
        }
        let y = section(ui, a, false, 161, 0, dest);
        section(ui, a, true, y, page * per, min(per, data - page * per));
    } else {
        let per = capacity + 2;
        let address_pages = div(dest + per - 1, per);
        pages = address_pages + div(data + per - 1, per);
        if page >= pages {
            return;
        }
        if page < address_pages {
            section(ui, a, false, 161, page * per, min(per, dest - page * per));
        } else {
            let start = (page - address_pages) * per;
            section(ui, a, true, 161, start, min(per, data - start));
        }
    }
    set(a + PAGES, pages);
    let last = page + 1 == pages;
    if pages > 1 {
        let y = ui.h - 76;
        if page > 0 {
            ui.button(ui.w - 234, y, 48, web::PREVIOUS_MATCH.addr(), false);
        }
        if !last {
            ui.button(ui.w - 82, y, 48, web::NEXT_MATCH.addr(), false);
        }
        let p = a + SCRATCH;
        let i = digits(p, page + 1);
        put(p + i, 32);
        put(p + i + 1, 47);
        put(p + i + 2, 32);
        let len = digits(p + i + 3, pages);
        ui.words(CENTER, ui.w - 186, y + 13, WHITE, p, i + 3 + len, 104);
    }
    tabs::erase(a + SCRATCH, 128);
    if last {
        ui.button(ui.w - 100, 70, 80, web::FORM_SEND.addr(), true);
        ui.small(34, ui.h - 49, MINT, web::FETCH_SEND_HINT.addr());
        set(a + SHOWN, 1);
    } else {
        ui.small(34, ui.h - 49, SOFT, web::FETCH_PAGING.addr());
        set(a + SHOWN, 2);
    }
}
fn turn_page(ui: &App, a: u64) -> bool {
    if get(a + VIEW) != dimensions(ui) || get(a + SHOWN) == 0 {
        return false;
    }
    let page = get(a + PAGE_NO);
    if page + 1 < get(a + PAGES)
        && (ui.key(142) || ui.key(143) || ui.hit(ui.w - 82, ui.h - 76, 48, 40))
    {
        set(a + PAGE_NO, page + 1);
    } else if page > 0 && (ui.key(140) || ui.key(141) || ui.hit(ui.w - 234, ui.h - 76, 48, 40)) {
        set(a + PAGE_NO, page - 1);
    } else {
        return false;
    }
    set(a + SHOWN, 0);
    true
}

// This sheet is outside the HTML viewport. It has a dedicated key and
// hit target so neither Enter nor the POST review button can sign.
fn auth_review(ui: &App, a: u64) {
    let create = get(a + POST_META) == 1;
    ui.panel(18, 62, ui.w - 36, ui.h - 80, 14, INK);
    ui.panel(18, 62, ui.w - 36, 56, 12, 0xe3f6f1);
    ui.strong(38, 82, MINT, ptr!(b"WebAuthn\0"));
    ui.button(ui.w - 160, 70, 140, web::POST_CANCEL.addr(), false);
    if ui.w < 536 || ui.h < 430 || get(ui.d + NPAINT) + 32 > ui.command_limit {
        ui.small(34, ui.h - 48, SOFT, web::ENLARGE_TO_VERIFY.addr());
        return;
    }
    ui.title(
        40,
        142,
        WHITE,
        if create {
            web::AUTH_NEW.addr()
        } else {
            web::AUTH_USE.addr()
        },
    );
    let count = rows(ui, a + FIRST, get(a + LENGTH), 0, 0, 0);
    let bottom = 242 + count * 22;
    if count == 0 || bottom + 42 > ui.h - 116 {
        ui.small(34, ui.h - 48, SOFT, web::ENLARGE_TO_VERIFY.addr());
        return;
    }
    ui.panel(34, 190, ui.w - 68, 46 + count * 22, 10, 0xf0f8f6);
    ui.strong(48, 200, MINT, web::AUTH_SITE.addr());
    rows(ui, a + FIRST, get(a + LENGTH), 0, count, 225);
    let scope = if get(a + PIN_EXPECTED) != 0 {
        web::AUTH_SCOPE.addr()
    } else if create {
        web::AUTH_LOCAL.addr()
    } else {
        web::AUTH_UNKNOWN.addr()
    };
    ui.small(40, bottom + 8, SOFT, scope);
    ui.button(
        ui.w - 184,
        ui.h - 116,
        144,
        if create {
            web::AUTH_CREATE.addr()
        } else {
            web::AUTH_SIGN_IN.addr()
        },
        true,
    );
    ui.small(40, ui.h - 48, MINT, web::AUTH_HINT.addr());
    set(a + VIEW, dimensions(ui));
    set(a + SHOWN, 1);
}

pub(super) fn auth_result(ui: &App) {
    let p = ui.d + WEB_POST_PAGE * 4096;
    reset(tabs::index(ui));
    if ui.a > 0 && ui.a <= 4096 {
        javascript::respond(ui, 200, p, ui.a);
    } else {
        reject(ui);
    }
    tabs::erase(p, 4096);
    set(ui.s + 128, 0);
}

pub(super) fn draw(ui: &App) -> bool {
    let a = state(ui);
    if get(a) == 0 {
        return false;
    }
    set(a + SHOWN, 0);
    if get(a) == WEB_AUTH_PROMPT {
        auth_review(ui, a);
        return true;
    }
    let oauth = get(a) == WEB_AUTHORIZE;
    let post = !oauth && get(a + POST_META) != 0;
    ui.panel(18, 62, ui.w - 36, ui.h - 80, 14, INK);
    ui.panel(18, 62, ui.w - 36, 56, 12, 0xe3f6f1);
    ui.strong(
        38,
        82,
        MINT,
        if oauth {
            provider(a)
        } else if post {
            ptr!(b"Fetch  /  POST\0")
        } else {
            ptr!(b"Fetch  /  GET\0")
        },
    );
    ui.button(ui.w - 234, 70, 126, web::POST_CANCEL.addr(), false);
    if post {
        post_review(ui, a);
        return true;
    }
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
    let meta = get(a + POST_META);
    let post = op == WEB_FETCH_API && meta != 0;
    if op == WEB_AUTH_PROMPT {
        if get(a + SHOWN) == 1
            && get(a + VIEW) == dimensions(ui)
            && (ui.key(32) || ui.hit(ui.w - 184, ui.h - 116, 144, 40))
        {
            set(ui.d + WEB_PROOF, get(assets::document(ui)));
            set(a + SHOWN, 0);
            ui.request(WEB_AUTH_CONFIRM, 0, 0);
        } else if ui.key(8)
            || ui.key(27)
            || ui.key(20)
            || ui.key(23)
            || ui.key(12)
            || ui.hit(ui.w - 160, 70, 140, 40)
        {
            set(ui.d + WEB_PROOF, get(assets::document(ui)));
            cancel(ui);
            ui.request(WEB_AUTH_CANCEL, 0, 0);
        }
        return;
    }
    if post && turn_page(ui, a) {
        return;
    }
    if (ui.key(13) || ui.hit(ui.w - 100, 70, 80, 40))
        && get(a + SHOWN) == 1
        && (!post || get(a + VIEW) == dimensions(ui))
    {
        let n = if op == WEB_AUTHORIZE {
            restore_address(ui);
            get(ui.s + CURRENT)
        } else {
            // Only confirmed bytes enter the broker's transfer page.
            // GET clears both fields even after a previous POST.
            let size = meta & 0xffffffff;
            if !javascript::pending(ui) || size > 1024 || meta >> 32 > 3 {
                cancel(ui);
                return;
            }
            if post {
                copy(ui.d + WEB_POST_PAGE * 4096, a + SECOND, size);
            }
            set(ui.d + WEB_POST_LEN, size);
            set(ui.d + WEB_FETCH_TYPE, meta >> 32);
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
        && (ui.b == 200
            || ui.b == 201
            || ui.b == 202
            || ui.b == 204
            || ui.b == 400
            || ui.b == 401
            || ui.b == 403
            || ui.b == 404
            || ui.b == 409
            || ui.b == 422
            || ui.b == 500);
    if valid {
        javascript::respond(ui, ui.b, p, n);
    } else {
        reject(ui);
    }
    tabs::erase(p, BODY_LIMIT);
    set(ui.s + 128, 0);
}
