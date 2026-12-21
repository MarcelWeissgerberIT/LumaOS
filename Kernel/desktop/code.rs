//! Luma Code. Only the focused editor may operate on its current document.
//! Each encrypted, append-only journal reconstructs one Git main branch.
//! EL0 supplies a leaf name or file selection. EL1 resolves it within
//! the active project and never accepts a path or memory address.
use super::*;
use crate::{
    agent, git_bundle, lumafs as fs,
    memory::{byte, put, read, write},
    project,
    text::entry::Entry,
    vault::{clear, copy},
};

// CPU 0 scratch between the TCP receive ring and Linux MCP. Always wipe
// the private plaintext before returning to the desktop event loop.
const NAME_BUF: u64 = 0xce34_0000;
const TEMP: u64 = NAME_BUF + 64;
const PATH: u64 = TEMP + 32;
const SAVED: u64 = NAME_BUF + 4096;
// Git workspace between the end of MCP (0xce421000) and LumaDB.
// Each half is 1152 KiB. Up to 32 complete trees and one imported
// baseline fit, even with 8 full files per snapshot.
const RECORDS: u64 = 0xce44_0000;
const PACK: u64 = 0xce56_0000;
const PACK_END: u64 = 0xce68_0000;
const EXEC: u64 = 0xce37_0000;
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
    let r = revision(index);
    let i = number(out, index);
    ch(out + i, 32);
    copy(out + i + 1, HEADS + (index - 1) * 40, 8);
    ch(out + i + 9, 32);
    let n = word(r + 40);
    copy(out + i + 10, r + 64, if n > 34 { 34 } else { n });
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
    fn git(&self, op: u64, arg: u64, folder: u64) -> bool {
        let out = self.out;
        let width = snapshot(self, folder);
        if width == 0 {
            return error(out, desktop::IDE_PROJECT_FULL);
        }
        let mut current = SNAPSHOT;
        while word(current + 8) != self.id {
            current = current + STRIDE;
        }
        let grouped = folder != 0;
        let life = fs::generation(self.id);
        let mut n;
        if grouped {
            n = project::journal(PATH, folder);
        } else {
            ch(PATH, 71);
            n = 1 + number(PATH + 1, self.id);
            ch(PATH + n, 45);
            n = n + 1 + number(PATH + n + 1, life);
            if n > 12 {
                return error(out, desktop::REPO_LIMIT);
            }
            copy(PATH + n, b".lg" as *const _ as u64, 3);
            n = n + 3;
        }
        let log = find(PATH, n);
        let len = if log == 0 { 0 } else { fs::size(log) };
        if (grouped && len < 64)
            || (log != 0
                && (log == self.id
                    || len == 0
                    || len > 64 + (MAX * 8 + 8) * STRIDE
                    || fs::read_at(log, RECORDS, len, 0) != len))
        {
            return error(out, desktop::REPO_ERROR);
        }
        let mut start = RECORDS;
        let mut parent = 0u64;
        let mut head = 0u64;
        let mut previous = 0u64;
        if grouped {
            if !project::header(RECORDS, folder) {
                return error(out, desktop::REPO_ERROR);
            }
            start = start + 64;
            previous = word(RECORDS + 24);
            if previous != 0 {
                parent = RECORDS + 32;
                head = start;
                start = start + previous * STRIDE;
                if start > RECORDS + len {
                    return error(out, desktop::REPO_ERROR);
                }
                let mut i = 0u64;
                while i < previous {
                    let r = head + i * STRIDE;
                    if word(r + 16) > 15
                        || word(r + 24) > 4096
                        || !project::leaf(r + 48, word(r + 16))
                    {
                        return error(out, desktop::REPO_ERROR);
                    }
                    i = i + 1;
                }
            }
        }
        let end = RECORDS + len;
        let slots = div(end - start, STRIDE);
        if slots > MAX * 8 || start + slots * STRIDE != end {
            return error(out, desktop::REPO_ERROR);
        }
        let mut count = 0u64;
        let mut r = start;
        while r < end {
            head = r;
            previous = if grouped { word(r) } else { 1u64 };
            if count >= MAX
                || previous == 0
                || previous > 8
                || (!grouped && (word(r) != (MAGIC ^ self.id) || word(r + 8) != life))
            {
                return error(out, desktop::REPO_ERROR);
            }
            set(INDEX + count * 8, r);
            count = count + 1;
            r = r + previous * STRIDE;
        }
        if r != end {
            return error(out, desktop::REPO_ERROR);
        }
        let size = if slots == 0 {
            0
        } else if grouped {
            git_bundle::build_project(start, slots, PACK, WORK, HEADS, parent, true)
        } else {
            git_bundle::build(start, slots, PACK, WORK, HEADS)
        };
        if slots != 0 && size == 0 {
            return error(out, desktop::REPO_ERROR);
        }
        let mut same = width == previous;
        let mut i = 0u64;
        while i < width {
            let item = SNAPSHOT + i * STRIDE;
            if !matches(member(head, previous, item), item) {
                same = false;
            }
            i = i + 1;
        }
        let old = member(head, previous, current);
        if op == GIT_STATUS {
            label(
                out,
                if head == 0 {
                    desktop::REPO_NEW
                } else if same {
                    desktop::REPO_CLEAN
                } else {
                    desktop::REPO_CHANGED
                },
            );
            copy(out + 64, b"main / " as *const _ as u64, 7);
            if grouped {
                fs::name(folder, out + 71, 15);
            } else {
                copy(out + 71, NAME_BUF, self.name);
            }
            if count != 0 {
                history_line(out + 128, count);
            }
            if grouped {
                i = 0;
                let mut row = if count == 0 { 2u64 } else { 3u64 };
                while i < width && row < 10 {
                    let f = SNAPSHOT + i * STRIDE;
                    let old = member(head, previous, f);
                    if !matches(old, f) {
                        let p = out + row * 64;
                        ch(p, if old == 0 { 65 } else { 77 });
                        ch(p + 1, 32);
                        copy(p + 2, f + 48, word(f + 16));
                        row = row + 1;
                    }
                    i = i + 1;
                }
                i = 0;
                while i < previous && row < 10 {
                    let f = head + i * STRIDE;
                    if member(SNAPSHOT, width, f) == 0 {
                        let p = out + row * 64;
                        ch(p, 68);
                        ch(p + 1, 32);
                        copy(p + 2, f + 48, word(f + 16));
                        row = row + 1;
                    }
                    i = i + 1;
                }
            }
            return true;
        }
        if op == GIT_DIFF {
            if matches(old, current) {
                label(out, desktop::REPO_CLEAN);
            } else if !grouped && head != 0 && matches(head, current) {
                copy(out, head + 48, word(head + 16));
                copy(out + 64, NAME_BUF, self.name);
            } else {
                changes(
                    out,
                    if old == 0 { SAVED } else { old + 128 },
                    if old == 0 { 0 } else { word(old + 24) },
                    self.data,
                    self.n,
                );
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
            let time = stamp();
            set(INDEX + count * 8, end);
            copy(end, SNAPSHOT, width * STRIDE);
            i = 0;
            while i < width {
                let r = end + i * STRIDE;
                if !grouped {
                    set(r, MAGIC ^ self.id);
                }
                set(r + 8, life);
                set(r + 32, time);
                set(r + 40, m);
                copy(r + 64, msg, m);
                i = i + 1;
            }
            if git_bundle::build_project(start, slots + width, PACK, WORK, HEADS, parent, grouped)
                == 0
            {
                return error(out, desktop::REPO_PATH);
            }
            let ok = if log == 0 {
                fs::import_file(0, PATH, n, end, STRIDE) != 0
            } else {
                fs::write_at(log, end, width * STRIDE, len)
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
            let r = revision(arg);
            let f = if grouped {
                member(r, word(r), current)
            } else {
                r
            };
            if f == 0 {
                return error(out, desktop::REPO_PATH);
            }
            clear(self.data, 4096);
            copy(self.data, f + 128, word(f + 24));
            set(self.d + 504, word(f + 24));
            label(out, desktop::CODE_RESTORED);
            return true;
        }
        error(out, desktop::REPO_ERROR)
    }
}

// A snapshot starts at one of at most 32 stored revisions. The
// preview uses the live draft only for the selected file. Commits require
// a byte-for-byte match to disk and include all saved project members.
const SNAPSHOT: u64 = HEADS + 4096;
const INDEX: u64 = HEADS + 2048;
const END: u64 = SNAPSHOT + 8 * STRIDE;

fn folder_of(id: u64) -> u64 {
    let dir = fs::parent(id);
    if dir == 0 {
        return 0;
    }
    let n = project::journal(PATH, dir);
    if n == 0 || find(PATH, n) == 0 {
        0
    } else {
        dir
    }
}
fn revision(rev: u64) -> u64 {
    word(INDEX + (rev - 1) * 8)
}
fn member(start: u64, width: u64, r: u64) -> u64 {
    let mut i = 0u64;
    while i < width {
        let f = start + i * STRIDE;
        let m = word(f + 16);
        if m == word(r + 16) && equal(f + 48, r + 48, m) {
            return f;
        }
        i = i + 1;
    }
    0
}
fn matches(a: u64, b: u64) -> bool {
    a != 0 && word(a + 24) == word(b + 24) && equal(a + 128, b + 128, word(b + 24))
}
fn snapshot(doc: &Source, folder: u64) -> u64 {
    let width = if folder == 0 { 1u64 } else { fs::count(folder) };
    if width == 0 || width > CODE_FILE_LIMIT {
        return 0;
    }
    let mut selected = false;
    let mut i = 0u64;
    while i < width {
        let id = if folder == 0 {
            doc.id
        } else {
            fs::item(folder, i)
        };
        let mut r = SNAPSHOT + i * STRIDE;
        clear(r, STRIDE);
        let len;
        let n;
        if id == doc.id {
            selected = true;
            len = doc.name;
            n = doc.n;
            copy(r + 48, NAME_BUF, len);
            copy(r + 128, doc.data, n);
        } else {
            if id == 0 || fs::is_dir(id) {
                return 0;
            }
            len = fs::name(id, r + 48, 15);
            n = fs::read_file(id, r + 128, 4096);
        }
        if n > 4096
            || len == 0
            || (folder != 0 && (!project::leaf(r + 48, len) || !project::text(r + 128, n)))
        {
            return 0;
        }
        set(r, width);
        set(r + 8, id);
        set(r + 16, len);
        set(r + 24, n);
        while r > SNAPSHOT && git_bundle::ordered(r, r - STRIDE) {
            copy(WORK, r, STRIDE);
            copy(r, r - STRIDE, STRIDE);
            copy(r - STRIDE, WORK, STRIDE);
            r = r - STRIDE;
        }
        i = i + 1;
    }
    if selected {
        width
    } else {
        0
    }
}
fn rust(doc: &Source, folder: u64) -> bool {
    let count = snapshot(doc, folder);
    if count == 0 {
        return error(doc.out, desktop::IDE_PROJECT_FULL);
    }
    let mut i = 0u64;
    let mut selected = 0u64;
    while i < count {
        let r = SNAPSHOT + i * STRIDE;
        if word(r + 8) == doc.id {
            selected = i;
        }
        let len = word(r + 16);
        set(r + 16, word(r + 24));
        copy(r + 32, r + 48, len);
        i = i + 1;
    }
    let status = crate::rust_compiler::run(SNAPSHOT, count, selected, EXEC, doc.out);
    let mut row = 0u64;
    while row < 10 && get(doc.out + row * 64) == 0 {
        row = row + 1;
    }
    if status == 0 && row == 10 {
        label(doc.out, desktop::IDE_RUN_OK);
    }
    status == 0
}
impl Desktop {
    pub(super) fn prepare_project(&self) {
        let d = self.notes.proc.page(0);
        clear(d + CODE_FOLDER, 16);
        if self.document != 0 && fs::encrypted() {
            let folder = folder_of(self.document);
            if folder != 0 {
                fs::name(folder, d + CODE_FOLDER, 15);
            }
            clear(PATH, 32);
            clear(TEMP, 16);
        }
    }
    fn project_request(&mut self, doc: &Source, folder: u64, op: u64, arg: u64) -> bool {
        let d = doc.d;
        let out = doc.out;
        let mut id = 0u64;
        if op == CODE_PROJECT_LIST {
            self.prepare_project();
            clear(d + CODE_FILE_COUNT, 16 + CODE_FILE_LIMIT * CODE_FILE_STRIDE);
            if folder == 0 {
                return true;
            }
            let width = snapshot(doc, folder);
            if width == 0 {
                return error(out, desktop::IDE_PROJECT_FULL);
            }
            let mut i = 0u64;
            while i < width {
                let r = SNAPSHOT + i * STRIDE;
                let dst = d + CODE_FILES + i * CODE_FILE_STRIDE;
                copy(dst, r + 48, word(r + 16));
                set(dst + 16, word(r + 8));
                i = i + 1;
            }
            set(d + CODE_FILE_COUNT, width);
            return true;
        }
        if !doc.saved() {
            return error(out, desktop::REPO_SAVE);
        }
        let input = d + CODE_INPUT_NAME;
        if op == CODE_PROJECT_NEW {
            id = project::import(input, project::name_len(input), 0, 0);
        } else if folder != 0 {
            let width = snapshot(doc, folder);
            if width == 0 || (op == CODE_FILE_NEW && width >= CODE_FILE_LIMIT) {
                return error(out, desktop::IDE_PROJECT_FULL);
            }
            if op == CODE_FILE_OPEN {
                let mut i = 0u64;
                while i < width {
                    if word(SNAPSHOT + i * STRIDE + 8) == arg {
                        id = arg;
                    }
                    i = i + 1;
                }
            } else if op == CODE_FILE_NEW {
                let n = project::name_len(input);
                if n != 0 {
                    id = fs::create(folder, input, n, false);
                }
            }
        }
        if id == 0 || !self.load(id) {
            return error(out, desktop::IDE_PROJECT_ERROR);
        }
        true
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
        let folder = folder_of(id);
        let ok = if op >= CODE_PROJECT_LIST {
            self.project_request(&doc, folder, op, arg)
        } else if op == CODE_RUN {
            if !doc.saved() {
                error(out, desktop::REPO_SAVE)
            } else if name >= 4
                && get(NAME_BUF + name - 3) == 46
                && get(NAME_BUF + name - 2) == 114
                && get(NAME_BUF + name - 1) == 115
            {
                rust(&doc, folder)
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
                let loaded = agent::script_reload(frames, kernel, id, EXEC, err);
                if !loaded || self.present_script(id, EXEC, err, frames, kernel) != 0 {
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
            let done = doc.git(op, arg, folder);
            clear(RECORDS, PACK_END - RECORDS);
            done
        };
        clear(NAME_BUF, END - NAME_BUF);
        ok
    }
}
