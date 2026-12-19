//! Flüchtiger Arbeitskontext auf CPU 0. Die Lesevorschau enthält ausschließlich
//! Text aus dem ausgewählten Projekt. Treffer werden niemals zu Aufträgen.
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
// Jeder angezeigte Treffer muss noch unterhalb des gewählten Ordners liegen.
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
fn preview(out: &mut Text, id: u64, from: u64, tmp: u64) {
    save(FILE, 0);
    if !readable(id) || !relative(out, id, 0) {
        out.n = 0;
        add!(
            out,
            b"Keine passende Projektdatei. TXT, MD, RS, CSV oder LOG waehlen.\0"
        );
        return;
    }
    let len = fs::size(id);
    if from >= len {
        add!(out, b"  /  Ende der Datei.\0");
        return;
    }
    let n = if len - from > 160 { 160u64 } else { len - from };
    if fs::read_at(id, tmp, n, from) != n || !text(tmp, n) {
        add!(out, b"  /  Kein lesbarer Text.\0");
        return;
    }
    add!(out, b"  /  Byte \0");
    out.number(from + 1);
    out.push(10);
    out.bytes(tmp, n);
    if from + n < len {
        save(FILE, id);
        save(OFFSET, from + n);
        add!(out, b"\nlies weiter\0");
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
        add!(out, b"notiere NAME.txt TEXT\0");
        return;
    }
    if path.id != 0 {
        add!(out, b"Name bereits belegt. Nichts geaendert.\0");
        return;
    }
    if !((path.len > 4 && same(path.name + path.len - 4, b".txt" as *const _ as u64, 4))
        || (path.len > 3 && same(path.name + path.len - 3, b".md" as *const _ as u64, 3)))
    {
        add!(out, b"Projekt-Notizen brauchen .txt oder .md.\0");
        return;
    }
    if fs::import_file(path.folder, path.name, path.len, p + size + 1, n - size - 1) == 0 {
        add!(out, b"Notiz konnte nicht gespeichert werden.\0");
        return;
    }
    add!(out, b"Notiz gespeichert\n\0");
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
        add!(
            out,
            b"Projektkontext geloescht. Dateien bleiben erhalten.\0"
        );
        return;
    }
    if !fs::encrypted() {
        clear();
        add!(out, b"Bitte zuerst LumaFS entsperren.\0");
        return;
    }
    if kind != words::NOTE {
        while size > 0 && (get(p + size - 1) == 32 || get(p + size - 1) == 63) {
            size = size - 1;
        }
    }
    if kind == words::PICK_AFTER {
        if size < 8 {
            clear();
            return;
        }
        size = size - 8;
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
        while i + 4 < size {
            if same(p + i, b" zu " as *const _ as u64, 4) {
                choose(p, i);
                p = p + i + 4;
                size = size - i - 4;
                break;
            }
            i = i + 1;
        }
    }
    if kind == words::FIND {
        let mut i = 0u64;
        while i + 12 <= size {
            if same(p + i, b" im projekt " as *const _ as u64, 12) {
                choose(p + i + 12, size - i - 12);
                size = i;
                break;
            }
            i = i + 1;
        }
    }
    if !checked() {
        clear();
        add!(out,b"Projekt waehlen mit  arbeite mit NAME\nNeue Projekte mit  erstelle ein Projekt NAME\0");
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
            add!(
                out,
                b"Projekt geaendert. Bitte erneut suchen oder die Datei neu lesen.\0"
            );
            return;
        }
    }
    match kind {
        words::PICK | words::PICK_AFTER | words::SHOW => {
            add!(out, b"Aktives Projekt  /  \0");
            out.bytes(FOLDER, val(LEN_ROOT));
            add!(out, b"\nWas steht zu THEMA?  /  lies Datei NAME\n\0");
            storage(out, LIST, FOLDER, val(LEN_ROOT), tmp);
        }
        words::FIND | words::FIND_IN => {
            if size == 0 {
                add!(
                    out,
                    b"Wonach soll ich suchen?  Beispiel  Suche nach Kernel\0"
                );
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
                add!(out, b"Keine weitere Seite.  lies Datei NAME\0");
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
                    add!(
                        out,
                        b"Fuer Ordner mit Leerzeichen bitte wache PFAD nutzen.\0"
                    );
                    return;
                }
                i = i + 1;
            }
            copy(PATHBUF, FOLDER, len);
            copy(PATHBUF + len, b" +kopie" as *const _ as u64, 7);
            jobs::command(out, GOAL, PATHBUF, len + 7);
        }
        _ => {}
    }
}
