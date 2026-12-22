//! Decode into disposable EL0 memory first. Publish only bounded, opaque
//! display pixels. The compositor accepts an offset in this tab, not a pointer.
use super::*;
const ACTION: u64 = 0xfffe0000;

fn composite(c: u64, alpha: u64) -> u64 {
    div(c * alpha + (255 - alpha) * 255 + 127, 255)
}
fn dimension(src: u64, n: u64) -> u64 {
    let mut i = 0u64;
    let mut v = 0u64;
    while i < n {
        let c = byte(src + i);
        if c < 48 || c > 57 || v > 4096 {
            return 0;
        }
        v = v * 10 + c - 48;
        i = i + 1;
    }
    v
}
pub(super) fn store(ui: &App, entry: u64, n: u64) -> bool {
    let dimensions = image::decode(BUFFER, n, DECODED, WORK);
    let sw = dimensions & 65535;
    let sh = dimensions >> 16;
    if sw == 0 || sh == 0 || sw > 1024 || sh > 1024 || sw * sh > 65536 {
        return false;
    }
    let a = area(ui);
    let offset = get(a + PIXEL_COUNT);
    let budget = div(65536 - offset, get(a + COUNT) - get(a + INDEX));
    let target = get(entry + 48);
    let mut w = if target == 0 {
        min(sw, 420)
    } else {
        min(target, 420)
    };
    let mut h = div(sh * w + sw - 1, sw);
    if h > 192 {
        h = 192;
        w = div(sw * h + sh - 1, sh);
    }
    while w * h > budget {
        if w <= 1 || h <= 1 {
            return false;
        }
        if w >= h {
            w = w - 1;
            h = div(sh * w + sw - 1, sw);
        } else {
            h = h - 1;
            w = div(sw * h + sh - 1, sh);
        }
    }
    let mut dst = a + WEB_PIXELS * 4096 + offset * 4;
    let mut y = 0u64;
    while y < h {
        let mut x = 0u64;
        let row = DECODED + div(y * sh, h) * sw * 4;
        while x < w {
            let src = row + div(x * sw, w) * 4;
            let alpha = byte(src + 3);
            put(dst, composite(byte(src + 2), alpha));
            put(dst + 1, composite(byte(src + 1), alpha));
            put(dst + 2, composite(byte(src), alpha));
            put(dst + 3, 0);
            dst = dst + 4;
            x = x + 1;
        }
        y = y + 1;
    }
    set(entry + OFFSET, offset);
    set(entry + LENGTH, w);
    set(entry + HEIGHT, h);
    set(a + PIXEL_COUNT, offset + w * h);
    true
}
pub(crate) fn paint(ui: &App, line: &mut Layout, attrs: u64, stop: u64, style: u64) {
    if style & css::HIDDEN != 0 || line.mode == 1 {
        return;
    }
    line.flush(ui);
    let body = ui.d + BODY;
    let a = area(ui);
    let mut rec = a + IMAGES;
    let end = rec + 4 * ENTRY;
    while rec < end && get(rec) != attrs {
        rec = rec + ENTRY;
    }
    let visible = line.row < line.skip + line.rows && line.mode == 0;
    if rec < end && get(rec + LENGTH) > 0 {
        let w = get(rec + LENGTH);
        let h = get(rec + HEIGHT);
        let height = div(h + STEP - 1, STEP);
        if visible && line.row + height > line.skip {
            let clipped = if line.skip > line.row {
                line.skip - line.row
            } else {
                0
            };
            let offset = get(rec + OFFSET) + clipped * STEP * w;
            let y = line.row + clipped - line.skip;
            let size = min(h - clipped * STEP, (line.rows - y) * STEP);
            if size > 0 && w <= ui.w - 60 {
                ui.record(
                    WEB_BITMAP,
                    if w <= line.available(ui) {
                        css::left(ui, line, css::alignment(style), w)
                    } else {
                        (ui.w - w) >> 1
                    },
                    TOP + y * STEP,
                    tabs::index(ui),
                    w | (size << 16) | (offset << 32),
                );
            }
        }
        line.row = line.row + height;
        return;
    }
    // Never leave an invisible image target when the frame is full.
    if visible && line.row >= line.skip && get(ui.d + NPAINT) + 3 <= ui.command_limit {
        let row = line.row - line.skip;
        let y = TOP + row * STEP;
        let alt = attr(body, attrs, stop, ptr!(b"alt\0"));
        let align = css::alignment(style);
        let mut w = line.available(ui);
        if align != 0 {
            let span = attr(body, attrs, stop, ptr!(b"width\0"));
            let desired = dimension(body + (span & 0xfffff), span >> 20);
            w = min(
                w,
                if desired < 264 {
                    264
                } else {
                    min(desired, 420)
                },
            );
        }
        let x = css::left(ui, line, align, w);
        let loading = get(a + MODE) == 1;
        let actionable = get(document(ui)) != 0
            && !loading
            && target(ui, attr(body, attrs, stop, ptr!(b"src\0"))) != 0;
        let failed = rec < end && get(rec + FAILED) != 0;
        ui.panel(x, y, w, STEP, 6, 0xeaf3f3);
        if alt != 0 {
            let p = body + (alt & 0xfffff);
            ui.words(
                CAPTION,
                x + 11,
                y + 4,
                SOFT,
                p,
                fit(p, alt >> 20, w - 188),
                0,
            );
        } else {
            ui.small(x + 11, y + 4, SOFT, web::IMAGE_ALT.addr());
        }
        let caption = if loading {
            web::ASSET_LOADING.addr()
        } else if failed || !actionable {
            web::ASSET_FAILED.addr()
        } else {
            web::MEDIA_HINT.addr()
        };
        ui.small(
            x + w - 151,
            y + 4,
            if actionable { MINT } else { SOFT },
            caption,
        );
        if actionable {
            set(ui.s + ROWS + row * 8, ACTION | (w << 32));
            set(ui.s + ROW_X + row * 8, x);
        }
    }
    line.row = line.row + 1;
}
pub(crate) fn click(ui: &App, meta: u64) -> bool {
    if meta & 0xffffffff != ACTION {
        return false;
    }
    begin(ui, 1);
    true
}
pub(super) fn width(ui: &App, rec: u64, attrs: u64, stop: u64) {
    let m = attr(ui.d + BODY, attrs, stop, ptr!(b"width\0"));
    if m != 0 {
        set(rec + 48, dimension(ui.d + BODY + (m & 0xfffff), m >> 20));
    }
}
