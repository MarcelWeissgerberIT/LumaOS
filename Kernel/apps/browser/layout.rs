//! The regular tokenizer supplies the same nodes to all passes. Keep the
//! original one-pass layout unless the page may contain a flex/grid box.
//! For a box collect direct children, assign widths, then measure wrapped
//! heights. Paint and search see the same final cell rectangles.
use super::*;
use css::geometry::CURRENT;
use css::geometry::*;

#[path = "layout/boxes.rs"]
mod boxes;

// Eight shared pages in EL0. CSS sizing declarations occupy bytes 0..6335.
// Hit records are valid only for the last painted viewport. Rectangle and
// source metadata use separate words, so no document pointer enters a click.
const BASE: u64 = WEB_BASE + (WEB_LAYOUT - WEB_EXTRA) * 4096;
const TRACKS: u64 = BASE + 6336;
const ENABLED: u64 = BASE + 6464;
const END: u64 = BASE + 6480;
const LINKS: u64 = BASE + 6488;
const SCROLLED: u64 = BASE + 6496;
const DIMENSIONS: u64 = BASE + 6504;
const DOCUMENT: u64 = BASE + 6512;
const OWNER: u64 = BASE + 6520;
// 24 pairs of u16 in the gap before the click targets. Rebuilt on
// every pass so sizing, wrapping, find and clicks see identical bounds.
const COLUMNS: u64 = BASE + 6528;
const HITS: u64 = BASE + 6656;
const FIRST: u64 = BASE + 8192;
const LIMIT: u64 = BASE + 8 * 4096;
const STRIDE: u64 = 128;
// The first 64 bytes of each box are a copy of the computed properties.
// Parent records precede their children. They reuse NATURAL and ROW.
const TAG: u64 = 64;
const CHILDREN: u64 = 72;
const NATURAL: u64 = 72;
const X: u64 = 80;
const W: u64 = 88;
const Y: u64 = 96;
const DEPTH: u64 = 96;
const H: u64 = 104;
const DISPLAY: u64 = 112;
const ROW: u64 = 112;
const INVALID: u64 = 120;
const SHADE: u64 = 120;
impl Layout {
    pub(super) fn available(&self, ui: &App) -> u64 {
        ui.w - self.margin - self.right
    }
    pub(super) fn center(&self, ui: &App) -> u64 {
        self.margin + (self.available(ui) >> 1)
    }
}
pub(super) fn enter_column(ui: &App, line: &mut Layout, depth: u64, block: bool, style: u64) {
    let dst = COLUMNS + 4 * depth;
    put(dst, line.margin);
    put(dst + 1, line.margin >> 8);
    put(dst + 2, line.right);
    put(dst + 3, line.right >> 8);
    if line.native
        || !block
        || line.flow != 0
        || line.cell != 0
        || style & (css::HIDDEN | css::DISPLAY) != 0
    {
        return;
    }
    let space = line.available(ui);
    let bounds = column(CURRENT, space);
    if bounds.width < 240 || bounds.width >= space {
        return;
    }
    line.margin = line.margin + bounds.offset;
    line.right = line.right + space - bounds.width - bounds.offset;
}

fn minimum_width(style: u64, space: u64) -> u64 {
    let v = value(style, MIN_W, 0);
    if v == AUTO {
        0
    } else {
        dimension(v, space)
    }
}

struct Column {
    width: u64,
    offset: u64,
}

// Use the same horizontal limits for a line block and a flex/grid parent.
// Percentages refer to the containing column, before fixed margins.
fn column(style: u64, space: u64) -> Column {
    let left = value(style, MARGIN_LEFT, 0);
    let right = value(style, MARGIN_RIGHT, 0);
    let fixed = (if left == AUTO { 0 } else { left }) + (if right == AUTO { 0 } else { right });
    let raw = value(style, WIDTH, AUTO);
    let preferred = if raw == AUTO {
        space - min(space, fixed)
    } else {
        dimension(raw, space)
    };
    let mut width = min(preferred, dimension(value(style, MAX_W, AUTO), space));
    let floor = minimum_width(style, space);
    if width < floor {
        width = min(space, floor);
    }
    let extra = space - width;
    let offset = if left != AUTO {
        min(left, extra)
    } else if right == AUTO {
        extra >> 1
    } else {
        extra - min(right, extra)
    };
    Column { width, offset }
}
pub(super) fn leave_column(line: &mut Layout) {
    let src = COLUMNS + 4 * line.depth;
    line.margin = byte(src) | (byte(src + 1) << 8);
    line.right = byte(src + 2) | (byte(src + 3) << 8);
}
fn matches_page(ui: &App) -> bool {
    let index = tabs::index(ui);
    get(OWNER) == index + 1 && get(DOCUMENT) == get(ui.d + WEB_DOCS + index * 8)
}
pub(super) fn reset(ui: &App) {
    tabs::erase(BASE, (WEB_SAVED - WEB_LAYOUT) * 4096);
    let index = tabs::index(ui);
    set(OWNER, index + 1);
    set(DOCUMENT, get(ui.d + WEB_DOCS + index * 8));
}
// Modal overlays and loading screens may return before document layout.
// Discard their previous hit targets even on those early return paths.
pub(super) fn begin_draw(ui: &App) {
    if javascript::classes_changed(ui) || !matches_page(ui) || css::viewport_changed(ui) {
        css::prepare(ui);
    }
    set(LINKS, 0);
}
pub(super) fn enable() {
    set(ENABLED, 1);
}
pub(super) fn inline(ui: &App, attrs: u64, end: u64) {
    if get(ENABLED) != 0 {
        return;
    }
    let body = ui.d + BODY;
    let style = attr(body, attrs, end, ptr!(b"style\0"));
    let mut p = body + (style & 0xfffff);
    let last = p + (style >> 20);
    while p + 4 <= last {
        if eq(p, 4, ptr!(b"flex\0")) || eq(p, 4, ptr!(b"grid\0")) {
            enable();
            break;
        }
        p = p + 1;
    }
}
pub(super) fn prepare(ui: &App, skip: u64, rows: u64, mode: u64) {
    if mode == 0 && rows != 0 {
        set(LINKS, 0);
        set(SCROLLED, skip);
        set(DIMENSIONS, ui.w | (ui.h << 32));
    }
    set(END, FIRST);
    if get(ENABLED) != 0 {
        walk(ui, 0, 0, 5);
        if get(END) > FIRST {
            walk(ui, 0, 0, 6);
        }
    }
}
pub(super) fn cursor(mode: u64) -> u64 {
    if mode == 5 || ((mode == 0 || mode == 3 || mode == 6) && get(END) > FIRST) {
        FIRST
    } else {
        0
    }
}
pub(super) fn unsupported(line: &Layout) {
    if line.mode == 5 && line.flow != 0 {
        set(line.flow + INVALID, 1);
    }
}
pub(super) fn natural(line: &Layout, pixels: u64) {
    if line.card != 0 && pixels > get(line.card + NATURAL) {
        set(line.card + NATURAL, pixels);
    }
}
pub(super) fn boundary(line: &Layout, old: u64, next: u64) -> bool {
    if line.cursor == 0 || old == line.depth {
        return false;
    }
    if line.flow == 0 {
        return next & css::DISPLAY != 0;
    }
    let depth = get(line.flow + DEPTH);
    line.depth <= depth || (old == depth && line.depth == depth + 1)
}
fn background(ui: &App, line: &Layout, box_at: u64, top: u64, style: u64) {
    if line.mode != 0 || line.rows == 0 || style & css::BG == 0 {
        return;
    }
    let bottom = top + get(box_at + H);
    let start = line.skip * STEP;
    let end = start + line.rows * STEP;
    if bottom <= start || top >= end {
        return;
    }
    let cut = if start > top { start } else { top };
    ui.panel(
        get(box_at + X),
        TOP - 5 + cut - start,
        get(box_at + W),
        min(end, bottom) - cut,
        if cut == top && bottom <= end {
            min(
                value(box_at, RADIUS, 0),
                min(get(box_at + W), bottom - top) >> 1,
            )
        } else {
            0
        },
        (style >> 24) & css::RGB,
    );
}
fn open(ui: &App, line: &mut Layout, tag: u64, style: u64) {
    if style & css::HIDDEN != 0 {
        return;
    }
    let parent = line.flow;
    let at = line.cursor;
    if parent == 0 {
        if style & css::DISPLAY == 0 {
            return;
        }
        if line.mode == 5 {
            if at >= LIMIT {
                return;
            }
            tabs::move64(at, CURRENT, 64);
            set(at + TAG, tag);
            set(at + CHILDREN, 0);
            set(at + DEPTH, line.depth);
            set(at + DISPLAY, style & css::DISPLAY);
            set(at + INVALID, 0);
        } else if at >= get(END) || get(at + TAG) != tag {
            return;
        }
        line.flow = at;
        line.cursor = at + STRIDE;
        line.origin = line.row;
        background(ui, line, at, line.row * STEP, style);
        return;
    }
    if line.depth != get(parent + DEPTH) + 1 {
        return;
    }
    if line.mode == 5 {
        if at >= LIMIT {
            unsupported(line);
            return;
        }
        tabs::move64(at, CURRENT, 64);
        set(at + TAG, tag);
        set(at + NATURAL, 0);
        set(parent + CHILDREN, get(parent + CHILDREN) + 1);
    } else {
        if at >= get(END) || get(at + TAG) != tag {
            return;
        }
        if line.mode == 6 {
            line.row = 0;
        } else {
            let top = line.origin * STEP + get(at + Y);
            set(at + SHADE, style);
            background(ui, line, at, top, style);
            let text = top + value(at, PAD_Y, 0);
            line.row = div(text, STEP);
            line.shift = text - line.row * STEP;
        }
    }
    line.card = at;
    line.cursor = at + STRIDE;
}
fn close(ui: &App, line: &mut Layout) {
    let parent = line.flow;
    if parent == 0 || line.depth > get(parent + DEPTH) {
        return;
    }
    if line.card != 0 {
        if line.mode == 6 {
            boxes::measured(line.card, line.row);
        }
        line.card = 0;
        line.shift = 0;
    }
    if line.depth == get(parent + DEPTH) {
        return;
    }
    if line.mode == 5 {
        if get(parent + INVALID) != 0 || !boxes::horizontal(parent, line.margin, line.available(ui))
        {
            line.cursor = parent;
        }
        set(END, line.cursor);
    } else if line.mode == 6 {
        boxes::vertical(parent);
    } else {
        line.row = line.origin + div(get(parent + H) + STEP - 1, STEP);
    }
    line.flow = 0;
}
pub(super) fn transition(ui: &App, line: &mut Layout, old: u64, tag: u64, style: u64) {
    if line.cursor == 0 || old == line.depth {
        return;
    }
    if line.depth > old {
        open(ui, line, tag, style);
    } else {
        close(ui, line);
    }
}
pub(super) fn direct_item(line: &Layout, tag: u64) -> bool {
    line.card != 0 && get(line.card + TAG) == tag
}
pub(super) fn width(ui: &App, line: &Layout) -> u64 {
    if line.card == 0 {
        if line.cell > 0 {
            return ui.w - line.cell - line.right;
        }
        return line.available(ui);
    }
    if line.mode == 5 {
        return 65535;
    }
    get(line.card + W) - 2 * boxes::pad(line.card)
}
pub(super) fn text_x(line: &Layout, pixels: u64, style: u64) -> u64 {
    let card = line.card;
    let pad = boxes::pad(card);
    let width = get(card + W) - pad * 2;
    let remaining = width - min(width, pixels);
    get(card + X)
        + pad
        + match (style >> 50) & 3 {
            1 => remaining >> 1,
            2 => remaining,
            _ => 0,
        }
}
pub(super) fn text_background(ui: &App, line: &Layout, y: u64, style: u64) {
    let card = line.card;
    // A flat card already has a single clipped background command.
    let bg = css::BG | (css::RGB << 24);
    if get(card + SHADE) & bg == style & bg {
        return;
    }
    let pad = boxes::pad(card);
    ui.panel(
        get(card + X) + pad,
        y - 5,
        get(card + W) - pad * 2,
        STEP,
        0,
        (style >> 24) & css::RGB,
    );
}
// A direct flex or grid link covers only the painted part of its card.
// Wrapping the label does not consume any further hit records.
pub(super) fn card_link(line: &Layout, target: u64) {
    let count = get(LINKS);
    if count > 0 && count <= 96 && get(HITS + (count - 1) * 16) == target {
        return;
    }
    let top = line.origin * STEP + get(line.card + Y);
    let start = line.skip * STEP;
    let cut = if start > top { start } else { top };
    let bottom = min(start + line.rows * STEP, top + get(line.card + H));
    if bottom > cut {
        remember(
            get(line.card + X),
            TOP - 5 + cut - start,
            get(line.card + W),
            bottom - cut,
            target,
        );
    }
}
pub(super) fn remember(x: u64, y: u64, w: u64, h: u64, link: u64) {
    let count = get(LINKS);
    if count >= 96 || w == 0 {
        return;
    }
    let at = HITS + count * 16;
    set(at, link);
    set(at + 8, x | (y << 16) | (w << 32) | (h << 48));
    set(LINKS, count + 1);
}
pub(super) fn click(ui: &App, off: u64) -> bool {
    if !matches_page(ui) || off != get(SCROLLED) || get(DIMENSIONS) != (ui.w | (ui.h << 32)) {
        return false;
    }
    let mut i = 0u64;
    while i < min(get(LINKS), 96) {
        let at = HITS + i * 16;
        let rect = get(at + 8);
        if ui.hit(
            rect & 65535,
            (rect >> 16) & 65535,
            (rect >> 32) & 65535,
            rect >> 48,
        ) {
            let meta = get(at);
            if meta < 65536 {
                javascript::run(ui, meta);
            } else {
                link(ui, meta);
            }
            return true;
        }
        i = i + 1;
    }
    false
}
