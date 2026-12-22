//! Text cascade. Selectors refer to stable spans in the active HTML or
//! stylesheet. Rebuild before layout whenever either backing store changes.
use super::*;

#[path = "css/geometry.rs"]
pub(super) mod geometry;
#[path = "css/media.rs"]
mod media;
#[path = "css/selectors.rs"]
mod selectors;
#[path = "css/values.rs"]
mod values;
#[path = "css/variables.rs"]
mod variables;

// Two non-contiguous pages. Page 28 holds a header, 24 open elements,
// a sorted index, then the first 32 records. The other 64 occupy page 31.
// Pages 29 and 30 belong to navigation and POST respectively.
const CACHE: u64 = 28 * 4096;
const TEMP: u64 = CACHE + 16;
const STACK: u64 = CACHE + 64;
const NODE: u64 = 56;
const ORDER: u64 = STACK + 24 * NODE;
const COUNT: u64 = 96;
const VIEWPORT: u64 = CACHE + 48;
const ALL: u64 = 0xffffffffffffffff;
const SHEETS: u64 = CACHE + 40;
// The last two layout pages are available only during preparation. The
// class prefilter uses the preceding 16 KiB, so they never overlap.
const SOURCES: u64 = WEB_BASE + (WEB_LAYOUT - WEB_EXTRA) * 4096 + 24576;
pub(super) const FG: u64 = 1u64 << 48;
pub(super) const BG: u64 = 1u64 << 49;
const ALIGN: u64 = 3u64 << 50;
pub(super) const CENTER: u64 = 1u64 << 50;
const RIGHT: u64 = 2u64 << 50;
pub(super) const UNDER: u64 = 1u64 << 52;
pub(super) const HIDDEN: u64 = 1u64 << 53;
pub(super) const PRE: u64 = 1u64 << 54;
pub(super) const BAR: u64 = 1u64 << 55;
pub(super) const BOLD: u64 = 1u64 << 56;
pub(super) const FLEX: u64 = 1u64 << 57;
pub(super) const GRID: u64 = 1u64 << 58;
pub(super) const DISPLAY: u64 = FLEX | GRID;
pub(super) const INLINE_BOX: u64 = 1u64 << 59;
pub(super) const BLOCK: u64 = 1u64 << 60;
const BOX: u64 = DISPLAY | INLINE_BOX | BLOCK;
pub(super) const RGB: u64 = 0xffffff;

fn record(ui: &App, i: u64) -> u64 {
    if i < 32 {
        ui.d + CACHE + 2048 + i * 64
    } else {
        ui.d + 31 * 4096 + (i - 32) * 64
    }
}
fn lower(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn same(p: u64, k: u64, n: u64, fold: bool) -> bool {
    let mut i = 0u64;
    while i < n {
        let a = byte(p + i);
        let b = byte(k + i);
        if if fold { lower(a) != lower(b) } else { a != b } {
            return false;
        }
        i = i + 1;
    }
    true
}
fn skip(mut p: u64, end: u64) -> u64 {
    while p < end && space(byte(p)) {
        p = p + 1;
    }
    p
}
fn trim(p: u64, mut end: u64) -> u64 {
    while p < end && space(byte(end - 1)) {
        end = end - 1;
    }
    end
}
fn comment(p: u64, end: u64) -> bool {
    p + 1 < end && byte(p) == 47 && byte(p + 1) == 42
}
fn trivia(mut p: u64, end: u64) -> u64 {
    p = skip(p, end);
    while comment(p, end) {
        p = p + 2;
        while p + 1 < end && !(byte(p) == 42 && byte(p + 1) == 47) {
            p = p + 1;
        }
        if p + 1 >= end {
            return end;
        }
        p = skip(p + 2, end);
    }
    p
}
// Skip delimited tokens, including strings, functions and nested blocks.
// Stop only at an unquoted delimiter at the original nesting level.
fn scan(mut p: u64, end: u64, a: u64, b: u64) -> u64 {
    let mut q = 0u64;
    let mut nest = 0u64;
    while p < end {
        let c = byte(p);
        if c == 92 {
            p = min(end, p + 2);
            continue;
        }
        if q != 0 {
            if c == q {
                q = 0;
            }
        } else if quote(c) {
            q = c;
        } else if comment(p, end) {
            p = trivia(p, end);
            continue;
        } else if nest == 0 && (c == a || c == b) {
            break;
        } else if c == 123 || c == 40 || c == 91 {
            nest = nest + 1;
        } else if nest != 0 && (c == 125 || c == 41 || c == 93) {
            nest = nest - 1;
        }
        p = p + 1;
    }
    p
}
// Ignore trailing comments only at token boundaries.
fn tail(start: u64, end: u64) -> u64 {
    let mut p = start;
    let mut last = p;
    while p < end {
        if space(byte(p)) || comment(p, end) {
            p = trivia(p, end);
        } else {
            p = p + 1;
            last = p;
        }
    }
    last
}
fn merge(old: u64, mask: u64, value: u64) -> u64 {
    (old & (ALL - mask)) | (value & mask)
}

fn dimensions(ui: &App) -> u64 {
    ui.w | (ui.h << 32)
}
pub(super) fn viewport_changed(ui: &App) -> bool {
    let view = get(ui.d + VIEWPORT);
    view != 0 && view != dimensions(ui)
}
pub(super) fn prepare(ui: &App) {
    set(ui.d + CACHE, 0);
    set(ui.d + CACHE + 8, 0);
    set(ui.d + VIEWPORT, 0);
    set(ui.d + SHEETS, 0);
    layout::reset(ui);
    tabs::reset_title(ui);
    // Discard impossible class selectors before spending the 96-rule budget.
    walk(ui, 0, 0, 7);
    layout(ui, 0, 0, 2);
    // Gather all definitions before resolving any consumer, including
    // earlier style blocks whose variables appear in a later stylesheet.
    variables::finish(ui);
    let count = get(ui.d + SHEETS);
    let mut i = 0u64;
    while i < count && get(ui.d + CACHE) < COUNT {
        let at = SOURCES + i * 16;
        rules(ui, get(at), get(at + 8), 0, false);
        i = i + 1;
    }
    tabs::erase(SOURCES, count * 16);
}
pub(super) fn classes(ui: &App, tag: u64, attrs: u64, end: u64) {
    selectors::index(ui, tag, 0, attrs, end);
}
pub(super) fn sheet(ui: &App, p: u64, end: u64) {
    let count = get(ui.d + SHEETS);
    if p < end && count < 512 {
        let at = SOURCES + count * 16;
        set(at, p);
        set(at + 8, end);
        set(ui.d + SHEETS, count + 1);
        rules(ui, p, end, 0, true);
    }
}
fn rules(ui: &App, mut p: u64, end: u64, level: u64, variables: bool) {
    let temp = ui.d + TEMP;
    while p < end && get(ui.d + CACHE) < COUNT {
        let start = trivia(p, end);
        let open = scan(start, end, 123, 59);
        if open == end {
            break;
        }
        if byte(open) == 59 {
            p = open + 1;
            continue;
        }
        let close = scan(open + 1, end, 125, 125);
        if close == end {
            break;
        }
        p = close + 1;
        if byte(start) == 64 {
            if level < 3 && start + 6 < open && eq(start, 6, ptr!(b"@media\0")) {
                if media::matches(ui, start + 6, open) {
                    rules(ui, open + 1, close, level + 1, variables);
                }
            }
            continue;
        }
        if variables {
            if eq(start, tail(start, open) - start, ptr!(b":root\0")) {
                values::properties(ui, temp, open + 1, close, true);
            }
            continue;
        }
        let meta = values::properties(ui, temp, open + 1, close, false);
        if (get(temp) == 0 && get(geometry::TEMP) == 0) || !selectors::valid(start, open) {
            continue;
        }
        let mut key = start;
        while key < open && get(ui.d + CACHE) < COUNT {
            key = trivia(key, open);
            let next = scan(key, open, 44, 44);
            let finish = tail(key, next);
            if finish > key && finish - key <= 160 {
                insert(ui, key, finish, meta);
            }
            key = next + 1;
        }
    }
}
// Insertion sort the small byte index once. Later rules of equal specificity
// win. An important property is protected independently from the other bits.
fn insert(ui: &App, key: u64, end: u64, meta: u64) {
    let count = get(ui.d + CACHE);
    let at = record(ui, count);
    if !selectors::compile(at, key, end) {
        return;
    }
    geometry::save(count);
    if get(ui.d + TEMP + 8) & DISPLAY != 0 {
        layout::enable();
    }
    set(at + 16, get(ui.d + TEMP));
    set(at + 24, get(ui.d + TEMP + 8));
    set(at + 32, get(ui.d + TEMP + 16));
    set(at + 40, meta);
    let rank = get(at + 8) >> 8;
    let order = ui.d + ORDER;
    let mut j = count;
    while j > 0 {
        let prev = byte(order + j - 1);
        if get(record(ui, prev) + 8) >> 8 <= rank {
            break;
        }
        put(order + j, prev);
        j = j - 1;
    }
    put(order + j, count);
    set(ui.d + CACHE, count + 1);
}
pub(super) fn alignment(style: u64) -> u64 {
    style & ALIGN
}
// Replaced elements participate in the cascade but cannot become ancestors.
pub(super) fn leaf(ui: &App, line: &Layout, tag: u64, n: u64, attrs: u64, end: u64) -> u64 {
    if line.depth >= 24 {
        return line.style;
    }
    push(ui, line.depth, tag, n, line.style);
    apply(ui, tag, n, attrs, end, line.style, line.depth + 1)
}
pub(super) fn left(ui: &App, line: &Layout, style: u64, pixels: u64) -> u64 {
    let indent = if style & BAR != 0 { 16u64 } else { 0 };
    let room = line.available(ui);
    let extra = room - min(room, pixels);
    match style & ALIGN {
        CENTER => line.margin + (extra >> 1),
        RIGHT => line.margin + extra,
        _ => line.margin + indent,
    }
}
// One source-over operation per winning property. A fade of zero means
// opaque. 51000 preserves both byte alpha and three decimal places.
const SCALE: u64 = 51000;
const COLORS: u64 = (1u64 << 48) - 1;
const BACK: u64 = BG | (RGB << 24);
const LOW: u64 = 65535;
const HIGH: u64 = LOW << 16;

// Store the two original colors per open element, before compositing.
// The 24 aligned words contain RGB, RGB and the foreground fade. The
// next 48 bytes hold background fades. Both end before the first rule.
// A child can thus inherit translucent text over a different background.
const SOURCES_RGB: u64 = CACHE + 1792;
const BACK_FADES: u64 = SOURCES_RGB + 24 * 8;
struct Paint {
    style: u64,
    fades: u64,
}
fn over(ink: u64, base: u64, fade: u64) -> u64 {
    if fade == 0 {
        return ink;
    }
    if fade == SCALE {
        return base;
    }
    let mut shift = 0u64;
    let mut out = 0u64;
    while shift < 24 {
        let a = (ink >> shift) & 255;
        let b = (base >> shift) & 255;
        let c = div(a * (SCALE - fade) + b * fade + (SCALE >> 1), SCALE);
        out = out | (c << shift);
        shift = shift + 8;
    }
    out
}
impl Paint {
    fn parent(ui: &App, depth: u64, inherited: u64) -> Paint {
        if depth < 2 {
            return Paint {
                style: inherited,
                fades: SCALE << 16,
            };
        }
        let raw = get(ui.d + SOURCES_RGB + (depth - 2) * 8);
        let back = ui.d + BACK_FADES + (depth - 2) * 2;
        Paint {
            style: merge(inherited, COLORS, raw),
            fades: (raw >> 48) | (byte(back) << 16) | (byte(back + 1) << 24),
        }
    }
    fn cascade(&mut self, mask: u64, value: u64, meta: u64, parent: &Paint) {
        let mut copied = meta & (ALL - COLORS);
        if mask & FG != 0 {
            let from = if copied & FG != 0 {
                copied = copied | RGB;
                parent.fades
            } else {
                meta
            };
            self.fades = merge(self.fades, LOW, from);
        }
        if mask & BG != 0 {
            let from = if copied & BG != 0 {
                copied = copied | (RGB << 24);
                parent.fades
            } else {
                meta
            };
            self.fades = merge(self.fades, HIGH, from);
        }
        self.style = merge(self.style, mask, merge(value, copied, parent.style));
    }
    fn finish(&self, ui: &App, depth: u64, inherited: u64, tag: u64, n: u64) -> u64 {
        let at = ui.d + SOURCES_RGB + (depth - 1) * 8;
        let back = ui.d + BACK_FADES + (depth - 1) * 2;
        set(at, (self.style & COLORS) | (self.fades << 48));
        put(back, self.fades >> 16);
        put(back + 1, self.fades >> 24);
        let mut style = self.style;
        let mut paper = if inherited & BG == 0 {
            INK
        } else {
            (inherited >> 24) & RGB
        };
        let fade = self.fades >> 16;
        if style & BG == 0 || fade == SCALE {
            style = merge(style, BACK, inherited);
        } else {
            paper = over((style >> 24) & RGB, paper, fade);
            style = merge(style, BACK, BG | (paper << 24));
        }
        let text = self.fades & LOW;
        if style & FG != 0 && text != 0 {
            // Native controls may draw several different default fills.
            // Leave their text color to the native painter in that case.
            if style & BG == 0
                && (eq(tag, n, ptr!(b"button\0"))
                    || eq(tag, n, ptr!(b"input\0"))
                    || eq(tag, n, ptr!(b"select\0")))
            {
                style = style & (ALL - (FG | RGB));
            } else {
                style = merge(style, RGB, over(style & RGB, paper, text));
            }
        }
        style | (inherited & HIDDEN)
    }
}
pub(super) fn apply(
    ui: &App,
    tag: u64,
    n: u64,
    attrs: u64,
    end: u64,
    mut style: u64,
    depth: u64,
) -> u64 {
    let inherited = style;
    let parent = Paint::parent(ui, depth, inherited);
    style = parent.style & (ALL - (BOX | BACK));
    geometry::clear(geometry::CURRENT);
    if eq(tag, n, ptr!(b"pre\0")) {
        style = style | PRE;
    }
    if eq(tag, n, ptr!(b"b\0")) || eq(tag, n, ptr!(b"strong\0")) {
        style = style | BOLD;
    }
    if eq(tag, n, ptr!(b"u\0")) {
        style = style | UNDER;
    }
    let body = ui.d + BODY;
    if eq(tag, n, ptr!(b"a\0")) && attr(body, attrs, end, ptr!(b"href\0")) != 0 {
        style = style | UNDER;
    }
    // HTML presentational hints precede author rules, including inline styles.
    // The presence of hidden counts even without a value. A descendant
    // cannot undo the display state inherited from a hidden ancestor.
    if forms::hidden_attribute(attrs, end) {
        style = style | HIDDEN;
    }
    if eq(tag, n, ptr!(b"center\0")) {
        style = (style & (ALL - ALIGN)) | CENTER;
    } else if eq(tag, n, ptr!(b"div\0"))
        || eq(tag, n, ptr!(b"td\0"))
        || eq(tag, n, ptr!(b"th\0"))
        || eq(tag, n, ptr!(b"p\0"))
    {
        let span = attr(body, attrs, end, ptr!(b"align\0"));
        let p = body + (span & 0xfffff);
        if eq(p, span >> 20, ptr!(b"center\0")) {
            style = (style & (ALL - ALIGN)) | CENTER;
        } else if eq(p, span >> 20, ptr!(b"right\0")) {
            style = (style & (ALL - ALIGN)) | RIGHT;
        } else if eq(p, span >> 20, ptr!(b"left\0")) {
            style = style & (ALL - ALIGN);
        }
    }
    let mut paint = Paint {
        style,
        fades: (parent.fades & LOW) | (SCALE << 16),
    };
    let count = get(ui.d + CACHE);
    let mut important = 0u64;
    if count > 0 {
        let node = ui.d + STACK + (depth - 1) * NODE;
        let filter = selectors::index(ui, tag, node, attrs, end);
        let mut i = 0u64;
        while i < count {
            let index = byte(ui.d + ORDER + i);
            let rec = record(ui, index);
            i = i + 1;
            let need = get(rec + 48);
            if filter & need != need {
                continue;
            }
            if selectors::matches(ui, depth, rec) {
                geometry::cascade(index);
                let priority = get(rec + 32);
                let mask = get(rec + 16) & ((ALL - important) | priority);
                paint.cascade(mask, get(rec + 24), get(rec + 40), &parent);
                important = important | priority;
            }
        }
    }
    let inline = attr(body, attrs, end, ptr!(b"style\0"));
    if inline != 0 {
        let p = body + (inline & 0xfffff);
        let dst = ui.d + TEMP;
        let meta = values::properties(ui, dst, p, p + (inline >> 20), false);
        geometry::cascade(COUNT);
        let mask = get(dst) & ((ALL - important) | get(dst + 16));
        paint.cascade(mask, get(dst + 8), meta, &parent);
    }
    paint.finish(ui, depth, inherited, tag, n)
}
// Void elements count as siblings but can never own the next tag.
// br and hr also have dedicated line-layout behavior in the caller.
pub(super) fn void_tag(tag: u64, n: u64) -> bool {
    match n {
        2 => eq(tag, n, ptr!(b"br\0")) || eq(tag, n, ptr!(b"hr\0")),
        3 => eq(tag, n, ptr!(b"img\0")) || eq(tag, n, ptr!(b"col\0")) || eq(tag, n, ptr!(b"wbr\0")),
        4 => {
            eq(tag, n, ptr!(b"meta\0"))
                || eq(tag, n, ptr!(b"link\0"))
                || eq(tag, n, ptr!(b"area\0"))
                || eq(tag, n, ptr!(b"base\0"))
        }
        5 => {
            eq(tag, n, ptr!(b"input\0"))
                || eq(tag, n, ptr!(b"embed\0"))
                || eq(tag, n, ptr!(b"param\0"))
                || eq(tag, n, ptr!(b"track\0"))
        }
        6 => eq(tag, n, ptr!(b"source\0")),
        _ => false,
    }
}
// Each open element owns the current child number in the high half
// of its tag length. The header word just before the stack counts roots.
// The HTML walk reports opening tags even for nodes skipped by painting.
fn tag_len(at: u64) -> u64 {
    get(at + 8) & 0xffffffff
}
fn counter(root: u64, node: u64) -> u64 {
    if node == root {
        root - 8
    } else {
        node - NODE + 8
    }
}
pub(super) fn start_tree(ui: &App) {
    set(ui.d + STACK - 8, 0);
}
pub(super) fn child(ui: &App, depth: u64) {
    if depth < 24 && get(ui.d + CACHE) != 0 {
        let root = ui.d + STACK;
        let at = counter(root, root + depth * NODE);
        set(at, get(at) + (1u64 << 32));
    }
}
fn position(root: u64, node: u64) -> u64 {
    if node == 0 {
        0
    } else {
        get(counter(root, node)) >> 32
    }
}
pub(super) fn push(ui: &App, depth: u64, tag: u64, n: u64, style: u64) {
    let at = ui.d + STACK + depth * NODE;
    set(at, tag);
    set(at + 8, n);
    set(at + 16, style);
}
pub(super) fn pop(ui: &App, depth: u64, tag: u64, n: u64) -> u64 {
    let mut i = depth;
    while i > 0 {
        i = i - 1;
        let at = ui.d + STACK + i * NODE;
        if tag_len(at) == n && same(get(at), tag, n, true) {
            return i;
        }
    }
    depth
}
pub(super) fn style(ui: &App, depth: u64) -> u64 {
    get(ui.d + STACK + depth * NODE + 16)
}
