//! Inline text and links share one line box. Hold at most ten fragments
//! in the 1536 spare bytes following the per-row link table on page 8.
//! No HTML pointer or paint command survives the current layout pass.
use super::*;
use css::geometry::CURRENT;
use css::geometry::*;

const FIRST: u64 = ROW_X + 128 * 8;
const STRIDE: u64 = 144;
const LIMIT: u64 = 10;
const TEXT: u64 = 32;
// The card has already resolved its padding. Never apply it twice.
pub(super) const CARD_LINK: u64 = 1u64 << 48;

// Four capped horizontal edges, corner radius and vertical padding.
fn margin(id: u64) -> u64 {
    let n = value(CURRENT, id, 0);
    if n == AUTO {
        0
    } else {
        min(n, 96)
    }
}
pub(super) fn edges() -> u64 {
    margin(MARGIN_LEFT)
        | (margin(MARGIN_RIGHT) << 8)
        | (min(value(CURRENT, PAD_LEFT, 0), 64) << 16)
        | (min(value(CURRENT, PAD_RIGHT, 0), 64) << 24)
        | (min(value(CURRENT, RADIUS, 0), 24) << 32)
        | (min(value(CURRENT, PAD_Y, 0), 12) << 40)
}

impl Layout {
    // A percentage cell beside a centred field can hold short inline
    // help. Reuse its first row only when both columns actually fit.
    // Other cells continue in source order at the later of the two ends.
    pub(super) fn side_cell(&mut self, ui: &App, body: u64, attrs: u64, end: u64) {
        let field = self.form_row;
        self.form_row = 0;
        let span = attr(body, attrs, end, ptr!(b"width\0"));
        let p = body + (span & 0xfffff);
        if span >> 20 != 3
            || byte(p + 2) != 37
            || byte(p) < 49
            || byte(p) > 52
            || byte(p + 1) < 48
            || byte(p + 1) > 57
            || self.card != 0
            || css::alignment(self.style) != 0
        {
            return;
        }
        let pct = (byte(p) - 48) * 10 + byte(p + 1) - 48;
        let avail = self.available(ui);
        let w = div(avail * pct, 100);
        let occupied = field >> 32;
        let start = (field & 0xffffffff) - 1;
        if w < 144 || 2 * w + occupied + 24 > avail || start + 2 > self.row {
            self.style = self.style | css::CENTER;
            return;
        }
        self.cell = ui.w - self.right - w;
        self.resume = self.row;
        self.row = start;
    }
    pub(super) fn end_cell(&mut self, ui: &App) {
        self.flush(ui);
        if self.cell != 0 {
            self.cell = 0;
            if self.row < self.resume {
                self.row = self.resume;
            }
            self.width = layout::width(ui, self);
        }
    }

    // When the next intact word fits only on a fresh line, carry the
    // uncommitted fragment there. Whitespace at that boundary collapses.
    pub(super) fn fragment(&mut self, ui: &App, n: u64) {
        if n == 0 {
            return;
        }
        let p = ui.s + LINE_BUF;
        let width = if self.style & css::PRE != 0 {
            utf8::fixed_width(p, n)
        } else {
            measure(p, n)
        };
        let mut edges = self.edges;
        let mut left = (edges & 255) + self.inset;
        let mut right = (edges >> 8) & 255;
        let mut pad = ((edges >> 16) & 255) + ((edges >> 24) & 255);
        if left + width + right + pad > self.width {
            edges = 0;
            left = 0;
            right = 0;
            pad = 0;
        }
        let mut gap = if self.space_before {
            widths::advance(32)
        } else {
            0
        };
        let size = left + width + right + pad;
        if self.runs == LIMIT || self.extent + gap + size > self.width {
            self.commit(ui);
        }
        if self.runs == 0 {
            gap = 0;
            self.align = self.style;
        }
        let at = ui.s + FIRST + self.runs * STRIDE;
        let mut offset = 0u64;
        if self.runs != 0 {
            let prev = get(at + 16 - STRIDE);
            offset = (prev >> 40) + (prev & 255) + if gap > 0 { 1 } else { 0 };
        }
        set(at, self.style);
        set(at + 8, self.link);
        set(
            at + 16,
            n | (width << 8) | ((self.extent + left + gap) << 24) | (offset << 40),
        );
        set(at + 24, edges);
        copy(at + TEXT, p, n);
        self.extent = self.extent + gap + size;
        self.runs = self.runs + 1;
        self.inset = 0;
        self.space_before = false;
    }

    pub(super) fn split(&mut self, ui: &App) {
        self.fragment(ui, self.n);
        self.n = 0;
        self.used = 0;
        self.word = 0;
    }

    pub(super) fn commit(&mut self, ui: &App) {
        if self.runs == 0 {
            return;
        }
        if self.mode == 5 {
            layout::natural(self, self.extent);
        } else {
            self.paint_line(ui);
        }
        self.runs = 0;
        self.extent = 0;
    }

    fn paint_line(&mut self, ui: &App) {
        let start = ui.s + FIRST;
        let large = self.card == 0
            && self.heading == 1
            && self.runs == 1
            && get(start + 8) == 0
            && (get(start + 16) & 255) * 22 + 10 <= self.available(ui)
            && css::alignment(self.align) == 0;
        let mut height = if large { 2u64 } else { 1 };
        let mut i = 0u64;
        while i < self.runs {
            let at = start + i * STRIDE;
            if (get(at + 24) >> 40) & 255 > 2 {
                height = 2;
            }
            i = i + 1;
        }
        if self.mode == 3 {
            // Search sees no paint pass. Compact the fragments in place,
            // preserving collapsed spaces and never crossing a line or cell.
            let mut used = 0u64;
            let mut j = 0u64;
            while j < self.runs {
                let at = start + j * STRIDE;
                let size = get(at + 16);
                if used < size >> 40 {
                    put(start + used, 32);
                    used = used + 1;
                }
                copy(start + used, at + TEXT, size & 255);
                used = used + (size & 255);
                j = j + 1;
            }
            find::row(ui, self.row, start, used, self.card + self.cell);
        } else if self.row >= self.skip
            && (self.row - self.skip + height) * STEP + self.shift <= self.rows * STEP
        {
            let line = self.row - self.skip;
            let y = TOP
                + line * STEP
                + self.shift
                + if !large && height > 1 {
                    12
                } else if self.cell != 0 {
                    9
                } else {
                    0
                };
            let x = if self.card != 0 {
                layout::text_x(self, self.extent, self.align)
            } else if self.cell != 0 {
                self.cell
            } else if self.native {
                self.margin
            } else {
                css::left(ui, self, self.align, self.extent)
            };
            let mut j = 0u64;
            while j < self.runs {
                self.paint_piece(ui, start + j * STRIDE, j, x, y, large);
                j = j + 1;
            }
        }
        self.row = self.row + height;
    }

    fn paint_piece(&self, ui: &App, at: u64, index: u64, origin: u64, y: u64, big: bool) {
        let style = get(at);
        let target = get(at + 8);
        let size = get(at + 16);
        let edges = get(at + 24);
        let n = size & 255;
        let pixels = (size >> 8) & 65535;
        let left = origin + ((size >> 24) & 65535);
        let px = (edges >> 16) & 255;
        let x = left + px;
        let width = pixels + px + ((edges >> 24) & 255);
        let radius = (edges >> 32) & 255;
        let py = (edges >> 40) & 255;
        let whole_card = self.card != 0 && edges & CARD_LINK != 0;
        let top = y - py;
        let h = 18 + py * 2;
        let text = at + TEXT;
        let fixed = style & css::PRE != 0;
        let fragment = self.runs > 1 || target != 0 || self.cell != 0 || edges != 0;
        if !whole_card && style & css::BG != 0 {
            let bg = (style >> 24) & css::RGB;
            if self.card != 0 && !fragment {
                layout::text_background(ui, self, y, style);
            } else if fragment {
                ui.panel(left, top, width, h, min(radius, min(width, h) >> 1), bg);
            } else {
                let pad = if self.margin == 30 && self.right == 30 {
                    10u64
                } else {
                    0
                };
                ui.panel(
                    self.margin - pad,
                    y - 5,
                    self.available(ui) + 2 * pad,
                    if big { 48 } else { 24 },
                    0,
                    bg,
                );
            }
        } else if self.card == 0 && style & css::BAR != 0 && index == 0 {
            ui.panel(self.margin, y - 4, 3, 22, 0, MINT);
        }
        let found = find::mark(
            ui,
            self.row,
            x,
            y,
            fixed,
            self.card + self.cell,
            text,
            n,
            size >> 40,
        );
        let ink = if found {
            0x1e332e
        } else if style & css::FG != 0 {
            style & css::RGB
        } else if target != 0 {
            MINT
        } else if self.native {
            WHITE
        } else if self.heading == 1 {
            PEACH
        } else if self.heading == 2 {
            SOFT
        } else {
            WHITE
        };
        if get(ui.d + NPAINT) >= ui.command_limit {
            return;
        }
        if big && !found {
            ui.words(HEADING, x, y + 3, ink, text, n, 0);
        } else if !found
            && ((self.native && self.heading != 0) || (!fixed && style & css::BOLD != 0))
        {
            ui.words(STRONG, x, y, ink, text, n, 0);
        } else if fixed {
            ui.text(x, y, ink, text, n);
        } else {
            ui.words(CAPTION, x, y, ink, text, n, 0);
        }
        if target != 0 {
            let row = self.row - self.skip;
            if whole_card {
                layout::card_link(self, target);
            } else if self.card == 0
                && self.cell == 0
                && py == 0
                && top == TOP + row * STEP
                && get(ui.s + ROWS + row * 8) == 0
            {
                set(ui.s + ROWS + row * 8, target | (width << 32));
                set(ui.s + ROW_X + row * 8, left);
            } else {
                layout::remember(left, top, width, h, target);
            }
        }
        if style & css::UNDER != 0 {
            ui.panel(
                x,
                y + if big && !found { 35 } else { 17 },
                pixels,
                1,
                0,
                ink,
            );
        }
    }
}
