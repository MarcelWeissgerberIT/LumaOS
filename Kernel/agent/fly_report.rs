//! A project review is an editable local note. The Web view renders only
//! that note and fixed tags, so it can be checked again after a locale switch.
use super::*;
use crate::utf8;

const PAGE_BYTES: u64 = 4096;
const MAX_INPUTS: u64 = 12;
pub(super) const MAX_TASKS: u64 = 6;
const TASK_BYTES: u64 = 84;

// Keep overflow sticky. Never publish a partial note or an incomplete tag.
struct Document {
    p: u64,
    n: u64,
}
impl Document {
    fn push(&mut self, c: u64) {
        if self.n < PAGE_BYTES {
            set(self.p + self.n, c);
        }
        self.n = self.n + 1;
    }
    fn bytes(&mut self, p: u64, n: u64) {
        if self.n + n <= PAGE_BYTES {
            copy(self.p + self.n, p, n);
        }
        self.n = self.n + n;
    }
    fn label(&mut self, p: u64) {
        let mut n = 0u64;
        while get(p + n) != 0 {
            n = n + 1;
        }
        self.bytes(p, n);
    }
    fn number(&mut self, n: u64) {
        let q = div(n, 10);
        if q > 0 {
            self.number(q);
        }
        self.push(48 + n - q * 10);
    }
    fn filename(&mut self, id: u64) -> bool {
        if self.n + 15 > PAGE_BYTES {
            return false;
        }
        let len = fs::name(id, self.p + self.n, 15);
        self.n = self.n + len;
        len > 0
    }

    // Only text nodes receive data. No user-provided attributes, links or CSS.
    fn escaped(&mut self, p: u64, n: u64) {
        let mut i = 0u64;
        while i < n {
            match get(p + i) {
                38 => add!(self, b"&amp;\0"),
                60 => add!(self, b"&lt;\0"),
                62 => add!(self, b"&gt;\0"),
                34 => add!(self, b"&quot;\0"),
                39 => add!(self, b"&#39;\0"),
                c => self.push(c),
            }
            i = i + 1;
        }
    }
}

fn txt(p: u64, n: u64) -> bool {
    n >= 4 && same(p + n - 4, b".txt" as *const _ as u64, 4)
}
fn generated(p: u64, n: u64) -> bool {
    if !((n == 11 && txt(p, n)) || (n == 12 && same(p + 7, b".html" as *const _ as u64, 5)))
        || !same(p, names::FLY_TEMPLATE as *const _ as u64, 4)
    {
        return false;
    }
    let seq = Span { p: p + 4, n: 3 };
    seq.number() > 0
}
fn blank(c: u64) -> bool {
    c == 32 || c == 9
}
fn skip(mut p: u64, end: u64) -> u64 {
    while p < end && blank(get(p)) {
        p = p + 1;
    }
    p
}
// Accept explicit, unchecked items only. Free text and checked boxes stay out.
fn task_text(start: u64, end: u64) -> u64 {
    let mut p = skip(start, end);
    if p + 1 < end && (get(p) == 45 || get(p) == 42) && blank(get(p + 1)) {
        p = skip(p + 2, end);
    }
    if p + 5 <= end && same(p, b"todo:" as *const _ as u64, 5) {
        skip(p + 5, end)
    } else if p + 3 < end && same(p, b"[ ]" as *const _ as u64, 3) && blank(get(p + 3)) {
        skip(p + 4, end)
    } else {
        end
    }
}
fn text(p: u64, n: u64, multiline: bool) -> bool {
    let mut i = 0u64;
    while i < n {
        let ch = utf8::decode(p + i, n - i);
        let c = ch.code;
        if (ch.len == 1 && get(p + i) >= 128)
            || (!utf8::printable(c) && !(multiline && (c == 9 || c == 10 || c == 13)))
            || c == 0x061c
            || (c >= 0x200b && c <= 0x200f)
            || c == 0x2028
            || c == 0x2029
        {
            return false;
        }
        i = i + ch.len;
    }
    true
}

struct Work {
    scanned: u64,
    tasks: u64,
    limited: bool,
}
impl Work {
    fn scan(&mut self, id: u64, tmp: u64, note: &mut Document) -> bool {
        if self.scanned == MAX_INPUTS || self.tasks == MAX_TASKS {
            self.limited = true;
            return true;
        }
        self.scanned = self.scanned + 1;
        let size = fs::size(id);
        let mut n = if size > PAGE_BYTES { PAGE_BYTES } else { size };
        if fs::read_at(id, tmp, n, 0) != n {
            return false;
        }
        if n < size {
            // Drop the unfinished last line, including any split UTF-8 scalar.
            self.limited = true;
            while n > 0 && get(tmp + n - 1) != 10 && get(tmp + n - 1) != 13 {
                n = n - 1;
            }
        }
        if !text(tmp, n, true) {
            self.limited = true;
            return true;
        }
        let mut line = 1u64;
        let mut p = tmp;
        while p < tmp + n {
            let start = p;
            while p < tmp + n && get(p) != 10 && get(p) != 13 {
                p = p + 1;
            }
            let mut end = p;
            while end > start && blank(get(end - 1)) {
                end = end - 1;
            }
            let task = task_text(start, end);
            if task < end {
                if self.tasks == MAX_TASKS {
                    self.limited = true;
                    break;
                }
                self.tasks = self.tasks + 1;
                add!(note, b"[ ] \0");
                let len = utf8::prefix(task, end - task, TASK_BYTES);
                let mut i = 0u64;
                while i < len {
                    let c = get(task + i);
                    note.push(if c == 9 { 32 } else { c });
                    i = i + 1;
                }
                if task + len < end {
                    add!(note, messages::ELLIPSIS.ptr());
                }
                add!(note, b"  (\0");
                if !note.filename(id) {
                    return false;
                }
                add!(note, messages::LINE_MARKER.ptr());
                note.number(line);
                add!(note, b")\n\0");
            }
            if p + 1 < tmp + n && get(p) == 13 && get(p + 1) == 10 {
                p = p + 1;
            }
            p = p + 1;
            line = line + 1;
        }
        true
    }
}

// Read only direct .txt children and never feed a previous review back in.
// Metadata for all 42 possible children fits alongside the capped checklist.
pub(super) fn note(root: u64, dst: u64, tmp: u64, tasks: &mut u64) -> u64 {
    let mut out = Document { p: dst, n: 0 };
    if root == 0 || !fs::encrypted() || !fs::is_dir(root) || !out.filename(root) {
        return 0;
    }
    add!(out, b"\nLumaFLY  /  \0");
    add!(out, messages::REPORT_TITLE.ptr());
    add!(out, b"\n\n\0");
    add!(out, messages::REPORT_OPEN.ptr());
    out.push(10);

    let count = fs::count(root);
    let mut work = Work {
        scanned: 0,
        tasks: 0,
        limited: false,
    };
    let mut entries = 0u64;
    let mut i = 0u64;
    while i < count {
        let id = fs::item(root, i);
        let len = fs::name(id, tmp, 15);
        if len == 0 {
            return 0;
        }
        if fs::is_dir(id) || !generated(tmp, len) {
            entries = entries + 1;
            if !fs::is_dir(id) && txt(tmp, len) && !work.scan(id, tmp, &mut out) {
                return 0;
            }
        }
        i = i + 1;
    }
    *tasks = work.tasks;
    if work.tasks == 0 {
        add!(out, messages::REPORT_HINT.ptr());
        out.push(10);
    }
    if work.limited {
        add!(out, messages::REPORT_LIMIT.ptr());
        out.push(10);
    }
    out.push(10);
    add!(out, messages::REPORT_FILES.ptr());
    add!(out, messages::FIELD_SEPARATOR.ptr());
    out.number(entries);
    out.push(10);
    i = 0;
    while i < count {
        let id = fs::item(root, i);
        let len = fs::name(id, tmp, 15);
        if len == 0 {
            return 0;
        }
        if fs::is_dir(id) {
            out.bytes(tmp, len);
            add!(out, b"/\n\0");
        } else if !generated(tmp, len) {
            out.bytes(tmp, len);
            add!(out, messages::FIELD_SEPARATOR.ptr());
            out.number(fs::size(id));
            add!(out, messages::FILE_SIZE_BYTES.ptr());
        }
        i = i + 1;
    }
    if out.n > PAGE_BYTES {
        0
    } else {
        out.n
    }
}

pub(super) fn web(root: u64, src: u64, n: u64, dst: u64) -> u64 {
    if n == 0 || n > PAGE_BYTES || !fs::encrypted() || !fs::is_dir(root) {
        return 0;
    }
    let name = fs::name(root, dst, 15);
    if name == 0 || name >= n || !same(src, dst, name) || get(src + name) != 10 {
        return 0;
    }
    let mut out = Document { p: dst, n: 0 };
    add!(out, b"<!doctype html><meta charset=utf-8><title>\0");
    out.escaped(src, name);
    add!(out, b"</title><style>h1{color:#006e65}h2{color:#165651;background:#e2f5ef}div{color:#506573}</style><h1>\0");
    out.escaped(src, name);
    add!(out, b"</h1>\0");
    let mut p = src + name + 1;
    let mut heading = false;
    while p < src + n {
        let start = p;
        while p < src + n && get(p) != 10 {
            p = p + 1;
        }
        let len = p - start;
        p = p + 1;
        if len == 0 {
            heading = true;
            continue;
        }
        if !text(start, len, false) {
            return 0;
        }
        let before = out.n;
        let subtitle = start == src + name + 1;
        if heading {
            add!(out, b"<h2>\0");
        } else if subtitle {
            add!(out, b"<div>\0");
        } else {
            add!(out, b"<p>\0");
        }
        out.escaped(start, len);
        if heading {
            add!(out, b"</h2>\0");
        } else if subtitle {
            add!(out, b"</div>\0");
        } else {
            add!(out, b"</p>\0");
        }
        heading = false;
        if out.n > PAGE_BYTES - 10 {
            // Worst-case entity expansion can exceed a page. Keep whole rows.
            out.n = before;
            add!(out, b"<p>...</p>\0");
            break;
        }
    }
    out.n
}
