//! A project review is an editable Markdown note. Web renders just the
//! structures emitted here. File text never supplies links, tags or CSS.
use super::*;
use crate::utf8;

const PAGE_BYTES: u64 = 4096;
const MAX_INPUTS: u64 = 12;
pub(super) const MAX_TASKS: u64 = 6;
const TASK_BYTES: u64 = 84;

// Inline punctuation that could introduce emphasis, code, images, links,
// escapes, entities, tables or a task nested inside an inventory entry.
fn quote(c: u64) -> bool {
    match c {
        33 | 35 | 36 | 38 | 42 | 64 | 91 | 92 | 93 | 95 | 96 | 124 | 126 => true,
        _ => false,
    }
}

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
        let len = fs::name(id, TMP, 15);
        self.literal(TMP, len);
        len > 0
    }

    // Both names and tasks are data in the generated Markdown. Preserve
    // complete scalars and escapes even for a line of angle brackets.
    fn literal(&mut self, p: u64, n: u64) {
        let start = self.n;
        let mut i = 0u64;
        while i < n {
            let ch = utf8::decode(p + i, n - i);
            let c = ch.code;
            let slash = quote(c)
                || (c == 58 && i + 2 < n && same(p + i + 1, b"//" as *const _ as u64, 2))
                || (c == 46 && i >= 3 && same(p + i - 3, b"www" as *const _ as u64, 3));
            let width = if c == 60 || c == 62 {
                4
            } else if slash {
                2
            } else {
                ch.len
            };
            if i + ch.len > TASK_BYTES || self.n + width > start + 2 * TASK_BYTES {
                add!(self, messages::ELLIPSIS.ptr());
                break;
            }
            if c == 60 {
                add!(self, b"&lt;\0");
            } else if c == 62 {
                add!(self, b"&gt;\0");
            } else if c == 9 {
                self.push(32);
            } else {
                if slash {
                    self.push(92);
                }
                self.bytes(p + i, ch.len);
            }
            i = i + ch.len;
        }
    }

    fn escaped(&mut self, p: u64, n: u64, markdown: bool) {
        let mut i = 0u64;
        while i < n {
            let mut c = get(p + i);
            if markdown && c == 92 && i + 1 < n {
                let next = get(p + i + 1);
                if quote(next) || next == 46 || next == 58 {
                    c = next;
                    i = i + 1;
                }
            } else if markdown && c == 38 && i + 4 <= n {
                if same(p + i, b"&lt;" as *const _ as u64, 4) {
                    c = 60;
                    i = i + 3;
                } else if same(p + i, b"&gt;" as *const _ as u64, 4) {
                    c = 62;
                    i = i + 3;
                }
            }
            match c {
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

fn md(p: u64, n: u64) -> bool {
    n >= 3 && same(p + n - 3, b".md" as *const _ as u64, 3)
}
fn txt(p: u64, n: u64) -> bool {
    n >= 4 && same(p + n - 4, b".txt" as *const _ as u64, 4)
}
fn generated(p: u64, n: u64) -> bool {
    if !((n == 10 && md(p, n))
        || (n == 11 && txt(p, n))
        || (n == 12 && same(p + 7, b".html" as *const _ as u64, 5)))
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
fn list_text(start: u64, end: u64) -> u64 {
    let p = skip(start, end);
    if p + 1 < end && (get(p) == 45 || get(p) == 42 || get(p) == 43) && blank(get(p + 1)) {
        return skip(p + 2, end);
    }
    let mut at = p;
    while at < end && at - p < 9 && get(at) >= 48 && get(at) <= 57 {
        at = at + 1;
    }
    if at != p && at + 1 < end && (get(at) == 46 || get(at) == 41) && blank(get(at + 1)) {
        return skip(at + 2, end);
    }
    p
}

// An example inside a fenced block is not work. A closing fence must
// use the same marker and at least the opening number of characters.
struct Fence {
    marker: u64,
    width: u64,
}
impl Fence {
    fn code(&mut self, start: u64, end: u64) -> bool {
        let p = if self.width == 0 {
            list_text(start, end)
        } else {
            skip(start, end)
        };
        if p == end || (get(p) != 96 && get(p) != 126) {
            return self.width != 0;
        }
        let marker = get(p);
        let mut at = p;
        while at < end && get(at) == marker {
            at = at + 1;
        }
        if self.width == 0 {
            if at - p < 3 {
                return false;
            }
            self.width = at - p;
            self.marker = marker;
        } else if marker == self.marker && at == end && at - p >= self.width {
            self.width = 0;
        }
        true
    }
}

// Accept explicit, unchecked items only. Free text and checked boxes stay out.
fn task_text(start: u64, end: u64) -> u64 {
    let p = list_text(start, end);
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
    fn scan(&mut self, id: u64, tmp: u64, note: &mut Document, markdown: bool) -> bool {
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
        let mut fence = Fence {
            marker: 0,
            width: 0,
        };
        while p < tmp + n {
            let start = p;
            while p < tmp + n && get(p) != 10 && get(p) != 13 {
                p = p + 1;
            }
            let mut end = p;
            while end > start && blank(get(end - 1)) {
                end = end - 1;
            }
            let task = if markdown && fence.code(start, end) {
                end
            } else {
                task_text(start, end)
            };
            if task < end {
                if self.tasks == MAX_TASKS {
                    self.limited = true;
                    break;
                }
                self.tasks = self.tasks + 1;
                add!(note, b"- [ ] \0");
                note.literal(task, end - task);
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

// Direct Markdown children have first use of the scan budget. Older .txt
// notes use remaining slots. Never feed an earlier review back in.
// Metadata for all 42 possible children fits alongside the capped checklist.
pub(super) fn note(root: u64, dst: u64, tmp: u64, tasks: &mut u64) -> u64 {
    let mut out = Document { p: dst, n: 0 };
    add!(out, b"# \0");
    if root == 0 || !fs::encrypted() || !fs::is_dir(root) || !out.filename(root) {
        return 0;
    }
    add!(out, b"\n\nLumaFLY  /  \0");
    add!(out, messages::REPORT_TITLE.ptr());
    add!(out, b"\n\n## \0");
    add!(out, messages::REPORT_OPEN.ptr());
    add!(out, b"\n\n\0");

    let count = fs::count(root);
    let mut work = Work {
        scanned: 0,
        tasks: 0,
        limited: false,
    };
    let mut entries = 0u64;
    let mut pass = 0u64;
    while pass < 2 {
        let mut i = 0u64;
        while i < count {
            let id = fs::item(root, i);
            let len = fs::name(id, tmp, 15);
            if len == 0 {
                return 0;
            }
            if fs::is_dir(id) || !generated(tmp, len) {
                if pass == 0 {
                    entries = entries + 1;
                }
                let source = if pass == 0 {
                    md(tmp, len)
                } else {
                    txt(tmp, len)
                };
                if source && !fs::is_dir(id) && !work.scan(id, tmp, &mut out, pass == 0) {
                    return 0;
                }
            }
            i = i + 1;
        }
        pass = pass + 1;
    }
    *tasks = work.tasks;
    if work.tasks == 0 {
        add!(out, messages::REPORT_HINT.ptr());
        out.push(10);
    }
    if work.limited {
        out.push(10);
        add!(out, messages::REPORT_LIMIT.ptr());
        out.push(10);
    }
    add!(out, b"\n## \0");
    add!(out, messages::REPORT_FILES.ptr());
    add!(out, messages::FIELD_SEPARATOR.ptr());
    out.number(entries);
    add!(out, b"\n\n\0");
    let mut i = 0u64;
    while i < count {
        let id = fs::item(root, i);
        let len = fs::name(id, tmp, 15);
        if len == 0 {
            return 0;
        }
        if fs::is_dir(id) || !generated(tmp, len) {
            add!(out, b"- \0");
            out.literal(tmp, len);
            if fs::is_dir(id) {
                add!(out, b"/\n\0");
            } else {
                add!(out, messages::FIELD_SEPARATOR.ptr());
                out.number(fs::size(id));
                add!(out, messages::FILE_SIZE_BYTES.ptr());
            }
        }
        i = i + 1;
    }
    if out.n > PAGE_BYTES {
        0
    } else {
        out.n
    }
}

// Existing .txt receipts must reproduce their original HTML byte for byte.
// In Markdown reports, only the generated heading and list markers have
// structure. All other content becomes escaped text in fixed elements.
pub(super) fn web(root: u64, src: u64, n: u64, dst: u64, markdown: bool) -> u64 {
    if n == 0 || n > PAGE_BYTES || !fs::encrypted() || !fs::is_dir(root) {
        return 0;
    }
    let mut out = Document { p: dst, n: 0 };
    let title = if markdown {
        if n < 2 || get(src) != 35 || get(src + 1) != 32 || !out.filename(root) {
            return 0;
        }
        src + 2
    } else {
        out.n = fs::name(root, dst, 15);
        src
    };
    let name = out.n;
    let after = title + name;
    if name == 0 || after >= src + n || !same(title, dst, name) || get(after) != 10 {
        return 0;
    }
    out.n = 0;
    add!(out, b"<!doctype html><meta charset=utf-8><title>\0");
    out.escaped(title, name, markdown);
    add!(out, b"</title><style>h1{color:#006e65}h2{color:#165651;background:#e2f5ef}div{color:#506573}</style><h1>\0");
    out.escaped(title, name, markdown);
    add!(out, b"</h1>\0");
    let mut p = after + 1;
    let subtitle_at = if markdown { p + 1 } else { p };
    let mut heading = false;
    while p < src + n {
        let mut start = p;
        while p < src + n && get(p) != 10 {
            p = p + 1;
        }
        if markdown {
            heading = p - start >= 3 && same(start, b"## " as *const _ as u64, 3);
            if heading {
                start = start + 3;
            } else if p - start >= 2 && same(start, b"- " as *const _ as u64, 2) {
                start = start + 2;
            }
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
        let subtitle = start == subtitle_at;
        if heading {
            add!(out, b"<h2>\0");
        } else if subtitle {
            add!(out, b"<div>\0");
        } else {
            add!(out, b"<p>\0");
        }
        out.escaped(start, len, markdown);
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
