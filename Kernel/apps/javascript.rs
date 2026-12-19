//! Kleiner JavaScript-Interpreter im EL0-Browser. Das einzige beobachtbare
//! Ergebnis sind neue Textknoten und Klickbindungen im aktuellen Dokument.
//! Die Quelle bleibt unverändert. Kein Codegenerator, kein Hostaufruf.
use super::*;
#[path = "javascript/parser.rs"]
mod parser;
#[path = "javascript/values.rs"]
mod values;

// Private Belegung der ersten Seite ab Byte 512. Angaben relativ zu ui.d.
// Bindungen enthalten nur Namen als Quellbereiche und typisierte Werte.
const STATE: u64 = 512;
const VARS: u64 = 520;
const NODES: u64 = 528;
const SCRIPTS: u64 = 536;
const VAR: u64 = 576; // 24 * 32
const DOM: u64 = 1344; // 16 * 64
const SCRIPT: u64 = 2368; // 16 * 16
const LIVE: u64 = 4096 + 1280; // 2816 Byte bis Seite 2
const TMP: u64 = 20480; // Zeichenpuffer während eines KEY/CLICK-Ereignisses
const PACK: u64 = 28672; // 4096 Byte bis zum Ende der letzten privaten Seite
const LIMIT: u64 = 512;

const IDLE: u64 = 0;
const ON: u64 = 1;
const ERROR: u64 = 2;
const BUDGET: u64 = 3;
const SPACE: u64 = 4;
const EMPTY: u64 = 5;

// Zahlen sind mit +10^9 verschobene ganze Zahlen. Jeder andere Typ hat
// eine disjunkte Darstellung. Skripte sehen weder Adressen noch Indizes.
const ZERO: u64 = 1000000000;
const FALSE: u64 = 2 * ZERO + 1;
const TRUE: u64 = FALSE + 1;
const NODE: u64 = 1u64 << 61;
const STR: u64 = 1u64 << 62;
const MASK: u64 = 0xffffffff;
const UNSET: u64 = 1u64 << 60;
fn text(p: u64, n: u64) -> u64 {
    STR | (n << 32) | p
}
fn size(v: u64) -> u64 {
    (v >> 32) & 65535
}
fn same(a: u64, n: u64, b: u64, m: u64) -> bool {
    if n != m {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if byte(a + i) != byte(b + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn wipe(mut p: u64, end: u64) {
    while p < end {
        set(p, 0);
        p = p + 8;
    }
}
pub(super) fn reset(ui: &App) {
    wipe(ui.d + STATE, ui.d + 4096);
    wipe(ui.d + LIVE, ui.d + FIELD);
}
fn allowed(ui: &App) -> bool {
    let code = get(ui.s + STATUS_CODE);
    if get(ui.s + SIZE) == 0 {
        return false;
    }
    if code == LOCAL_FILE {
        return true;
    }
    if code != 200 {
        return false;
    }
    // Verbindungsstatus gilt für die geladene Adresse. Eine eingetippte
    // Adresse oder vorgemerkte Navigation ist keine Freigabe.
    let site = ui.d + FIELD + URL_LIMIT;
    let n = get(ui.s + CURRENT);
    (n > 7 && eq(site, 7, ptr!(b"http://\0")) && get(ui.d + TLS_OK) == 0)
        || (n > 8 && eq(site, 8, ptr!(b"https://\0")) && get(ui.d + TLS_OK) == 1)
}
pub(super) fn badge(ui: &App) -> bool {
    if !allowed(ui) {
        return false;
    }
    let state = get(ui.d + STATE);
    let label = match state {
        IDLE => ptr!(b"F7 JS aus\0"),
        ON => ptr!(b"F7 JS an\0"),
        BUDGET => ptr!(b"JS Zeitlimit\0"),
        SPACE => ptr!(b"JS Grenze\0"),
        EMPTY => ptr!(b"Kein Inline-JS\0"),
        _ => ptr!(b"JS blockiert\0"),
    };
    ui.panel(ui.w - 228, ui.h - 45, 205, 32, 12, INK);
    ui.panel(
        ui.w - 217,
        ui.h - 33,
        8,
        8,
        4,
        if state == ON {
            MINT
        } else if state == IDLE {
            LINE
        } else {
            0xc8612e
        },
    );
    ui.text(ui.w - 202, ui.h - 36, WHITE, label, string(label));
    true
}

// Raw-Text endet nur am zugehörigen End-Tag. Insbesondere darf ein '<'
// in einem Vergleich weder fremde Tags öffnen noch das Skript verlängern.
pub(super) fn close(mut p: u64, end: u64, name: u64, n: u64) -> u64 {
    while p + 2 + n < end {
        if byte(p) == 60 && byte(p + 1) == 47 && eq(p + 2, n, name) {
            let mut j = p + 2 + n;
            while j < end && space(byte(j)) {
                j = j + 1;
            }
            if j < end && byte(j) == 62 {
                return p;
            }
        }
        p = p + 1;
    }
    end
}
pub(super) fn script(ui: &App, mut at: u64, stop: u64, start: u64, end: u64) {
    while at < stop && space(byte(at)) {
        at = at + 1;
    }
    // Nur ein nacktes script-Tag oder ein eindeutiger klassischer MIME-Typ.
    // Jedes weitere Attribut (insbesondere src) schließt den Block aus.
    if at != stop
        && !eq(at, stop - at, ptr!(b"type=\"text/javascript\"\0"))
        && !eq(at, stop - at, ptr!(b"type='text/javascript'\0"))
    {
        return;
    }
    let i = get(ui.d + SCRIPTS);
    if i >= 16 {
        set(ui.d + STATE, SPACE);
        return;
    }
    set(ui.d + SCRIPT + i * 16, start);
    set(ui.d + SCRIPT + i * 16 + 8, end);
    set(ui.d + SCRIPTS, i + 1);
}

// Nur explizit mit id benannte Blattelemente. Weder Linkziele noch
// Metadaten noch Skripttexte werden über die Textschnittstelle erreichbar.
pub(super) fn element(ui: &App, tag: u64, n: u64, attrs: u64, stop: u64, start: u64, end: u64) {
    let button = eq(tag, n, ptr!(b"button\0"));
    if !(button
        || eq(tag, n, ptr!(b"p\0"))
        || eq(tag, n, ptr!(b"span\0"))
        || eq(tag, n, ptr!(b"div\0"))
        || eq(tag, n, ptr!(b"output\0"))
        || eq(tag, n, ptr!(b"strong\0"))
        || (n == 2 && (byte(tag) | 32) == 104 && byte(tag + 1) >= 49 && byte(tag + 1) <= 54))
    {
        return;
    }
    let id = attr(ui.d + BODY, attrs, stop, ptr!(b"id\0"));
    if id == 0 || id >> 16 > 64 {
        return;
    }
    let mut last = start;
    while last < end && byte(last) != 60 {
        last = last + 1;
    }
    if last + 2 + n >= end || byte(last + 1) != 47 || byte(last + 2 + n) != 62 {
        return;
    }
    let mut k = 0u64;
    while k < n {
        if byte(tag + k) | 32 != byte(last + 2 + k) | 32 {
            return;
        }
        k = k + 1;
    }
    let i = get(ui.d + NODES);
    if i >= 16 {
        set(ui.d + STATE, SPACE);
        return;
    }
    let node = ui.d + DOM + i * 64;
    set(node, id);
    set(node + 8, start);
    set(node + 16, last);
    set(node + 24, UNSET);
    set(node + 32, if button { 1 } else { 0 });
    set(ui.d + NODES, i + 1);
}

// Nur Daten an den Zeilenumbruch übergeben. Neue '<', '&' etc. gelangen
// nie in den HTML-Parser. Eine Bindung ist ein kleiner Index, kein Ziel-URL.
pub(super) fn paint(ui: &App, line: &mut Layout, p: u64) -> u64 {
    if get(ui.d + STATE) != ON {
        return p;
    }
    let mut i = 0u64;
    while i < get(ui.d + NODES) {
        let node = ui.d + DOM + i * 64;
        if get(node + 8) == p {
            let value = get(node + 24);
            let button = get(node + 40) != 0;
            if button {
                line.flush(ui);
                line.link = i + 1;
                line.push(ui, 91);
                line.push(ui, 32);
            }
            if value != UNSET {
                let mut j = 0u64;
                while j < size(value) {
                    line.push(ui, byte((value & MASK) + j));
                    j = j + 1;
                }
            } else if button {
                let mut j = p;
                let end = get(node + 16);
                while j < end {
                    let e = if byte(j) == 38 { entity(j, end) } else { 0u64 };
                    line.push(ui, if e != 0 { e & 255 } else { byte(j) });
                    j = j + 1 + (e >> 8);
                }
            }
            if button {
                line.push(ui, 32);
                line.push(ui, 93);
                line.flush(ui);
                line.link = 0;
            }
            if value != UNSET || button {
                return get(node + 16);
            }
            return p;
        }
        i = i + 1;
    }
    p
}

struct Engine {
    d: u64,
    p: u64,
    start: u64,
    end: u64,
    tok: u64,
    fuel: u64,
    mem: u64,
    err: u64,
}
impl Engine {
    fn fail(&mut self, code: u64) -> u64 {
        if self.err == 0 {
            self.err = code;
        }
        self.tok = 0;
        ZERO
    }
    fn tick(&mut self, n: u64) -> bool {
        if self.fuel < n {
            self.fail(BUDGET);
            return false;
        }
        self.fuel = self.fuel - n;
        self.err == 0
    }
    fn range(&mut self, start: u64, end: u64) {
        if start < self.d + BODY || start > end || end > self.d + BODY + BODY_LIMIT {
            self.fail(ERROR);
            return;
        }
        self.end = end;
        self.seek(start);
        while self.err == 0 && self.tok != 0 {
            self.statement(0, true);
        }
    }
    fn commit(&mut self) {
        // Bisherige Strings bleiben gültig, bis alle noch lebenden Werte
        // in der Zwischenablage liegen. Danach atomarer Austausch je Ereignis.
        let mut used = 0u64;
        let vars = get(self.d + VARS);
        let mut i = 0u64;
        while i < vars + get(self.d + NODES) {
            let loc = if i < vars {
                self.d + VAR + i * 32 + 16
            } else {
                self.d + DOM + (i - vars) * 64 + 24
            };
            let v = get(loc);
            if v >= STR {
                let n = size(v);
                if n > LIMIT || used + n > FIELD - LIVE {
                    self.fail(SPACE);
                    return;
                }
                copy(self.d + PACK + used, v & MASK, n);
                set(loc, text(self.d + LIVE + used, n));
                used = used + n;
            }
            i = i + 1;
        }
        wipe(self.d + LIVE, self.d + FIELD);
        copy(self.d + LIVE, self.d + PACK, used);
    }
}
pub(super) fn run(ui: &App, button: u64) {
    if !allowed(ui) || get(ui.s + EDIT) != 0 {
        return;
    }
    let d = ui.d;
    let mut js = Engine {
        d,
        p: 0,
        start: 0,
        end: 0,
        tok: 0,
        fuel: 65536,
        mem: 0,
        err: 0,
    };
    if button == 0 {
        let was = get(d + STATE);
        reset(ui);
        if was == ON {
            return;
        }
        layout(ui, 0, 0, 1);
        if get(d + STATE) != 0 {
            js.fail(get(d + STATE));
        }
        let count = get(d + SCRIPTS);
        if count == 0 {
            js.fail(EMPTY);
        }
        let mut i = 0u64;
        while i < count && js.err == 0 {
            js.range(get(d + SCRIPT + 16 * i), get(d + SCRIPT + 16 * i + 8));
            i = i + 1;
        }
    } else {
        if get(d + STATE) != ON || button > get(d + NODES) {
            return;
        }
        let node = d + DOM + (button - 1) * 64;
        if get(node + 40) == 0 {
            return;
        }
        let globals = get(d + VARS);
        js.range(get(node + 40), get(node + 48));
        set(d + VARS, globals);
        // Ein Klick kann die Seite verkürzen. Vor dem nächsten Zeichnen
        // die Scrollposition an die neue Zeilenzahl anpassen.
        set(ui.s + 128, 0);
    }
    if js.err == 0 {
        js.commit();
    }
    if js.err != 0 {
        reset(ui);
        set(d + STATE, js.err);
    } else {
        set(d + STATE, ON);
    }
    wipe(d + TMP, d + 32768);
}

const IDENT: u64 = 256;
const NUMBER_TOKEN: u64 = 257;
const STRING_TOKEN: u64 = 258;
const EQ: u64 = 259;
const NE: u64 = 260;
const STRICT_EQ: u64 = 261;
const STRICT_NE: u64 = 262;
const LE: u64 = 263;
const GE: u64 = 264;
const AND: u64 = 265;
const OR: u64 = 266;
const ADD: u64 = 267;
const SUB: u64 = 268;
const INC: u64 = 269;
const DEC: u64 = 270;
const ARROW: u64 = 271;
