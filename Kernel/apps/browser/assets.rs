//! Explicit same-origin batches. One slot per tab holds metadata, source
//! bytes and final display pixels. The three receive/decode buffers above
//! them are temporary, shared by successive events and never referenced by JS.
use super::*;
#[path = "assets/images.rs"]
mod images;
#[path = "assets/url.rs"]
mod url;
pub(super) use self::images::{click, paint};
pub(super) use self::url::resolve;

const SPAN: u64 = WEB_SLOT * 4096;
pub(super) const BUFFER: u64 = WEB_BASE + (WEB_BUFFER - WEB_EXTRA) * 4096;
const DECODED: u64 = BUFFER + BODY_LIMIT;
const WORK: u64 = DECODED + 262144;
const MODE: u64 = 0;
const INDEX: u64 = 8;
const COUNT: u64 = 16;
const JS_BYTES: u64 = 24;
const PIXEL_COUNT: u64 = 32;
const JS_ERROR: u64 = 40;
const STYLE_BYTES: u64 = 48;
const STYLE_FOUND: u64 = 56;
const STYLE_ERROR: u64 = 64;
const STYLES: u64 = 896;
const CSS_START: u64 = 84 * 4096;
const CSS_CAP: u64 = 8 * 4096;
// One private page per tab, after the eight external stylesheet pages.
pub(super) fn js_values(ui: &App) -> u64 {
    area(ui) + CSS_START + CSS_CAP
}
const IMAGES: u64 = 128;
const SCRIPTS: u64 = 512;
const ENTRY: u64 = 64;
const SOURCE: u64 = 8;
const OFFSET: u64 = 16;
const LENGTH: u64 = 24;
const HEIGHT: u64 = 32;
const FAILED: u64 = 40;
const TARGET: u64 = WEB_URL_PAGE * 4096;

fn slot(i: u64) -> u64 {
    WEB_BASE + i * SPAN
}
fn area(ui: &App) -> u64 {
    slot(tabs::index(ui))
}
// Page zero holds asset metadata. Pages 1 and 2 hold the JS promise
// chain and response. Page 3 is the tab's browser-owned review dialog.
pub(super) fn chain(i: u64) -> u64 {
    slot(i) + 4096
}
pub(super) fn fetch_base(ui: &App) -> u64 {
    chain(tabs::index(ui))
}
pub(super) fn document(ui: &App) -> u64 {
    ui.d + WEB_DOCS + tabs::index(ui) * 8
}
fn records(base: u64, kind: u64) -> u64 {
    base + if kind == 2 {
        SCRIPTS
    } else if kind == 3 {
        STYLES
    } else {
        IMAGES
    }
}
pub(super) fn reset(ui: &App) {
    tabs::erase(area(ui), SPAN);
    set(
        document(ui),
        if ui.ev == REPLY && (ui.b == 200 || ui.b == WEB_REVIEW_CODE) {
            get(ui.d + WEB_PROOF)
        } else {
            0
        },
    );
}
pub(super) fn close(ui: &App, idx: u64, count: u64) {
    let mut i = idx;
    while i + 1 < count {
        tabs::move64(slot(i), slot(i + 1), SPAN);
        set(ui.d + WEB_DOCS + i * 8, get(ui.d + WEB_DOCS + (i + 1) * 8));
        i = i + 1;
    }
    tabs::erase(slot(count - 1), SPAN);
    set(ui.d + WEB_DOCS + (count - 1) * 8, 0);
}
pub(super) fn cancel(i: u64) {
    let a = slot(i);
    if get(a + MODE) == 2 {
        set(a + JS_BYTES, 0);
    } else if get(a + MODE) == 3 {
        tabs::erase(a + STYLES, 4 * ENTRY);
        tabs::erase(a + CSS_START, CSS_CAP);
        set(a + STYLE_BYTES, 0);
        set(a + STYLE_ERROR, 1);
    }
    set(a + MODE, 0);
}
pub(super) fn pending(ui: &App) -> bool {
    get(area(ui) + MODE) != 0
}
pub(super) fn script_base(ui: &App) -> u64 {
    area(ui) + 4 * 4096
}
pub(super) fn script_end(ui: &App) -> u64 {
    script_base(ui) + get(area(ui) + JS_BYTES)
}
pub(super) fn script(ui: &App, attrs: u64, _stop: u64) -> u64 {
    let mut p = area(ui) + SCRIPTS;
    let end = p + ENTRY * 4;
    while p < end {
        if get(p) == attrs && get(p + LENGTH) > 0 {
            return (script_base(ui) + get(p + OFFSET)) | (get(p + LENGTH) << 32);
        }
        p = p + ENTRY;
    }
    0
}

fn target(ui: &App, meta: u64) -> u64 {
    let n = meta >> 20;
    let off = meta & 0xfffff;
    if n == 0 || off + n > min(get(ui.s + SIZE), DOCUMENT_LIMIT) {
        return 0;
    }
    resolve(ui, ui.d + BODY + off, n, ui.d + TARGET)
}
// Called by the normal HTML tokenizer in discovery mode. Script contents,
// comments and other raw text can never introduce a subrequest.
pub(super) fn discover(ui: &App, kind: u64, attrs: u64, stop: u64) {
    let a = area(ui);
    if get(a + MODE) != kind {
        return;
    }
    let count = get(a + COUNT);
    let meta = if kind == 3 {
        attr(ui.d + BODY, attrs, stop, ptr!(b"href\0"))
    } else if kind == 2 {
        javascript::external(ui, attrs, stop)
    } else {
        attr(ui.d + BODY, attrs, stop, ptr!(b"src\0"))
    };
    if meta == 0 || target(ui, meta) == 0 {
        return;
    }
    if count >= 4 {
        if kind == 2 {
            set(a + JS_ERROR, 1);
        }
        return;
    }
    let entry = records(a, kind) + count * ENTRY;
    set(entry, attrs);
    set(entry + SOURCE, meta);
    if kind == 1 {
        images::width(ui, entry, attrs, stop);
    }
    set(a + COUNT, count + 1);
}
fn next(ui: &App) {
    let a = area(ui);
    let kind = get(a + MODE);
    let i = get(a + INDEX);
    let rec = records(a, kind) + i * ENTRY;
    if i >= get(a + COUNT) || (kind == 2 && get(a + JS_ERROR) != 0) {
        set(a + MODE, 0);
        if kind == 2 {
            if get(a + JS_ERROR) == 0 {
                javascript::run(ui, 0);
                if javascript::on(ui) {
                    set(ui.d + WEB_RESULT, 2);
                }
            }
        } else if kind == 3 {
            css::prepare(ui);
            set(ui.s + 128, 0);
            if get(a + STYLE_BYTES) > 0 {
                set(ui.d + WEB_RESULT, 3);
            }
        } else if get(a + PIXEL_COUNT) > 0 {
            set(ui.d + WEB_RESULT, 1);
        }
        return;
    }
    let n = target(ui, get(rec + SOURCE));
    if n == 0 || get(document(ui)) == 0 {
        cancel(tabs::index(ui));
        return;
    }
    let ticket = tabs::begin(ui);
    set(ui.d + WEB_KIND, kind);
    set(ui.d + WEB_PROOF, get(document(ui)));
    ui.request(WEB_ASSET, ticket, n);
}
pub(super) fn begin(ui: &App, kind: u64) {
    if get(ui.s + EDIT) != 0 || find::active(ui) || tabs::loading(ui) {
        return;
    }
    let a = area(ui);
    if kind == 2 && javascript::on(ui) {
        javascript::run(ui, 0);
        tabs::erase(a + SCRIPTS, 4 * ENTRY);
        tabs::erase(script_base(ui), 65536);
        set(a + JS_BYTES, 0);
        return;
    }
    if kind == 2 {
        set(a + JS_ERROR, 0);
        set(a + JS_BYTES, 0);
    } else if kind == 3 {
        if get(a + STYLE_FOUND) == 0 {
            return;
        }
        set(a + STYLE_BYTES, 0);
        set(a + STYLE_ERROR, 0);
        tabs::erase(a + CSS_START, CSS_CAP);
    } else {
        set(a + PIXEL_COUNT, 0);
    }
    tabs::erase(records(a, kind), 4 * ENTRY);
    if kind == 3 {
        css::prepare(ui);
    }
    set(a + MODE, kind);
    set(a + INDEX, 0);
    set(a + COUNT, 0);
    if get(document(ui)) != 0 {
        layout(ui, 0, 0, 4);
    }
    next(ui);
}
fn commit(dst: u64, src: u64, n: u64) {
    let aligned = (n >> 3) << 3;
    tabs::move64(dst, src, aligned);
    copy(dst + aligned, src + aligned, n - aligned);
}
// Single-member gzip is decoded in the browser's own address space. A
// bad trailer, truncated payload or excessive output publishes no bytes.
pub(super) fn unpack(ui: &App, src: u64) -> u64 {
    let encoding = get(ui.d + WEB_ENCODING);
    if (ui.b != 200 && !(ui.ev == WEB_ARRIVED && get(ui.d + WEB_KIND) == WEB_FETCH_KIND))
        || encoding == 0
    {
        return ui.a;
    }
    // Only the active tab's saved slot is empty. Borrow it for the
    // validated expansion, leaving the inactive tabs completely untouched.
    let doc = ui.ev == REPLY;
    let decoded = if doc {
        tabs::body(tabs::index(ui))
    } else {
        DECODED
    };
    let limit = if doc { DOCUMENT_LIMIT } else { BODY_LIMIT };
    let mut n = ui.a;
    if encoding & WEB_GZIP != 0 {
        n = image::gunzip(src, n, decoded, limit, WORK);
        if n != 0 {
            commit(src, decoded, n);
        }
        if doc {
            tabs::erase(decoded, DOCUMENT_LIMIT);
        }
    }
    // Convert the fully decoded HTML before parsing. Expansion must stay
    // inside one tab's document and must never commit a truncated prefix.
    if ui.ev == REPLY && encoding & WEB_LATIN1 != 0 {
        let mut i = 0u64;
        let mut out = 0u64;
        while i < n {
            let c = byte(src + i);
            if out + 1 + (c >= 128) as u64 > DOCUMENT_LIMIT {
                tabs::erase(decoded, DOCUMENT_LIMIT);
                return 0;
            }
            if c >= 128 {
                put(decoded + out, 192 | (c >> 6));
                out = out + 1;
                put(decoded + out, 128 | (c & 63));
            } else {
                put(decoded + out, c);
            }
            out = out + 1;
            i = i + 1;
        }
        commit(src, decoded, out);
        tabs::erase(decoded, DOCUMENT_LIMIT);
        return out;
    }
    n
}
pub(super) fn arrived(ui: &App) {
    let a = area(ui);
    let kind = get(a + MODE);
    let i = get(a + INDEX);
    tabs::finish(ui);
    if kind == 0 || get(ui.d + WEB_KIND) != kind || i >= get(a + COUNT) || i >= 4 {
        cancel(tabs::index(ui));
        return;
    }
    let rec = records(a, kind) + i * ENTRY;
    let n = unpack(ui, BUFFER);
    let ok = ui.b == 200 && n > 0 && n <= BODY_LIMIT;
    if kind == 2 {
        let used = get(a + JS_BYTES);
        if !ok || n > 65536 - used {
            set(a + JS_ERROR, 1);
            set(a + JS_BYTES, 0);
        } else {
            copy(script_base(ui) + used, BUFFER, n);
            set(rec + OFFSET, used);
            set(rec + LENGTH, n);
            set(a + JS_BYTES, used + n);
        }
    } else if kind == 3 {
        let used = get(a + STYLE_BYTES);
        if !ok || n > CSS_CAP - used {
            set(a + STYLE_ERROR, 1);
        } else {
            copy(a + CSS_START + used, BUFFER, n);
            set(rec + OFFSET, used);
            set(rec + LENGTH, n);
            set(a + STYLE_BYTES, used + n);
        }
    } else if !ok || !images::store(ui, rec, n) {
        set(rec + FAILED, 1);
    }
    // A refused enqueue ends this batch, including when networking
    // was switched off before the first image was requested.
    if get(ui.d + WEB_LEFT) == 0 && i + 1 < get(a + COUNT) {
        cancel(tabs::index(ui));
        return;
    }
    set(a + INDEX, i + 1);
    next(ui);
}
pub(super) fn js_failed(ui: &App) -> bool {
    get(area(ui) + JS_ERROR) != 0
}

// Revisit each link at its original position among inline styles. The CSS
// parser sees stable spans in the tab's own slot, never the receive buffer.
pub(super) fn stylesheet(ui: &App, attrs: u64, stop: u64, mode: u64) {
    if get(document(ui)) == 0 {
        return;
    }
    let body = ui.d + BODY;
    let rel = attr(body, attrs, stop, ptr!(b"rel\0"));
    if rel == 0 || !eq(body + (rel & 0xfffff), rel >> 20, ptr!(b"stylesheet\0")) {
        return;
    }
    let media = attr(body, attrs, stop, ptr!(b"media\0"));
    if media != 0
        && !eq(body + (media & 0xfffff), media >> 20, ptr!(b"all\0"))
        && !eq(body + (media & 0xfffff), media >> 20, ptr!(b"screen\0"))
    {
        return;
    }
    if mode == 4 {
        discover(ui, 3, attrs, stop);
        return;
    }
    let a = area(ui);
    let href = attr(body, attrs, stop, ptr!(b"href\0"));
    if get(a + STYLE_FOUND) == 0 && target(ui, href) > 0 {
        set(a + STYLE_FOUND, 1);
    }
    if get(a + MODE) == 3 {
        return;
    }
    let mut r = a + STYLES;
    while r < a + STYLES + 4 * ENTRY {
        if get(r) == attrs && get(r + LENGTH) > 0 {
            let from = a + CSS_START + get(r + OFFSET);
            css::sheet(ui, from, from + get(r + LENGTH));
            return;
        }
        r = r + ENTRY;
    }
}
pub(super) fn has_css(ui: &App) -> bool {
    get(area(ui) + STYLE_FOUND) != 0
}
pub(super) fn css_error(ui: &App) -> bool {
    get(area(ui) + STYLE_ERROR) != 0
}
