//! Begrenzter Editor. Je ein exklusiver 4-KiB-Frame für Frage und Notiz.
//! Zeilen umbrechen, ohne die gespeicherten Bytes zu verändern.
use crate::memory::byte;
use crate::memory::put;
use crate::paint::*;
pub struct Editor {
    pub data: u64,
    pub len: u64,
    pub pos: u64,
    limit: u64,
    pub dirty: bool,
}
impl Editor {
    pub fn new(data: u64, len: u64, limit: u64) -> Self {
        Self {
            data,
            len,
            pos: len,
            limit,
            dirty: false,
        }
    }
    pub fn clear(&mut self) {
        while self.len > 0 {
            self.len = self.len - 1;
            unsafe {
                put(self.data + self.len, 0);
            }
        }
        self.pos = 0;
        self.dirty = false;
    }
    fn get(&self, at: u64) -> u64 {
        unsafe { byte(self.data + at) }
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
                unsafe {
                    put(self.data + j, self.get(j + 1));
                }
                j = j + 1;
            }
            unsafe {
                put(self.data + self.len, 0);
            }
        } else if (key == 13 || (key >= 32 && key < 127)) && self.len < self.limit {
            let mut j = self.len;
            while j > self.pos {
                unsafe {
                    put(self.data + j, self.get(j - 1));
                }
                j = j - 1;
            }
            unsafe {
                put(self.data + self.pos, if key == 13 { 10 } else { key });
            }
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
        if self.get(i) == 10 || (at & 255) == 40 {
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
    pub fn paint(&self, x: u64, y: u64, rows: u64, focused: bool) {
        let first = self.start(rows);
        let mut at = 0u64;
        let mut i = 0u64;
        while i <= self.len && at >> 8 < first + rows {
            let row = at >> 8;
            if row >= first {
                let px = x + (at & 255) * 12;
                let py = y + (row - first) * 23;
                if i < self.len && self.get(i) != 10 {
                    letter(px, py, self.get(i), WHITE, 2);
                }
                if i == self.pos && focused {
                    rect(px - 2, py - 2, 2, 18, PEACH);
                }
            }
            if i == self.len {
                break;
            }
            at = self.next(at, i);
            i = i + 1;
        }
    }
}
