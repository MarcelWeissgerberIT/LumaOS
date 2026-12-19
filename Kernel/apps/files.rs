//! Dateiansicht im eigenen Prozess. Nur Eintragsnummer und Name verlassen
//! die App, Zugriffsrechte und aktuelle Ordner verwaltet der Kernel.
use super::*;
// Die Suche verwendet nur die bereits angezeigte Liste im eigenen Adressraum.
const FIND: u64 = 14;
fn fold(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn contains(text: u64, query: u64, len: u64) -> bool {
    let size = min(string(text), 15);
    let mut i = 0u64;
    while i + len <= size {
        let mut j = 0u64;
        while j < len && fold(byte(text + i + j)) == fold(byte(query + j)) {
            j = j + 1;
        }
        if j == len {
            return true;
        }
        i = i + 1;
    }
    false
}
fn title(op: u64) -> u64 {
    match op {
        MKFILE => ptr!(b"+ Datei\0"),
        MKDIR => ptr!(b"+ Ordner\0"),
        RENAME => ptr!(b"Umbenennen\0"),
        COPY => ptr!(b"Kopieren\0"),
        CUT => ptr!(b"Ausschneiden\0"),
        PASTE => ptr!(b"Einfuegen\0"),
        REMOVE => ptr!(b"Loeschen\0"),
        _ => ptr!(b"Oeffnen\0"),
    }
}
fn shortcut(k: u64) -> u64 {
    match k {
        110 => MKFILE,
        111 => MKDIR,
        114 => RENAME,
        99 => COPY,
        120 => CUT,
        118 => PASTE,
        102 => FIND,
        127 => REMOVE,
        8 => UP,
        13 => OPEN,
        _ => 0,
    }
}
fn message(status: u64) -> u64 {
    match status {
        1 => ptr!(b"Fertig\0"),
        2 => ptr!(b"Name oder Ziel pruefen.\0"),
        3 => ptr!(b"Zuerst Text speichern.\0"),
        4 => ptr!(b"Kopie bereit.\0"),
        5 => ptr!(b"Im Ziel einfuegen.\0"),
        6 => ptr!(b"Ordner ist nicht leer.\0"),
        7 => ptr!(b"Reservierter Eintrag.\0"),
        8 => ptr!(b"Kein Treffer.\0"),
        9 => ptr!(b"Treffer. F sucht weiter.\0"),
        _ => ptr!(b"Auswahl mit Pfeiltasten\0"),
    }
}
fn entry(ui: &App, i: u64) -> u64 {
    ui.d + 12288 + ITEM_BYTES * i
}
pub fn update(ui: &App) {
    let count = get(ui.d + COUNT);
    let s = ui.s;
    let foot = ui.h - 64;
    let name = ui.d + NEWNAME;
    let rows = div(foot - 118, 32);
    let mut index = min(get(s), if count == 0 { 0u64 } else { count - 1 });
    let mut mode = get(s + 8);
    let mut len = get(s + 16);
    let mut status = get(s + 24);
    let mut start = get(s + 32);
    let clip = get(ui.d + CLIP);
    if ui.ev == REPLY {
        status = ui.a;
        if ui.b != 0 {
            index = 0;
            start = 0;
        }
        mode = 0;
        len = 0;
    } else if mode != 0 {
        if ui.key(27) || ui.hit(ui.w - 272, foot, 112, 40) {
            mode = 0;
            len = 0;
            status = 0;
        } else if ui.key(13) || ui.hit(ui.w - 150, foot, 128, 40) {
            if mode == FIND && len > 0 {
                let mut j = 0u64;
                while j < len {
                    put(s + 64 + j, byte(name + j));
                    j = j + 1;
                }
                set(s + 48, len);
                status = 8;
                let mut n = index;
                let mut left = count;
                while left > 0 {
                    n = if n + 1 < count { n + 1 } else { 0u64 };
                    let item = entry(ui, n);
                    if (n != 0 || get(item + 16) == 0) && contains(item, name, len) {
                        index = n;
                        status = 9;
                        break;
                    }
                    left = left - 1;
                }
                mode = 0;
                len = 0;
            } else if mode == REMOVE || len > 0 {
                ui.request(mode, index, len);
            }
        } else if mode != REMOVE && ui.ev == KEY {
            if get(s + 40) != 0 && ui.a >= 32 && ui.a <= 126 {
                len = 0;
            }
            set(s + 40, 0);
            if ui.a == 8 && len > 0 {
                len = len - 1;
                put(name + len, 0);
            } else if ui.a >= 32 && ui.a <= 126 && len < 15 {
                put(name + len, ui.a);
                len = len + 1;
            }
        }
    } else {
        let mut op = 0u64;
        if ui.ev == KEY {
            if ui.a == 141 && index > 0 {
                index = index - 1;
            }
            if ui.a == 143 && index + 1 < count {
                index = index + 1;
            }
            op = shortcut(ui.a);
        } else if ui.hit(ui.w - 256, 68, 72, 30) {
            op = FIND;
        } else if ui.hit(22, 108, 174, 308) {
            op = MKFILE + div(ui.b - 108, 44);
        } else if ui.hit(ui.w - 151, foot, 128, 40) {
            op = OPEN;
        } else if ui.hit(208, 108, ui.w - 230, rows * 32) {
            let n = start + div(ui.b - 108, 32);
            if n < count {
                if index == n {
                    op = OPEN;
                }
                index = n;
            }
        } else if ui.hit(ui.w - 245, foot, 84, 40) {
            if ui.a < ui.w - 203 && index > 0 {
                index = index - 1;
            } else if ui.a >= ui.w - 203 && index + 1 < count {
                index = index + 1;
            }
        }
        if op != 0 {
            status = 0;
            if index == 0 && (op == RENAME || op == CUT || op == COPY || op == REMOVE) {
                status = 7;
            } else if op == MKDIR
                || op == FIND
                || op == MKFILE
                || op == RENAME
                || op == REMOVE
                || (op == PASTE && clip == COPY)
            {
                mode = op;
                len = 0;
                set(s + 40, 0);
                if op == PASTE || op == RENAME || op == FIND {
                    let source = if op == FIND {
                        s + 64
                    } else if op == PASTE {
                        ui.d + NAME + 32
                    } else {
                        entry(ui, index)
                    };
                    len = if op == FIND {
                        get(s + 48)
                    } else {
                        min(string(source), 15)
                    };
                    set(s + 40, 1);
                    let mut j = 0u64;
                    while j < len {
                        put(name + j, byte(source + j));
                        j = j + 1;
                    }
                }
            } else {
                ui.request(op, index, 0);
            }
        }
    }
    if index < start {
        start = index;
    }
    if index >= start + rows {
        start = index + 1 - rows;
    }
    set(ui.d + MODAL, mode);
    set(s, index);
    set(s + 8, mode);
    set(s + 16, len);
    set(s + 24, status);
    set(s + 32, start);
    if ui.ev != DRAW {
        return;
    }
    label!(ui, 24, 76, MINT, b"LumaFS  /\0");
    ui.label(156, 76, WHITE, ui.d + NAME);
    ui.panel(
        ui.w - 256,
        68,
        72,
        30,
        7,
        if mode == FIND { LINE } else { LIT },
    );
    label!(ui, ui.w - 250, 76, MINT, b"Suche\0");
    ui.num(ui.w - 178, 76, SOFT, index + 1);
    label!(ui, ui.w - 138, 76, SOFT, b"von\0");
    ui.num(ui.w - 88, 76, SOFT, count);
    let mut i = 0u64;
    while i < 7 {
        let op = i + MKFILE;
        let y = 108 + i * 44;
        ui.panel(
            22,
            y,
            174,
            40,
            9,
            if mode == op || (op == PASTE && clip != 0) {
                LINE
            } else {
                LIT
            },
        );
        ui.label(
            36,
            y + 13,
            if op == REMOVE { PEACH } else { WHITE },
            title(op),
        );
        i = i + 1;
    }
    i = 0;
    while i < rows && i + start < count {
        let n = i + start;
        let y = 108 + i * 32;
        let item = entry(ui, n);
        if n == index {
            ui.panel(208, y, ui.w - 230, 30, 7, LINE);
        }
        let folder = get(item + 16) != 0;
        ui.label(219, y + 8, if folder { PEACH } else { WHITE }, item);
        if folder {
            label!(ui, ui.w - 160, y + 8, MINT, b"Ordner\0");
        } else {
            let bytes = get(item + 24);
            if bytes >= 1048576 {
                ui.num(ui.w - 160, y + 8, MINT, bytes >> 20);
                label!(ui, ui.w - 98, y + 8, SOFT, b"MiB\0");
            } else if bytes >= 10000 {
                ui.num(ui.w - 160, y + 8, SOFT, bytes >> 10);
                label!(ui, ui.w - 98, y + 8, SOFT, b"KiB\0");
            } else {
                ui.num(ui.w - 160, y + 8, SOFT, bytes);
                ui.label(
                    ui.w - 98,
                    y + 8,
                    SOFT,
                    if bytes == 1 {
                        ptr!(b"Byte\0")
                    } else {
                        ptr!(b"Bytes\0")
                    },
                );
            }
        }
        i = i + 1;
    }
    if mode != 0 {
        ui.panel(20, foot - 6, ui.w - 40, 53, 10, INK);
        if mode == REMOVE {
            label!(ui, 32, foot + 14, PEACH, b"Wirklich loeschen?\0");
        } else {
            if mode == FIND {
                label!(ui, 32, foot + 14, MINT, b"Suche\0");
            } else {
                label!(ui, 32, foot + 14, SOFT, b"Name\0");
            }
            if get(s + 40) != 0 {
                ui.panel(101, foot + 10, len * 12 + 4, 22, 0, LINE);
            }
            ui.text(103, foot + 14, WHITE, name, len);
            ui.panel(103 + 12 * len, foot + 12, 2, 18, 0, PEACH);
        }
        ui.button(ui.w - 272, foot, 112, ptr!(b"Abbruch\0"), false);
        ui.button(
            ui.w - 150,
            foot,
            128,
            if mode == REMOVE {
                ptr!(b"Loeschen\0")
            } else {
                ptr!(b"OK\0")
            },
            true,
        );
    } else {
        ui.label(
            24,
            foot + 13,
            if status == 2 || status == 3 || status == 6 || status == 7 || status == 8 {
                PEACH
            } else {
                SOFT
            },
            message(status),
        );
        ui.button(ui.w - 245, foot, 38, ptr!(b"^\0"), false);
        ui.button(ui.w - 203, foot, 38, ptr!(b"v\0"), false);
        ui.button(ui.w - 151, foot, 128, title(OPEN), true);
    }
}
