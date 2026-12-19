//! Begrenzter Editor. Je ein exklusiver 4-KiB-Frame für Frage und Notiz.
//! Zeilen umbrechen, ohne die gespeicherten Bytes zu verändern.
use super::*;
pub struct Editor {
    pub data: u64,
    pub len: u64,
    pub pos: u64,
    limit: u64,
    columns: u64,
    pub dirty: bool,
}
impl Editor {
    pub fn new(ui: &App, limit: u64) -> Self {
        let n = min(get(ui.s), limit);
        Self {
            data: ui.d + 8192,
            len: n,
            pos: min(get(ui.s + 8), n),
            limit,
            columns: div(ui.w - 72, 12),
            dirty: get(ui.s + 16) != 0,
        }
    }
    pub fn persist(&self, ui: &App) {
        set(ui.s, self.len);
        set(ui.s + 8, self.pos);
        let dirty = if self.dirty { 1u64 } else { 0u64 };
        set(ui.s + 16, dirty);
        set(ui.d + UNSAVED, dirty);
    }
    pub fn clear(&mut self) {
        while self.len > 0 {
            self.len = self.len - 1;
            put(self.data + self.len, 0);
        }
        self.pos = 0;
        self.dirty = false;
    }
    fn get(&self, at: u64) -> u64 {
        byte(self.data + at)
    }
    pub fn edit(&mut self, key: u64) -> bool {
        if key == 140 && self.pos > 0 {
            self.pos = self.pos - 1;
            return false;
        }
        if key == 142 && self.pos < self.len {
            self.pos = self.pos + 1;
            return false;
        }
        if key == 141 || key == 143 {
            let at = self.location(self.pos);
            if key == 141 && at >= 256 {
                self.seek(at - 256);
            }
            if key == 143 {
                self.seek(at + 256);
            }
            return false;
        }
        if (key == 8 && self.pos > 0) || (key == 127 && self.pos < self.len) {
            if key == 8 {
                self.pos = self.pos - 1;
            }
            let mut j = self.pos;
            self.len = self.len - 1;
            while j < self.len {
                put(self.data + j, self.get(j + 1));
                j = j + 1;
            }
            put(self.data + self.len, 0);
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
    // Zeile in den oberen Bits, Spalte im niederwertigen Byte.
    fn next(&self, at: u64, i: u64) -> u64 {
        if self.get(i) == 10 || (at & 255) + 1 >= self.columns {
            (at & 0xffffffffffffff00) + 256
        } else {
            at + 1
        }
    }
    fn location(&self, end: u64) -> u64 {
        let mut at = 0u64;
        let mut i = 0u64;
        while i < end {
            at = self.next(at, i);
            i = i + 1;
        }
        at
    }
    fn seek(&mut self, target: u64) {
        let mut i = 0u64;
        let mut at = 0u64;
        while i < self.len {
            let next = self.next(at, i);
            if next > target {
                break;
            }
            at = next;
            i = i + 1;
        }
        self.pos = i;
    }
    fn start(&self, rows: u64) -> u64 {
        let current = self.location(self.pos) >> 8;
        if current < rows {
            0
        } else {
            current + 1 - rows
        }
    }
    pub fn click(&mut self, x: u64, y: u64, rows: u64) {
        self.seek(((self.start(rows) + div(y, 23)) << 8) + div(x + 5, 12));
    }
    pub fn paint(&self, ui: &App, x: u64, y: u64, rows: u64) {
        let first = self.start(rows);
        let mut line = 0u64;
        let mut i = 0u64;
        while line < first + rows && i <= self.len {
            let from = i;
            while i < self.len && i - from < self.columns && self.get(i) != 10 {
                i = i + 1;
            }
            let edge = i - from == self.columns;
            if line >= first {
                let py = y + 23 * (line - first);
                ui.text(x, py, WHITE, self.data + from, i - from);
                if get(ui.d + ACTIVE) != 0
                    && self.pos >= from
                    && (self.pos < i || (self.pos == i && !edge))
                {
                    ui.panel(x + (self.pos - from) * 12 - 2, py - 2, 2, 18, 0, PEACH);
                }
            }
            if !edge {
                i = i + 1;
            }
            line = line + 1;
        }
    }
}
