//! Der Planer sieht nur den aktuellen Auftrag. Er kann weder Daten laden
//! noch Fenster bedienen. Das Ergebnis enthält eine Aktion und Textgrenzen.
use super::*;
#[path = "../agent/phrases.rs"]
mod phrases;
fn token_byte(p: u64) -> u64 {
    byte(p)
}

fn matches(p: u64, len: u64, word: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        let c = byte(p + i);
        let d = if c >= 65 && c <= 90 { c + 32 } else { c };
        if byte(word + i) == 0 || d != byte(word + i) {
            return false;
        }
        i = i + 1;
    }
    byte(word + i) == 0
}
macro_rules! is {
    ($p:expr,$len:expr,$w:literal) => {
        matches($p, $len, ptr!($w))
    };
}
fn next(p: u64, len: u64) -> u64 {
    let mut i = 0u64;
    while i < len && byte(p + i) != 32 {
        i = i + 1;
    }
    i
}
fn skip(p: u64, len: u64, mut i: u64) -> u64 {
    while i < len && byte(p + i) == 32 {
        i = i + 1;
    }
    i
}
pub fn plan(d: u64) -> u64 {
    if get(d + EVENT) == SEARCH {
        return search(d);
    }
    let n = get(d + LEN);
    if n == 0 || n > 128 {
        return INVALID;
    }
    let src = d + 8192;
    let dialog = phrases::parse(src, n);
    if dialog != 0 {
        set(d + ARG, dialog);
        return PROJ_DIALOG;
    }
    let mut i = skip(src, n, 0);
    if i < n && byte(src + i) == 47 {
        i = i + 1;
    }
    if i >= n {
        return INVALID;
    }
    let p = src + i;
    let size = n - i;
    let cmd = next(p, size);
    let at = skip(src, n, i + cmd);
    let arg = src + at;
    let len = n - at;
    set(d + PLAN_OFFSET, at);
    if is!(p, size, b"status\0")
        || is!(p, size, b"diagnose\0")
        || is!(p, size, b"wie viel speicher ist frei?\0")
        || is!(p, size, b"wie viel speicher ist frei\0")
        || is!(p, size, b"systemstatus\0")
    {
        return STATUS;
    }
    if is!(p, size, b"hilfe\0") || is!(p, size, b"help\0") {
        return GUIDE;
    }
    if is!(p, size, b"ende\0") || is!(p, size, b"exit\0") {
        return END_CHAT;
    }
    if is!(p, size, b"zeige mir meine dateien\0") || is!(p, size, b"zeige meine dateien\0") {
        set(d + PLAN_OFFSET, n);
        return LIST;
    }
    if is!(p, cmd, b"wache\0") || is!(p, cmd, b"sichere\0") {
        return WATCH;
    }
    if is!(p, cmd, b"ziel\0") {
        return GOAL;
    }
    if is!(p, cmd, b"entwurf\0") {
        return DRAFT;
    }
    if is!(p, size, b"aufgaben\0") {
        return JOBS;
    }
    if is!(p, size, b"stopp\0") {
        return STOP;
    }
    if is!(p, cmd, b"projekt\0") {
        return PROJECT;
    }
    if is!(p, cmd, b"erstelle\0") {
        let article = next(arg, len);
        let from = if is!(arg, article, b"ein\0") || is!(arg, article, b"einen\0") {
            skip(src, n, at + article)
        } else {
            at
        };
        let arg = src + from;
        let v = next(arg, n - from);
        let start = skip(src, n, from + v);
        set(d + PLAN_OFFSET, start);
        if is!(arg, v, b"projekt\0") {
            return PROJECT;
        }
        if is!(arg, v, b"ordner\0") {
            return NEW_DIR;
        }
        if is!(arg, v, b"notiz\0") {
            return NEW_TEXT;
        }
        return INVALID;
    }
    if is!(p, cmd, b"liste\0") || is!(p, cmd, b"ls\0") || is!(p, size, b"dateien\0") {
        return LIST;
    }
    if is!(p, cmd, b"lies\0") || is!(p, cmd, b"info\0") {
        return INSPECT;
    }
    if is!(p, cmd, b"ordner\0") || is!(p, cmd, b"mkdir\0") {
        return NEW_DIR;
    }
    if is!(p, cmd, b"notiz\0") || is!(p, cmd, b"schreibe\0") {
        return NEW_TEXT;
    }
    if is!(p, cmd, b"wechsle\0") || is!(p, cmd, b"desktop\0") {
        let space = if is!(arg, len, b"1\0") || is!(arg, len, b"studio\0") {
            1u64
        } else if is!(arg, len, b"2\0") || is!(arg, len, b"code\0") {
            2
        } else if is!(arg, len, b"3\0") || is!(arg, len, b"modelle\0") {
            3
        } else {
            return INVALID;
        };
        set(d + ARG, space);
        return DESK;
    }
    if is!(p, cmd, b"oeffne\0") || is!(p, cmd, b"starte\0") {
        let app = if is!(arg, len, b"notizen\0") {
            NOTES
        } else if is!(arg, len, b"system\0") {
            SYSTEM_APP
        } else if is!(arg, len, b"hilfe\0") {
            HELP
        } else if is!(arg, len, b"dateien\0") {
            FILES
        } else if is!(arg, len, b"luma\0") {
            LUMA
        } else if is!(arg, len, b"web\0") || is!(arg, len, b"browser\0") {
            WEB
        } else {
            return INVALID;
        };
        set(d + ARG, app);
        return OPEN_APP;
    }
    if is!(p, cmd, b"frage\0") && len != 0 {
        return ASK;
    }
    if byte(src) == 47 {
        return INVALID;
    }
    set(d + PLAN_OFFSET, 0);
    ASK
}

// Breitensuche über alle 64 Kombinationen von sechs Fakten. Jede Kante
// beschreibt Voraussetzungen und hinzugefügte Fakten. Die Suche erhält
// weder Nutzdaten noch Pfade. Nur der erste Schritt eines kürzesten Plans
// geht an EL1 zurück. Der nächste Aufruf verwendet den neuen Istzustand.
fn search(d: u64) -> u64 {
    let start = get(d + A);
    let goal = get(d + B);
    let count = get(d + COUNT);
    if start >= 64 || goal >= 64 || count == 0 || count > 16 || start & goal == goal {
        return 0;
    }
    let queue = d + 4096;
    let mut seen = 1u64 << start;
    let mut head = 0u64;
    let mut tail = 1u64;
    set(queue, start);
    while head < tail {
        let item = get(queue + head * 8);
        let facts = item & 63;
        let first = item >> 8;
        let mut action = 1u64;
        while action <= count {
            let at = d + 512 + action * 16;
            let need = get(at);
            let add = get(at + 8);
            if add < 64 && facts & need == need {
                let next = facts | add;
                let bit = 1u64 << next;
                if seen & bit == 0 {
                    let step = if head == 0 { action } else { first };
                    if next & goal == goal {
                        return step;
                    }
                    if tail >= 64 {
                        return 0;
                    }
                    seen = seen | bit;
                    set(queue + tail * 8, next | (step << 8));
                    tail = tail + 1;
                }
            }
            action = action + 1;
        }
        head = head + 1;
    }
    0
}
