//! Live project context on CPU 0. Only preview files under the
//! selected root. Search results are data, never commands.
use super::phrases as words;
use super::*;
#[path = "evidence.rs"]
mod evidence;

const BASE: u64 = 0xce00_3000;
const ROOT: u64 = BASE;
const LIFE: u64 = BASE + 8;
const REV: u64 = BASE + 16;
const LEN_ROOT: u64 = BASE + 24;
const LEN_QUERY: u64 = BASE + 32;
const FILE: u64 = BASE + 40;
const OFFSET: u64 = BASE + 48;
const FOLDER: u64 = BASE + 128;
const QUERY: u64 = BASE + 256;
const NAMEBUF: u64 = BASE + 384;
const PATHBUF: u64 = BASE + 448;
fn val(a: u64) -> u64 {
    unsafe { read(a) }
}
fn save(a: u64, n: u64) {
    unsafe {
        write(a, n);
    }
}
fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set(dst + i, get(src + i));
        i = i + 1;
    }
}
fn wipe(mut a: u64) {
    while a < BASE + 4096 {
        save(a, 0);
        a = a + 8;
    }
}
pub(super) fn clear() {
    wipe(BASE);
}
pub(super) fn select(id: u64) {
    clear();
    save(ROOT, id);
    save(LIFE, fs::generation(id));
    save(REV, fs::revision(id));
    save(LEN_ROOT, fs::name(id, FOLDER, 15));
    lumafly::remember_project(id, FOLDER, val(LEN_ROOT));
}
fn choose(p: u64, n: u64) -> bool {
    clear();
    if n == 0 || n > 15 {
        return false;
    }
    let id = find(0, p, n, NAMEBUF);
    if id == 0 || !fs::is_dir(id) {
        return false;
    }
    select(id);
    true
}
pub(super) fn current() -> u64 {
    if checked() {
        val(ROOT)
    } else {
        0
    }
}
fn checked() -> bool {
    let id = val(ROOT);
    id != 0
        && fs::generation(id) == val(LIFE)
        && fs::is_dir(id)
        && find(0, FOLDER, val(LEN_ROOT), NAMEBUF) == id
}
fn readable(id: u64) -> bool {
    let n = fs::name(id, NAMEBUF, 15);
    if id == 0 || fs::is_dir(id) {
        return false;
    }
    (n >= 4
        && (same(NAMEBUF + n - 4, b".txt" as *const _ as u64, 4)
            || same(NAMEBUF + n - 4, b".csv" as *const _ as u64, 4)
            || same(NAMEBUF + n - 4, b".log" as *const _ as u64, 4)))
        || (n >= 3
            && (same(NAMEBUF + n - 3, b".md" as *const _ as u64, 3)
                || same(NAMEBUF + n - 3, b".rs" as *const _ as u64, 3)))
}
// Recheck that each displayed hit still belongs to the selected folder.
fn relative(out: &mut Text, id: u64, depth: u64) -> bool {
    if depth > 2 || id == 0 {
        return false;
    }
    let parent = fs::parent(id);
    if parent != val(ROOT) {
        if !relative(out, parent, depth + 1) {
            return false;
        }
        out.push(47);
    }
    let n = fs::name(id, NAMEBUF, 15);
    out.bytes(NAMEBUF, n);
    n > 0
}
fn text(p: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        let c = get(p + i);
        if (c < 32 && c != 9 && c != 10 && c != 13) || c == 127 {
            return false;
        }
        i = i + 1;
    }
    true
}
fn skip_partial(p: u64, n: u64) -> u64 {
    let mut skip = 0u64;
    while skip < 3 && skip < n && (get(p + skip) & 192) == 128 {
        skip = skip + 1;
    }
    skip
}
fn preview(out: &mut Text, id: u64, from: u64, tmp: u64) {
    save(FILE, 0);
    if !readable(id) || !relative(out, id, 0) {
        out.n = 0;
        add!(out, messages::PREVIEW_UNSUPPORTED.ptr());
        return;
    }
    let len = fs::size(id);
    if from >= len {
        add!(out, messages::PREVIEW_END.ptr());
        return;
    }
    let n = if len - from > 163 { 163u64 } else { len - from };
    if fs::read_at(id, tmp, n, from) != n || !text(tmp, n) {
        add!(out, messages::PREVIEW_UNREADABLE.ptr());
        return;
    }
    let skip = if from == 0 {
        0u64
    } else {
        skip_partial(tmp, n)
    };
    let shown = crate::utf8::prefix(tmp + skip, n - skip, 160);
    add!(out, messages::PREVIEW_BYTE.ptr());
    out.number(from + skip + 1);
    out.push(10);
    out.bytes(tmp + skip, shown);
    if from + skip + shown < len {
        save(FILE, id);
        save(OFFSET, from + skip + shown);
        add!(out, messages::PREVIEW_CONTINUE.ptr());
    }
}
fn scoped(out: &mut Text, p: u64, n: u64, tmp: u64, write_note: bool) {
    let base = val(LEN_ROOT);
    copy(PATHBUF, FOLDER, base);
    set(PATHBUF + base, 47);
    copy(PATHBUF + base + 1, p, n);
    let mut size = n;
    if write_note {
        size = 0;
        while size < n && get(p + size) != 32 {
            size = size + 1;
        }
    }
    let path = resolve(PATHBUF, base + 1 + size, NAMEBUF);
    if !write_note {
        preview(out, path.id, 0, tmp);
        return;
    }
    if path.len == 0 || size + 1 >= n {
        add!(out, messages::PROJECT_NOTE_USAGE.ptr());
        return;
    }
    if path.id != 0 {
        add!(out, messages::NAME_TAKEN.ptr());
        return;
    }
    if !((path.len > 4 && same(path.name + path.len - 4, b".txt" as *const _ as u64, 4))
        || (path.len > 3 && same(path.name + path.len - 3, b".md" as *const _ as u64, 3)))
    {
        add!(out, messages::PROJECT_NOTE_EXTENSION.ptr());
        return;
    }
    if fs::import_file(path.folder, path.name, path.len, p + size + 1, n - size - 1) == 0 {
        add!(out, messages::NOTE_SAVE_FAILED.ptr());
        return;
    }
    add!(out, messages::NOTE_SAVED.ptr());
    out.bytes(PATHBUF, base + 1 + size);
}

pub(super) fn handle(out: &mut Text, input: u64, n: u64, action: u64, tmp: u64) {
    let kind = action & 255;
    let at = action >> 8;
    if at > n {
        return;
    }
    let mut p = input + at;
    let mut size = n - at;
    if kind == words::FORGET {
        clear();
        lumafly::forget_project();
        add!(out, messages::PROJECT_FORGOTTEN.ptr());
        return;
    }
    if !fs::encrypted() {
        clear();
        add!(out, messages::UNLOCK_STORAGE.ptr());
        return;
    }
    if kind != words::NOTE {
        while size > 0 && (get(p + size - 1) == 32 || get(p + size - 1) == 63) {
            size = size - 1;
        }
    }
    if kind == words::PICK_AFTER {
        let suffix = 1 + lexicon::OPEN_INFINITIVE.len();
        if size < suffix {
            clear();
            return;
        }
        size = size - suffix;
        while size > 0 && get(p + size - 1) == 32 {
            size = size - 1;
        }
    }
    if kind == words::PICK || kind == words::PICK_AFTER {
        choose(p, size);
    }
    if kind == words::FIND_IN {
        clear();
        let mut i = 0u64;
        let sep = lexicon::TOPIC_SEPARATOR.len();
        while i + sep < size {
            if same(p + i, lexicon::TOPIC_SEPARATOR.addr(), sep) {
                choose(p, i);
                p = p + i + sep;
                size = size - i - sep;
                break;
            }
            i = i + 1;
        }
    }
    if kind == words::FIND {
        let mut i = 0u64;
        let sep = lexicon::PROJECT_SEPARATOR.len();
        while i + sep <= size {
            if same(p + i, lexicon::PROJECT_SEPARATOR.addr(), sep) {
                choose(p + i + sep, size - i - sep);
                size = i;
                break;
            }
            i = i + 1;
        }
    }
    if !checked() {
        clear();
        add!(out, messages::PROJECT_SELECTION_HELP.ptr());
        return;
    }
    let id = val(ROOT);
    let changed = fs::revision(id) != val(REV);
    if changed {
        save(FILE, 0);
        wipe(BASE + 640);
        save(REV, fs::revision(id));
        if kind == words::MORE
            || kind == words::PREVIOUS
            || kind == words::HIT
            || kind == words::CONTINUE
        {
            add!(out, messages::PROJECT_CHANGED.ptr());
            return;
        }
    }
    match kind {
        words::PICK | words::PICK_AFTER | words::SHOW => {
            add!(out, messages::ACTIVE_PROJECT.ptr());
            out.bytes(FOLDER, val(LEN_ROOT));
            add!(out, messages::PROJECT_ACTIONS.ptr());
            storage(out, LIST, FOLDER, val(LEN_ROOT), tmp);
        }
        words::FIND | words::FIND_IN => {
            if size == 0 {
                add!(out, messages::SEARCH_EXAMPLE.ptr());
                return;
            }
            copy(QUERY, p, size);
            save(LEN_QUERY, size);
            evidence::search(out, tmp);
        }
        words::AGAIN => evidence::search(out, tmp),
        words::MORE | words::PREVIOUS => evidence::page(out, tmp, kind),
        words::HIT => evidence::show(out, p, size, tmp),
        words::READ => scoped(out, p, size, tmp, false),
        words::CONTINUE => {
            if val(FILE) == 0 {
                add!(out, messages::PREVIEW_LAST_PAGE.ptr());
            } else {
                preview(out, val(FILE), val(OFFSET), tmp);
            }
        }
        words::NOTE => {
            scoped(out, p, size, tmp, true);
            let mut i = 0u64;
            while i < 160 {
                save(PATHBUF + i, 0);
                i = i + 8;
            }
        }
        words::BACKUP => {
            let len = val(LEN_ROOT);
            let mut i = 0u64;
            while i < len {
                if get(FOLDER + i) == 32 {
                    add!(out, messages::BACKUP_PATH_WITH_SPACES.ptr());
                    return;
                }
                i = i + 1;
            }
            let option = lexicon::COPY_OPTION.len();
            if len + 1 + option > 128 {
                add!(out, messages::GOAL_BACKUP_USAGE.ptr());
                return;
            }
            copy(PATHBUF, FOLDER, len);
            set(PATHBUF + len, 32);
            copy(PATHBUF + len + 1, lexicon::COPY_OPTION.addr(), option);
            jobs::command(out, GOAL, PATHBUF, len + 1 + option);
        }
        _ => {}
    }
}
