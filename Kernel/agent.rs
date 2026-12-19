//! Eine Schnittstelle für Terminal und Desktop. Nur direkt eingegebene
//! Aufträge gelangen zum Planer. Weder ein Modelltext noch eine Datei
//! wird ein zweites Mal als Befehl ausgewertet.
use crate::app_abi::*;
use crate::paint::div;
use crate::{
    language, lumafs as fs,
    memory::{byte, put, read, write, Frames, SYSTEM},
    program::{self, Program},
};

fn get(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn set(p: u64, v: u64) {
    unsafe {
        put(p, v);
    }
}
fn fold(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn same(a: u64, b: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if fold(get(a + i)) != fold(get(b + i)) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn find(parent: u64, p: u64, n: u64, tmp: u64) -> u64 {
    let count = fs::count(parent);
    let mut i = 0u64;
    while i < count {
        let id = fs::item(parent, i);
        if fs::name(id, tmp, 15) == n && same(tmp, p, n) {
            return id;
        }
        i = i + 1;
    }
    0
}
// Die letzte Komponente darf neu sein. Die Auflösung aller Eltern
// erfolgt vom Stamm aus und akzeptiert keine relativen Sprünge.
pub struct Path {
    pub folder: u64,
    pub name: u64,
    pub len: u64,
    pub id: u64,
}
pub fn resolve(src: u64, n: u64, tmp: u64) -> Path {
    let bad = Path {
        folder: 0,
        name: 0,
        len: 0,
        id: 0,
    };
    let mut parent = 0u64;
    let mut i = 0u64;
    while i < n {
        let a = i;
        while i < n && get(src + i) != 47 {
            i = i + 1;
        }
        let len = i - a;
        if len == 0 || len > 15 {
            return bad;
        }
        let id = find(parent, src + a, len, tmp);
        if i == n {
            return Path {
                folder: parent,
                name: src + a,
                len,
                id,
            };
        }
        if id == 0 || !fs::is_dir(id) {
            return bad;
        }
        parent = id;
        i = i + 1;
    }
    bad
}
struct Text {
    p: u64,
    n: u64,
}
impl Text {
    fn push(&mut self, c: u64) {
        if self.n < 256 {
            set(
                self.p + self.n,
                if c == 10 || (c >= 32 && c < 127) {
                    c
                } else {
                    46
                },
            );
            self.n = self.n + 1;
        }
    }
    fn bytes(&mut self, p: u64, n: u64) {
        let mut i = 0u64;
        while i < n && self.n < 256 {
            self.push(get(p + i));
            i = i + 1;
        }
    }
    fn label(&mut self, p: u64) {
        let mut i = 0u64;
        while get(p + i) != 0 && self.n < 256 {
            self.push(get(p + i));
            i = i + 1;
        }
    }
    fn number(&mut self, x: u64) {
        let q = div(x, 10);
        if q > 0 {
            self.number(q);
        }
        self.push(48 + x - q * 10);
    }
}
macro_rules! add {
    ($out:expr,$text:literal) => {{
        $out.label($text as *const _ as u64);
    }};
}
fn token_byte(p: u64) -> u64 {
    get(p)
}
mod dialog;
mod jobs;
mod phrases;
pub use self::jobs::{job, progress, stop, tick};
pub struct Answer {
    pub n: u64,
    pub kind: u64,
    pub target: u64,
}
fn storage(out: &mut Text, action: u64, p: u64, n: u64, tmp: u64) {
    if !fs::persistent() {
        add!(out, b"LumaFS ist nicht entsperrt.\0");
        return;
    }
    let mut a = 0u64;
    while a < n && (action != NEW_TEXT || get(p + a) != 32) {
        a = a + 1;
    }
    let path = resolve(p, a, tmp);
    if action == LIST && (n == 0 || (path.id != 0 && fs::is_dir(path.id))) {
        let count = fs::count(path.id);
        out.number(count);
        add!(out, b" Eintraege\n\0");
        let mut i = 0u64;
        while i < count {
            if out.n > 230 {
                add!(out, b" ...\0");
                break;
            }
            let id = fs::item(path.id, i);
            let len = fs::name(id, tmp, 15);
            if i != 0 {
                add!(out, b", \0");
            }
            out.bytes(tmp, len);
            if fs::is_dir(id) {
                out.push(47);
            }
            i = i + 1;
        }
        return;
    }
    if action == INSPECT && path.id != 0 && !fs::is_dir(path.id) {
        let size = fs::size(path.id);
        let len = if size > 160 { 160u64 } else { size };
        let got = if fs::encrypted() {
            fs::read_at(path.id, tmp, len, 0)
        } else {
            fs::read_file(path.id, tmp, 4096)
        };
        if (fs::encrypted() && got != len) || (!fs::encrypted() && got != size) {
            add!(out, b"Lesefehler.\0");
            return;
        }
        out.bytes(path.name, path.len);
        add!(out, b"  /  \0");
        out.number(size);
        add!(out, b" Bytes\n\0");
        out.bytes(tmp, len);
        if len < size {
            add!(out, b"...\0");
        }
        return;
    }
    if action == NEW_DIR || action == NEW_TEXT {
        if path.len == 0 {
            add!(out, b"Name oder Zielordner fehlt.\0");
            return;
        }
        if path.id != 0 {
            add!(out, b"Name bereits belegt. Nichts geaendert.\0");
            return;
        }
        if action == NEW_DIR {
            if fs::create(path.folder, path.name, path.len, true) != 0 {
                add!(out, b"Ordner angelegt\n\0");
                out.bytes(p, a);
                return;
            }
        } else if a + 1 < n {
            // Der Schreibauftrag verwendet nur das unveraenderte Original
            // aus der aktuellen Eingabe und legt ausschliesslich neu an.
            if fs::encrypted()
                && fs::import_file(path.folder, path.name, path.len, p + a + 1, n - a - 1) != 0
            {
                add!(out, b"Notiz gespeichert\n\0");
                out.bytes(p, a);
                return;
            }
        } else {
            add!(out, b"notiz NAME TEXT\0");
            return;
        }
        add!(out, b"Anlegen fehlgeschlagen. Ziel pruefen.\0");
        return;
    }
    add!(out, b"Eintrag nicht gefunden.\0");
}
// Ein expliziter Projektauftrag verbindet die Verzeichnisanlage und
// eine erste Arbeitsnotiz. Fremde Verzeichnisse werden nie übernommen.
fn project(out: &mut Text, p: u64, n: u64, tmp: u64) -> u64 {
    let path = resolve(p, n, tmp);
    if !fs::encrypted() || path.len == 0 || path.id != 0 {
        add!(out, b"Freien Projektnamen und Ziel pruefen.\0");
        return 0;
    }
    let id = fs::create(path.folder, path.name, path.len, true);
    if id == 0 {
        add!(out, b"Projektordner konnte nicht angelegt werden.\0");
        return 0;
    }
    let mut text = Text { p: tmp, n: 0 };
    add!(text, b"Projekt   \0");
    text.bytes(path.name, path.len);
    add!(text, b"\n\nZiel\n\nNaechste Schritte\n\nOffene Fragen\n\0");
    if fs::import_file(id, b"Plan.txt" as *const _ as u64, 8, tmp, text.n) == 0 {
        add!(out, b"Plan fehlt. Ordner bitte pruefen.\0");
        return 0;
    }
    add!(out, b"Projekt angelegt\n\0");
    out.bytes(p, n);
    add!(
        out,
        b"/Plan.txt\n\nZiel, Schritte und offene Fragen sind vorbereitet.\0"
    );
    id
}
// Ein Ergebnis aus EL0 allein kann keinen neuen Zielauftrag autorisieren.
// Das Verb und die Argumentgrenze müssen zur manuellen Eingabe passen.
fn explicit_goal(input: u64, n: u64, at: u64) -> bool {
    let mut i = 0u64;
    while i < n && get(input + i) == 32 {
        i = i + 1;
    }
    if i < n && get(input + i) == 47 {
        i = i + 1;
    }
    if i + 4 > n || !same(input + i, b"ziel" as *const _ as u64, 4) {
        return false;
    }
    i = i + 4;
    if i < n && get(input + i) != 32 {
        return false;
    }
    while i < n && get(input + i) == 32 {
        i = i + 1;
    }
    i == at
}

pub fn handle(frames: &mut Frames, kernel: u64, input: u64, n: u64, dst: u64, gui: bool) -> Answer {
    let mut out = Text { p: dst, n: 0 };
    let bad = Answer {
        n: 0,
        kind: INVALID,
        target: 0,
    };
    if n == 0 || n > 128 {
        return bad;
    }
    let before = frames.free;
    let mut proc = Program::create(frames, kernel, PLANNER);
    let data = proc.page(0);
    let mut i = 0u64;
    while i < n {
        let c = get(input + i);
        if c < 32 || c > 126 {
            proc.destroy(frames);
            return bad;
        }
        set(proc.page(2) + i, c);
        i = i + 1;
    }
    unsafe {
        write(data + LEN, n);
    }
    let action = proc.run();
    let at = unsafe { read(data + PLAN_OFFSET) };
    let target = unsafe { read(data + ARG) };
    proc.destroy(frames);
    crate::ensure(before == frames.free, 0xc01);
    if at > n || (action == GOAL && !explicit_goal(input, n, at)) {
        return bad;
    }
    let arg = input + at;
    let len = n - at;
    let mut answer = Answer {
        n: 0,
        kind: action,
        target: 0,
    };
    match action {
        PROJ_DIALOG => {
            if target != 0 && target == phrases::parse(input, n) {
                let tmp = frames.need(SYSTEM);
                dialog::handle(&mut out, input, n, target, tmp);
                frames.put(SYSTEM, tmp);
            }
        }
        STATUS => {
            add!(out, b"4 CPU  /  \0");
            out.number(before);
            add!(out, b" freie Seiten\nLumaFS  /  \0");
            if !fs::persistent() {
                add!(out, b"gesperrt\0");
            } else if fs::encrypted() {
                add!(out, b"verschluesselt\0");
            } else {
                add!(out, b"Klartext\0");
            }
            let gg = program::gguf();
            if gg > 0 {
                add!(out, b"\nGGUF  /  \0");
                out.number(gg >> 20);
                add!(out, b" MiB\0");
            } else {
                add!(out, b"\nLumaLM  /  lokal\0");
            }
            match crate::browser::network() {
                3 => add!(out, b"\nNetzwerk  /  Mac-WLAN\0"),
                2 => add!(out, b"\nNetzwerk  /  WLAN\0"),
                1 => add!(out, b"\nNetzwerk  /  Ethernet\0"),
                _ => add!(out, b"\nNetzwerk  /  aus\0"),
            }
        }
        WATCH | JOBS | STOP | DRAFT | GOAL => {
            jobs::command(&mut out, action, arg, len);
        }
        PROJECT => {
            let tmp = frames.need(SYSTEM);
            answer.target = project(&mut out, arg, len, tmp);
            if answer.target != 0 && fs::parent(answer.target) == 0 {
                dialog::select(answer.target);
                add!(out, b"\nProjekt ist aktiv.\0");
            }
            frames.put(SYSTEM, tmp);
        }
        LIST | INSPECT | NEW_DIR | NEW_TEXT => {
            let tmp = frames.need(SYSTEM);
            storage(&mut out, action, arg, len, tmp);
            frames.put(SYSTEM, tmp);
        }
        DESK | OPEN_APP => {
            if !gui {
                add!(out, b"Diese Aktion braucht den Desktop.\0");
            } else if target > 0
                && ((action == DESK && target <= 3) || (action == OPEN_APP && target <= WEB))
            {
                answer.target = target;
                add!(out, b"Geoeffnet  /  \0");
                out.bytes(arg, len);
            }
        }
        GUIDE => {
            add!(out,b"arbeite mit PROJEKT  /  zeige das Projekt\nWas steht zu THEMA?  /  mehr  /  lies Treffer 1\nnotiere NAME TEXT  /  vergiss Projekt\nziel NAME FRAGE  /  aufgaben  /  stopp\nstatus  /  liste  /  lies PFAD  /  wache PFAD\nfrage TEXT  /  ende\0");
        }
        END_CHAT => {
            dialog::clear();
            add!(out, b"Sitzung beendet.\0");
        }
        ASK => {
            out.n = language::generate(frames, kernel, arg, len, dst);
        }
        _ => {
            add!(out, b"Unbekannter Auftrag. Hilfe mit hilfe.\0");
        }
    }
    crate::ensure(before == frames.free, 0xc02);
    answer.n = out.n;
    answer
}
pub fn console(frames: &mut Frames, kernel: u64) {
    let buf = frames.need(SYSTEM);
    say!(b"Luma Agent | hilfe | ende\r\n\0");
    loop {
        say!(b"Luma > \0");
        let mut n = 0u64;
        let mut invalid = false;
        loop {
            let c = wait_key(frames, kernel);
            if c == 10 || c == 13 {
                break;
            }
            if c == 8 || c == 127 {
                if n > 0 {
                    n = n - 1;
                    say!(b"\x08 \x08\0");
                }
            } else if c >= 32 && c < 127 && n < 128 {
                set(buf + n, c);
                n = n + 1;
                unsafe {
                    crate::uart_byte(c);
                }
            } else {
                invalid = true;
            }
        }
        crate::newline();
        if invalid || n == 0 {
            say!(b"Eingabe 1 bis 128 ASCII-Zeichen.\r\n\0");
            continue;
        }
        let reply = handle(frames, kernel, buf, n, buf + 256, false);
        if reply.kind == END_CHAT {
            break;
        }
        if reply.n == 0 {
            say!(b"Keine Antwort.\0");
        }
        let mut i = 0u64;
        while i < reply.n {
            let c = get(buf + 256 + i);
            if c == 10 {
                crate::newline();
            } else {
                unsafe {
                    crate::uart_byte(c);
                }
            }
            i = i + 1;
        }
        crate::newline();
    }
    frames.put(SYSTEM, buf);
    say!(b"AGENT END\r\n\0");
}

// Während auf Tastatureingaben gewartet wird, laufen fällige Aufträge auf
// CPU 0. Der Timer weckt den Kern auch ohne weitere Eingabe wieder auf.
pub fn wait_key(frames: &mut Frames, kernel: u64) -> u64 {
    loop {
        tick(frames, kernel);
        // Kurze UART-Bursts ohne kompletten Timerzyklus zwischen zwei Bytes.
        let mut budget = 32u64;
        while budget > 0 {
            let flags: u64;
            unsafe {
                asm!("ldr {0:w}, [{1}]",out(reg)flags,in(reg)0x09000018u64,options(nostack));
            }
            if flags & 16 == 0 {
                return unsafe { crate::uart_get() };
            }
            budget = budget - 1;
        }
        crate::desktop::idle();
    }
}
