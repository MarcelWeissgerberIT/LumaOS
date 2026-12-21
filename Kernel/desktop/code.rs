//! Luma Code. Only the focused editor may operate on its current document.
//! Each encrypted, append-only journal reconstructs one Git main branch.
//! No path, program, network target or memory address comes from EL0.
use super::*;
use crate::{
    agent, git_bundle, lumafs as fs,
    memory::{byte, put, read, write},
    text::entry::Entry,
    vault::{clear, copy},
};

// CPU 0 scratch between the TCP receive ring and Linux MCP. Always wipe
// the private plaintext before returning to the desktop event loop.
const NAME_BUF: u64 = 0xce34_0000;
const TEMP: u64 = NAME_BUF + 64;
const PATH: u64 = TEMP + 32;
const SAVED: u64 = NAME_BUF + 4096;
const RECORDS: u64 = NAME_BUF + 8192;
const PACK: u64 = 0xce37_0000;
const WORK: u64 = 0xce3b_0000;
const HEADS: u64 = 0xce3c_0000;
const STRIDE: u64 = 4224;
const MAX: u64 = 32;
const MAGIC: u64 = 0x31544947414d554c;

fn word(p: u64) -> u64 {
    unsafe { read(p) }
}
fn set(p: u64, v: u64) {
    unsafe { write(p, v) }
}
fn get(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn ch(p: u64, v: u64) {
    unsafe { put(p, v) }
}
fn equal(a: u64, b: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(a + i) != get(b + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn number(p: u64, mut n: u64) -> u64 {
    let mut scale = 1u64;
    while div(n, scale) >= 10 {
        scale = scale * 10;
    }
    let mut i = 0u64;
    while scale > 0 {
        let d = div(n, scale);
        ch(p + i, d + 48);
        n = n - d * scale;
        scale = div(scale, 10);
        i = i + 1;
    }
    i
}
fn label(p: u64, msg: Entry) {
    if msg.len() <= 46 {
        copy(p, msg.addr(), msg.len());
    }
}
fn error(p: u64, msg: Entry) -> bool {
    clear(p, 640);
    label(p, msg);
    false
}
fn find(name: u64, len: u64) -> u64 {
    let mut i = 0u64;
    let count = fs::count(0);
    while i < count {
        let id = fs::item(0, i);
        if id != 0 && fs::name(id, TEMP, 15) == len && equal(name, TEMP, len) {
            return id;
        }
        i = i + 1;
    }
    0
}
fn stamp() -> u64 {
    let epoch = word(0xc300d058);
    let elapsed = div(crate::pulse::now(), crate::pulse::hz());
    if epoch < 946684800 || epoch > 253402300799 || elapsed >= 253402300800 - epoch {
        0
    } else {
        epoch + elapsed
    }
}
fn line_end(src: u64, n: u64, mut i: u64) -> u64 {
    while i < n && get(src + i) != 10 {
        i = i + 1;
    }
    if i < n {
        i + 1
    } else {
        n
    }
}
// Ignore matching whole lines on either side of the edit, then preview
// the deleted and added ranges. This uses bounded, linear work even for
// files consisting entirely of empty lines.
fn changes(dst: u64, old: u64, a: u64, new: u64, b: u64) {
    let mut from = 0u64;
    let mut row = 1u64;
    let mut i = 0u64;
    while i < a && i < b && get(old + i) == get(new + i) {
        if get(old + i) == 10 {
            from = i + 1;
            row = row + 1;
        }
        i = i + 1;
    }
    let mut suffix = 0u64;
    i = 0;
    while i < a - from && i < b - from && get(old + a - i - 1) == get(new + b - i - 1) {
        i = i + 1;
        if (i == a || get(old + a - i - 1) == 10) && (i == b || get(new + b - i - 1) == 10) {
            suffix = i;
        }
    }
    ch(dst, 64);
    ch(dst + 1, 64);
    ch(dst + 2, 32);
    number(dst + 3, row);
    let mut j = 1u64;
    let mut side = 0u64;
    let mut more = false;
    while side < 2 {
        let base = if side == 0 { old } else { new };
        let end = if side == 0 { a - suffix } else { b - suffix };
        let limit = if side == 0 && b - suffix > from { 5 } else { 9 };
        let mut start = from;
        while start < end && j < limit {
            let out = dst + j * 64;
            ch(out, if side == 0 { 45 } else { 43 });
            ch(out + 1, 32);
            let next = line_end(base, end, start);
            let mut k = 0u64;
            while start < next && k < 44 {
                let c = get(base + start);
                if c == 10 {
                    break;
                }
                let size = crate::utf8::decode(base + start, next - start).len;
                if k + size > 44 {
                    break;
                }
                if c < 32 || c == 127 {
                    ch(out + 2 + k, 46);
                } else {
                    copy(out + 2 + k, base + start, size);
                }
                k = k + size;
                start = start + size;
            }
            if start < next && get(base + start) != 10 {
                more = true;
            }
            start = next;
            j = j + 1;
        }
        if start < end {
            more = true;
        }
        side = side + 1;
    }
    if more {
        label(dst + j * 64, desktop::REPO_MORE);
    }
}

fn history_line(out: u64, index: u64) {
    let r = RECORDS + (index - 1) * STRIDE;
    let i = number(out, index);
    ch(out + i, 32);
    copy(out + i + 1, HEADS + (index - 1) * 40, 8);
    ch(out + i + 9, 32);
    let n = word(r + 40);
    copy(out + i + 10, r + 64, if n > 34 { 34 } else { n });
}

fn bundle(count: u64) -> u64 {
    git_bundle::build(RECORDS, count, PACK, WORK, HEADS)
}

fn export(out: u64, count: u64, size: u64) -> bool {
    let mut index = 0u64;
    while index < 42 {
        let mut n: u64;
        if index == 0 {
            copy(PATH, b"Repo" as *const _ as u64, 4);
            n = 4;
        } else {
            ch(PATH, 82);
            n = 1 + number(PATH + 1, index);
            ch(PATH + n, 45);
            n = n + 1;
        }
        n = n + number(PATH + n, count);
        copy(PATH + n, b".bundle" as *const _ as u64, 7);
        n = n + 7;
        if find(PATH, n) == 0 {
            if fs::import_file(0, PATH, n, PACK, size) == 0 {
                return error(out, desktop::REPO_WRITE);
            }
            label(out, desktop::REPO_EXPORT);
            copy(out + 64, PATH, n);
            return true;
        }
        index = index + 1;
    }
    error(out, desktop::REPO_WRITE)
}

struct Source {
    id: u64,
    name: u64,
    data: u64,
    n: u64,
    out: u64,
    d: u64,
}
impl Source {
    fn saved(&self) -> bool {
        if word(self.d + UNSAVED) != 0 {
            return false;
        }
        let size = if self.id == 0 {
            fs::load_note(SAVED, 4096)
        } else {
            fs::read_file(self.id, SAVED, 4096)
        };
        size == self.n && equal(SAVED, self.data, self.n)
    }
    fn git(&self, op: u64, arg: u64) -> bool {
        let out = self.out;
        let life = fs::generation(self.id);
        ch(PATH, 71);
        let mut n = 1 + number(PATH + 1, self.id);
        ch(PATH + n, 45);
        n = n + 1 + number(PATH + n + 1, life);
        if n > 12 {
            return error(out, desktop::REPO_LIMIT);
        }
        copy(PATH + n, b".lg" as *const _ as u64, 3);
        n = n + 3;
        let log = find(PATH, n);
        let len = if log == 0 { 0 } else { fs::size(log) };
        let count = div(len, STRIDE);
        if log != 0
            && (log == self.id
                || count == 0
                || count > MAX
                || len != count * STRIDE
                || fs::read_at(log, RECORDS, len, 0) != len)
        {
            return error(out, desktop::REPO_ERROR);
        }
        let mut i = 0u64;
        while i < count {
            let at = RECORDS + i * STRIDE;
            if word(at) != (MAGIC ^ self.id) || word(at + 8) != life {
                return error(out, desktop::REPO_ERROR);
            }
            i = i + 1;
        }
        let size = if count == 0 { 0 } else { bundle(count) };
        if count != 0 && size == 0 {
            return error(out, desktop::REPO_ERROR);
        }
        let head = if count == 0 {
            RECORDS
        } else {
            RECORDS + len - STRIDE
        };
        let old = if count == 0 { 0 } else { word(head + 24) };
        let same = count != 0
            && self.n == old
            && word(head + 16) == self.name
            && equal(head + 48, NAME_BUF, self.name)
            && equal(head + 128, self.data, self.n);
        if op == GIT_STATUS {
            label(
                out,
                if count == 0 {
                    desktop::REPO_NEW
                } else if same {
                    desktop::REPO_CLEAN
                } else {
                    desktop::REPO_CHANGED
                },
            );
            copy(out + 64, b"main / " as *const _ as u64, 7);
            copy(out + 71, NAME_BUF, self.name);
            if count != 0 {
                history_line(out + 128, count);
            }
            return true;
        }
        if op == GIT_DIFF {
            if same {
                label(out, desktop::REPO_CLEAN);
            } else if count > 0 && self.n == old && equal(head + 128, self.data, self.n) {
                copy(out, head + 48, word(head + 16));
                copy(out + 64, NAME_BUF, self.name);
            } else {
                changes(out, head + 128, old, self.data, self.n);
            }
            return true;
        }
        if op == GIT_COMMIT {
            if same {
                return error(out, desktop::REPO_CLEAN);
            }
            if !self.saved() {
                return error(out, desktop::REPO_SAVE);
            }
            if count >= MAX {
                return error(out, desktop::REPO_LIMIT);
            }
            let msg = self.d + 512;
            let mut m = 0u64;
            let mut content = false;
            while m < 64 && get(msg + m) >= 32 && get(msg + m) < 127 {
                if get(msg + m) != 32 {
                    content = true;
                }
                m = m + 1;
            }
            if !content || get(msg + m) != 0 {
                return error(out, desktop::CODE_REQUIRED);
            }
            let r = RECORDS + len;
            clear(r, STRIDE);
            set(r, MAGIC ^ self.id);
            set(r + 8, life);
            set(r + 16, self.name);
            set(r + 24, self.n);
            set(r + 32, stamp());
            set(r + 40, m);
            copy(r + 48, NAME_BUF, self.name);
            copy(r + 64, msg, m);
            copy(r + 128, self.data, self.n);
            if bundle(count + 1) == 0 {
                return error(out, desktop::REPO_PATH);
            }
            let ok = if log == 0 {
                fs::import_file(0, PATH, n, r, STRIDE) != 0
            } else {
                fs::write_at(log, r, STRIDE, len)
            };
            if !ok {
                return error(out, desktop::REPO_WRITE);
            }
            label(out, desktop::REPO_COMMIT);
            history_line(out + 64, count + 1);
            return true;
        }
        if count == 0 || arg > count {
            return error(out, desktop::REPO_NEW);
        }
        if op == GIT_LOG {
            let mut rev = if arg == 0 { count } else { arg };
            let mut line = 0u64;
            while rev > 0 && line < 10 {
                history_line(out + line * 64, rev);
                rev = rev - 1;
                line = line + 1;
            }
            return true;
        }
        if op == GIT_EXPORT {
            return export(out, count, size);
        }
        if op == GIT_RESTORE && arg > 0 {
            if !self.saved() {
                return error(out, desktop::REPO_SAVE);
            }
            let r = RECORDS + (arg - 1) * STRIDE;
            clear(self.data, 4096);
            copy(self.data, r + 128, word(r + 24));
            set(self.d + 504, word(r + 24));
            label(out, desktop::CODE_RESTORED);
            return true;
        }
        error(out, desktop::REPO_ERROR)
    }
}

impl Desktop {
    pub(super) fn code_request(
        &mut self,
        op: u64,
        arg: u64,
        n: u64,
        frames: &mut Frames,
        kernel: u64,
    ) -> bool {
        let out = self.notes.proc.page(4);
        clear(out, 640);
        if !fs::encrypted() {
            return error(out, desktop::REPO_STORAGE);
        }
        let id = self.document;
        let name = if id == 0 {
            let note = fs::built_in_note();
            copy(NAME_BUF, note.name, note.len);
            note.len
        } else {
            fs::name(id, NAME_BUF, 15)
        };
        if name == 0 || name > 15 || (id != 0 && fs::is_dir(id)) {
            return error(out, desktop::REPO_ERROR);
        }
        let doc = Source {
            id,
            name,
            data: self.notes.proc.page(2),
            n,
            out,
            d: self.notes.proc.page(0),
        };
        let ok = if op == CODE_RUN {
            if !doc.saved() {
                error(out, desktop::REPO_SAVE)
            } else if id == 0
                || fs::parent(id) != 0
                || name < 4
                || get(NAME_BUF + name - 3) != 46
                || (get(NAME_BUF + name - 2) | 32) != 109
                || (get(NAME_BUF + name - 1) | 32) != 100
            {
                error(out, desktop::REPO_RUN)
            } else {
                let err = WORK;
                let loaded = agent::script_reload(frames, kernel, id, PACK, err);
                if !loaded || self.present_script(id, PACK, err, frames, kernel) != 0 {
                    label(out, desktop::REPO_RUN);
                    let mut i = 0u64;
                    while i < 46 && get(err + i) != 0 && get(err + i) != 10 {
                        i = i + 1;
                    }
                    copy(out + 64, err, i);
                    false
                } else {
                    label(out, desktop::REPO_START);
                    true
                }
            }
        } else {
            doc.git(op, arg)
        };
        clear(NAME_BUF, HEADS + 4096 - NAME_BUF);
        ok
    }
}
