//! Bounded editor. The prompt and the note each own one 4 KiB frame.
//! Wrap lines without modifying the stored bytes.
use super::*;
// end marks the end of visible text, next starts the next line.
// Both point to the same byte when splitting a long word.
struct Line {
    end: u64,
    next: u64,
}
pub struct Editor {
    pub data: u64,
    pub len: u64,
    pub pos: u64,
    limit: u64,
    width: u64,
    goal: u64,
    edge: bool,
    scroll: u64,
    pub dirty: bool,
}
impl Editor {
    pub fn new(ui: &App, limit: u64) -> Self {
        let n = min(get(ui.s), limit);
        let view = if ui.ev == LOAD { 0 } else { get(ui.s + 24) };
        Self {
            data: ui.d + 8192,
            len: n,
            pos: min(get(ui.s + 8), n),
            limit,
            width: ui.w - 72,
            goal: view & 0xffff,
            edge: view & 0x10000 != 0,
            scroll: view >> 32,
            dirty: get(ui.s + 16) != 0,
        }
    }
    pub fn persist(&self, ui: &App) {
        set(ui.s, self.len);
        set(ui.s + 8, self.pos);
        let dirty = if self.dirty { 1u64 } else { 0u64 };
        set(ui.s + 16, dirty);
        set(ui.d + UNSAVED, dirty);
        if ui.ev != DRAW {
            self.save_view(ui, self.scroll);
        }
    }
    fn save_view(&self, ui: &App, first: u64) {
        let edge = if self.edge { 0x10000 } else { 0 };
        set(ui.s + 24, (first << 32) | edge | self.goal);
    }
    pub fn clear(&mut self) {
        while self.len > 0 {
            self.len = self.len - 1;
            put(self.data + self.len, 0);
        }
        self.pos = 0;
        self.goal = 0;
        self.scroll = 0;
        self.edge = false;
        self.dirty = false;
    }
    fn get(&self, at: u64) -> u64 {
        byte(self.data + at)
    }
    pub fn edit(&mut self, key: u64) -> bool {
        if key == 141 || key == 143 {
            let at = self.location();
            let row = at >> 16;
            // Keep the target column across blank and short lines.
            if self.goal == 0 {
                self.goal = (at & 65535) + 1;
            }
            if key == 141 && row > 0 {
                self.seek(row - 1, self.goal - 1);
            }
            if key == 143 {
                self.seek(row + 1, self.goal - 1);
            }
            return false;
        }
        self.goal = 0;
        self.edge = false;
        if key == 140 && self.pos > 0 {
            self.pos = utf8::previous(self.data, self.pos);
            return false;
        }
        if key == 142 && self.pos < self.len {
            self.pos = self.pos + utf8::decode(self.data + self.pos, self.len - self.pos).len;
            return false;
        }
        if (key == 8 && self.pos > 0) || (key == 127 && self.pos < self.len) {
            if key == 8 {
                self.pos = utf8::previous(self.data, self.pos);
            }
            let mut j = self.pos;
            let size = utf8::decode(self.data + j, self.len - j).len;
            self.len = self.len - size;
            while j < self.len {
                put(self.data + j, self.get(j + size));
                j = j + 1;
            }
            while j < self.len + size {
                put(self.data + j, 0);
                j = j + 1;
            }
        } else if (key == 13 || (key >= 32 && key < 127)) && self.len < self.limit {
            let mut j = self.len;
            while j > self.pos {
                put(self.data + j, self.get(j - 1));
                j = j - 1;
            }
            put(self.data + self.pos, if key == 13 { 10 } else { key });
            self.len = self.len + 1;
            self.pos = self.pos + 1;
        } else {
            return false;
        }
        self.dirty = true;
        true
    }
    fn span(&self, from: u64, end: u64) -> u64 {
        let mut i = from;
        let mut pixels = 0u64;
        while i < end {
            let ch = utf8::decode(self.data + i, end - i);
            pixels = pixels + widths::advance(ch.code);
            i = i + ch.len;
        }
        pixels
    }
    // Drawing, clicks and arrow keys use the same line breaks.
    fn line(&self, from: u64) -> Line {
        let mut i = from;
        let mut pixels = 0u64;
        let mut gap = from;
        while i < self.len {
            let ch = utf8::decode(self.data + i, self.len - i);
            let c = ch.code;
            if c == 10 {
                break;
            }
            if c == 32 {
                gap = i;
            }
            pixels = pixels + widths::advance(c);
            if pixels > self.width && i > from {
                if gap > from {
                    return Line {
                        end: gap,
                        next: gap + 1,
                    };
                }
                return Line { end: i, next: i };
            }
            i = i + ch.len;
        }
        Line {
            end: i,
            next: i + 1,
        }
    }
    // Row and pixel position each use 16 bits. Clicking past the last
    // character on a wrapped line keeps the caret on that line.
    fn location(&self) -> u64 {
        let mut row = 0u64;
        let mut from = 0u64;
        loop {
            let line = self.line(from);
            if self.pos < line.next || (self.edge && self.pos == line.end) {
                return (row << 16) | self.span(from, self.pos);
            }
            row = row + 1;
            from = line.next;
        }
    }
    fn seek(&mut self, target: u64, x: u64) {
        let mut from = 0u64;
        let mut row = 0u64;
        while from <= self.len {
            let line = self.line(from);
            if row == target {
                let mut i = from;
                let mut px = 0u64;
                while i < line.end {
                    let ch = utf8::decode(self.data + i, line.end - i);
                    let step = widths::advance(ch.code);
                    if 2 * x < 2 * px + step {
                        break;
                    }
                    px = px + step;
                    i = i + ch.len;
                }
                self.pos = i;
                self.edge = i == line.next;
                return;
            }
            from = line.next;
            row = row + 1;
        }
        self.pos = self.len;
        self.edge = false;
    }
    fn start(&self, current: u64, rows: u64) -> u64 {
        if current < self.scroll {
            current
        } else if current >= self.scroll + rows {
            current + 1 - rows
        } else {
            self.scroll
        }
    }
    pub fn click(&mut self, x: u64, y: u64, rows: u64) {
        let first = self.start(self.location() >> 16, rows);
        self.goal = 0;
        self.seek(first + div(y, 23), x);
    }
    pub fn paint(&self, ui: &App, x: u64, y: u64, rows: u64) {
        self.render(ui, x, y, rows, false);
    }
    pub fn code_width(&mut self, ui: &App) {
        self.width = ui.w - 126;
    }
    pub fn paint_code(&self, ui: &App, rows: u64) {
        // Report logical Unicode positions independently of soft wrapping.
        let mut i = 0u64;
        let mut line = 1u64;
        let mut column = 1u64;
        while i < self.pos {
            if self.get(i) == 10 {
                line = line + 1;
                column = 1;
            } else {
                column = column + 1;
            }
            i = i + utf8::decode(self.data + i, self.len - i).len;
        }
        ui.small(ui.w - 238, 112, SOFT, desktop::CODE_LINE.addr());
        ui.num(ui.w - 190, 111, WHITE, line);
        ui.small(ui.w - 142, 112, SOFT, desktop::CODE_COL.addr());
        ui.num(ui.w - 85, 111, WHITE, column);
        self.render(ui, 90, 146, rows, true);
    }

    // Reserve room for all visible text, the active line and the footer
    // before allocating additional color spans. A full UTF-8 command
    // consumes at least TEXT_BYTES - 3 bytes unless it ends its line.
    fn highlights(&self, ui: &App, first: u64, rows: u64) -> u64 {
        let mut commands = get(ui.d + NPAINT) + 6;
        let mut row = 0u64;
        let mut from = 0u64;
        while row < first + rows && from <= self.len {
            let line = self.line(from);
            if row >= first {
                commands = commands + 1 + div(line.end - from + TEXT_BYTES - 4, TEXT_BYTES - 3);
            }
            from = line.next;
            row = row + 1;
        }
        MAX_CMDS - min(MAX_CMDS, commands)
    }

    fn render(&self, ui: &App, x: u64, y: u64, rows: u64, code: bool) {
        let at = self.location();
        let current = at >> 16;
        let first = self.start(current, rows);
        self.save_view(ui, first);
        let mut row = 0u64;
        let mut from = 0u64;
        let mut number = 1u64;
        let mut numbered = true;
        let rust = code && code::rust(ui);
        let mut extra = if code {
            self.highlights(ui, first, rows)
        } else {
            0
        };
        while row < first + rows && from <= self.len {
            let line = self.line(from);
            let newline = line.end < self.len && self.get(line.end) == 10;
            if row >= first {
                let py = y + 23 * (row - first);
                let mut px = x;
                if code {
                    if row == current {
                        ui.panel(83, py - 4, ui.w - 113, 22, 6, 0xe7f6f1);
                    }
                    if numbered {
                        let p = ui.s + 112;
                        let n = script_window::number(p, number);
                        ui.words(
                            SMALL,
                            67 - 8 * n,
                            py + 1,
                            if row == current { MINT } else { SOFT },
                            p,
                            n,
                            0,
                        );
                        let lead = if rust {
                            0
                        } else {
                            code::keyword(self.data + from, line.end - from)
                        };
                        if lead != 0 && extra != 0 {
                            extra = extra - 1;
                            ui.words(CAPTION, px, py, 0x6844a0, self.data + from, lead, 0);
                            px = px + self.span(from, from + lead);
                            from = from + lead;
                        }
                    }
                }
                let base_color = if code && !rust && from < line.end && self.get(from) == 35 {
                    MINT
                } else {
                    WHITE
                };
                // A long line may require multiple drawing commands.
                while from < line.end {
                    let mut n = utf8::prefix(self.data + from, line.end - from, TEXT_BYTES);
                    let mut color = base_color;
                    if rust && extra != 0 {
                        let token = code::token(self.data + from, n);
                        color = token.color;
                        if token.len < n {
                            n = token.len;
                            extra = extra - 1;
                        }
                    }
                    ui.words(CAPTION, px, py, color, self.data + from, n, 0);
                    if from + n < line.end {
                        px = px + self.span(from, from + n);
                    }
                    from = from + n;
                }
                if row == current && get(ui.d + ACTIVE) != 0 {
                    ui.panel(x + (at & 65535) - 1, py - 2, 2, 17, 0, PEACH);
                }
            }
            numbered = newline;
            if newline {
                number = number + 1;
            }
            from = line.next;
            row = row + 1;
        }
    }
}
