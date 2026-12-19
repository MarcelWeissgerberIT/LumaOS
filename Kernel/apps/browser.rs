//! EL0-Textbrowser. Die Seiten 3 und 4 bilden zusammen ein Dokument.
//! Die sichtbaren Zeilen speichern nur Offsets in diesem Dokument.
//! Inline-Skripte nur nach F7. Kein automatischer Abruf weiterer Ressourcen.
use super::*;
#[path = "javascript.rs"]
mod javascript;

const EDIT_LEN: u64 = 0;
const SIZE: u64 = 8;
const STATUS_CODE: u64 = 16;
const SCROLL: u64 = 24;
const LAST: u64 = 32;
// 0 geladene Adresse, 1 Eingabe, 2 Linkvorschau, 3 Verlaufsvorschau.
const EDIT: u64 = 40;
const CURRENT: u64 = 48;
const DEPTH: u64 = 56;
const BACK: u64 = 64;
const HISTORY: u64 = 72;
const ROWS: u64 = 256;
const LINE_BUF: u64 = 1024;
const TOP: u64 = 154;
const STEP: u64 = 24;
const FIELD: u64 = 8192;
const BODY: u64 = 12288;

fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        put(dst + i, byte(src + i));
        i = i + 1;
    }
}
fn eq(src: u64, n: u64, word: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        let c = byte(src + i);
        if byte(word + i) == 0 || byte(word + i) != if c >= 65 && c <= 90 { c + 32 } else { c } {
            return false;
        }
        i = i + 1;
    }
    byte(word + i) == 0
}
fn space(c: u64) -> bool {
    c <= 32
}
fn quote(c: u64) -> bool {
    c == 34 || c == 39
}

// Attribute mit oder ohne Anführungszeichen. Das Ende des Tags ist exklusiv.
fn attr(body: u64, mut p: u64, end: u64, name: u64) -> u64 {
    while p < end {
        while p < end && space(byte(p)) {
            p = p + 1;
        }
        let key = p;
        while p < end && !space(byte(p)) && byte(p) != 61 {
            p = p + 1;
        }
        let link = eq(key, p - key, name);
        while p < end && space(byte(p)) {
            p = p + 1;
        }
        if p < end && byte(p) == 61 {
            p = p + 1;
            while p < end && space(byte(p)) {
                p = p + 1;
            }
            let q = if p < end && quote(byte(p)) {
                let c = byte(p);
                p = p + 1;
                c
            } else {
                0u64
            };
            let start = p;
            while p < end && if q > 0 { byte(p) != q } else { !space(byte(p)) } {
                p = p + 1;
            }
            if link && p > start && p - start <= URL_LIMIT && (q == 0 || p < end) {
                return ((p - start) << 16) | (start - body);
            }
            if q != 0 && p < end {
                p = p + 1;
            }
        }
        if p == key {
            break;
        }
    }
    0
}

struct Layout {
    row: u64,
    cols: u64,
    rows: u64,
    skip: u64,
    n: u64,
    word: u64,
    heading: u64,
    link: u64,
    gap: bool,
}
impl Layout {
    fn emit(&mut self, ui: &App, n: u64) {
        if n > 0 && self.row >= self.skip && self.row - self.skip < self.rows {
            let line = self.row - self.skip;
            let y = TOP + line * STEP;
            let ink = if self.link != 0 {
                MINT
            } else if self.heading == 1 {
                PEACH
            } else if self.heading == 2 {
                SOFT
            } else {
                WHITE
            };
            ui.text(30, y, ink, ui.s + LINE_BUF, n);
            if self.link != 0 {
                set(ui.s + ROWS + line * 8, self.link | (n << 32));
                ui.panel(30, y + 17, n * 12 - 2, 1, 0, LINE);
            }
        }
        self.row = self.row + 1;
    }
    fn flush(&mut self, ui: &App) {
        if self.n > 0 {
            self.emit(ui, self.n);
        }
        self.n = 0;
        self.word = 0;
        self.gap = false;
    }
    fn push(&mut self, ui: &App, c: u64) {
        if space(c) {
            self.gap = self.n > 0;
            return;
        }
        if self.gap && self.n + 1 >= self.cols {
            self.flush(ui);
        }
        if self.gap {
            put(ui.s + LINE_BUF + self.n, 32);
            self.n = self.n + 1;
            self.word = self.n;
            self.gap = false;
        }
        if self.n >= self.cols {
            if self.word > 0 {
                self.emit(ui, self.word - 1);
                self.n = self.n - self.word;
                copy(ui.s + LINE_BUF, ui.s + LINE_BUF + self.word, self.n);
                self.word = 0;
            } else {
                self.flush(ui);
            }
        }
        put(ui.s + LINE_BUF + self.n, if c < 127 { c } else { 63 });
        self.n = self.n + 1;
    }
}
fn entity(p: u64, end: u64) -> u64 {
    let mut i = p + 1;
    while i < end && i - p <= 6 && byte(i) != 59 {
        i = i + 1;
    }
    if i >= end || byte(i) != 59 {
        return 0;
    }
    let n = i - p - 1;
    let c = if eq(p + 1, n, ptr!(b"amp\0")) {
        38u64
    } else if eq(p + 1, n, ptr!(b"lt\0")) {
        60
    } else if eq(p + 1, n, ptr!(b"gt\0")) {
        62
    } else if eq(p + 1, n, ptr!(b"quot\0")) {
        34
    } else if eq(p + 1, n, ptr!(b"nbsp\0")) {
        32
    } else if eq(p + 1, n, ptr!(b"apos\0")) || eq(p + 1, n, ptr!(b"#39\0")) {
        39
    } else {
        return 0;
    };
    ((i - p) << 8) | c
}

fn layout(ui: &App, skip: u64, rows: u64, scan: bool) -> u64 {
    let body = ui.d + BODY;
    let end = body + min(get(ui.s + SIZE), BODY_LIMIT);
    let mut p = body;
    let mut hide = 0u64;
    let mut line = Layout {
        row: 0,
        cols: div(ui.w - 60, 12),
        rows,
        skip,
        n: 0,
        word: 0,
        heading: 0,
        link: 0,
        gap: false,
    };
    let mut i = 0u64;
    while i < rows {
        set(ui.s + ROWS + i * 8, 0);
        i = i + 1;
    }
    while p < end {
        let mut c = byte(p);
        if c == 60 && p + 1 < end && !space(byte(p + 1)) {
            if end - p >= 4 && eq(p, 4, ptr!(b"<!--\0")) {
                p = p + 4;
                while p + 2 < end && !eq(p, 3, ptr!(b"-->\0")) {
                    p = p + 1;
                }
                p = min(end, p + 3);
                continue;
            }
            p = p + 1;
            let close = byte(p) == 47;
            if close {
                p = p + 1;
            }
            let start = p;
            while p < end && !space(byte(p)) && byte(p) != 62 && byte(p) != 47 {
                p = p + 1;
            }
            let n = p - start;
            let attrs = p;
            let mut q = 0u64;
            while p < end {
                let b = byte(p);
                if q == 0 && b == 62 {
                    break;
                }
                if q == 0 && quote(b) {
                    q = b;
                } else if q == b {
                    q = 0;
                }
                p = p + 1;
            }
            if p == end {
                break;
            }
            let stop = p;
            p = p + 1;
            // Derselbe Tokenstrom dient dem Zeichnen und dem Aufbau des
            // kleinen DOM. Skriptquellen sind ausschließlich rohe Textbereiche.
            if !close {
                let script = eq(start, n, ptr!(b"script\0"));
                let raw = if script {
                    ptr!(b"script\0")
                } else if eq(start, n, ptr!(b"style\0")) {
                    ptr!(b"style\0")
                } else if eq(start, n, ptr!(b"title\0")) {
                    ptr!(b"title\0")
                } else if eq(start, n, ptr!(b"textarea\0")) {
                    ptr!(b"textarea\0")
                } else if eq(start, n, ptr!(b"noscript\0")) {
                    ptr!(b"noscript\0")
                } else if eq(start, n, ptr!(b"iframe\0")) {
                    ptr!(b"iframe\0")
                } else if eq(start, n, ptr!(b"template\0")) {
                    ptr!(b"template\0")
                } else if eq(start, n, ptr!(b"xmp\0")) {
                    ptr!(b"xmp\0")
                } else if eq(start, n, ptr!(b"noembed\0")) {
                    ptr!(b"noembed\0")
                } else if eq(start, n, ptr!(b"noframes\0")) {
                    ptr!(b"noframes\0")
                } else {
                    0u64
                };
                if eq(start, n, ptr!(b"plaintext\0")) {
                    break;
                }
                if raw != 0 {
                    let last = javascript::close(p, end, raw, n);
                    if last == end {
                        break;
                    }
                    if scan && script {
                        javascript::script(ui, attrs, stop, p, last);
                    }
                    p = last + 2 + n;
                    while p < end && byte(p) != 62 {
                        p = p + 1;
                    }
                    p = min(end, p + 1);
                    continue;
                }
            }
            if eq(start, n, ptr!(b"head\0")) {
                hide = if close { 0 } else { 1 };
            } else if hide != 0 {
                continue;
            } else if eq(start, n, ptr!(b"a\0")) {
                line.flush(ui);
                line.link = if close {
                    0
                } else {
                    attr(body, attrs, stop, ptr!(b"href\0"))
                };
            } else if n == 2
                && (byte(start) | 32) == 104
                && byte(start + 1) >= 49
                && byte(start + 1) <= 54
            {
                line.flush(ui);
                if !close && line.row > 0 {
                    line.row = line.row + 1;
                }
                line.heading = if close {
                    0
                } else if byte(start + 1) == 49 {
                    1
                } else {
                    2
                };
            } else if eq(start, n, ptr!(b"p\0"))
                || eq(start, n, ptr!(b"br\0"))
                || eq(start, n, ptr!(b"div\0"))
                || eq(start, n, ptr!(b"li\0"))
                || eq(start, n, ptr!(b"tr\0"))
                || eq(start, n, ptr!(b"hr\0"))
            {
                line.flush(ui);
            }
            if !close && hide == 0 && line.link == 0 {
                if scan {
                    javascript::element(ui, start, n, attrs, stop, p, end);
                } else {
                    p = javascript::paint(ui, &mut line, p);
                }
            }
            continue;
        }
        if hide == 0 {
            if c == 38 {
                let e = entity(p, end);
                if e != 0 {
                    c = e & 255;
                    p = p + (e >> 8);
                }
            }
            if c < 128 || c >= 192 {
                line.push(ui, c);
            }
        }
        p = p + 1;
    }
    line.flush(ui);
    line.row
}
fn address(ui: &App, p: u64, n: u64) {
    copy(ui.d + FIELD, p, n);
    set(ui.s + EDIT_LEN, n);
}
fn request(ui: &App, n: u64) {
    set(ui.d + LEN, n);
    ui.request(FETCH, 0, n);
}
fn link(ui: &App, meta: u64) {
    let n = (meta >> 16) & 65535;
    let offset = meta & 65535;
    if n == 0 || n > URL_LIMIT || n + offset > get(ui.s + SIZE) || n + offset > BODY_LIMIT {
        return;
    }
    let src = ui.d + BODY + offset;
    let dst = ui.d + FIELD + 3584;
    if n >= 7 && eq(src, 7, ptr!(b"luma://\0")) {
        address(ui, src, n);
        request(ui, n);
        return;
    }
    let base = ui.d + FIELD + URL_LIMIT;
    let mut len = 0u64;
    let active = min(get(ui.s + CURRENT), URL_LIMIT);
    while len < active && byte(base + len) != 35 {
        len = len + 1;
    }
    let mut prefix = 0u64;
    let mut i = 0u64;
    while i < n && byte(src + i) != 58 && byte(src + i) != 47 && byte(src + i) != 63 {
        i = i + 1;
    }
    if i == n || byte(src + i) != 58 {
        if get(ui.s + STATUS_CODE) < 100 || len < 8 || len > URL_LIMIT || byte(src) == 35 {
            return;
        }
        if byte(src) == 47 && n > 1 && byte(src + 1) == 47 {
            return;
        }
        if len >= 8 && eq(base, 8, ptr!(b"https://\0")) {
            prefix = 8;
        } else if eq(base, 7, ptr!(b"http://\0")) {
            prefix = 7;
        } else {
            return;
        }
        while prefix < len && byte(base + prefix) != 47 && byte(base + prefix) != 63 {
            prefix = prefix + 1;
        }
        let authority = prefix;
        if byte(src) != 47 {
            while prefix < len && byte(base + prefix) != 63 {
                prefix = prefix + 1;
            }
            if byte(src) != 63 {
                while prefix > authority && byte(base + prefix - 1) != 47 {
                    prefix = prefix - 1;
                }
            }
        }
        if prefix >= URL_LIMIT || prefix + n > URL_LIMIT {
            return;
        }
        copy(dst, base, prefix);
        if prefix == authority && byte(src) != 47 {
            if prefix + n == URL_LIMIT {
                return;
            }
            put(dst + prefix, 47);
            prefix = prefix + 1;
        }
    }
    i = 0;
    while i < n && byte(src + i) != 35 {
        let e = if byte(src + i) == 38 {
            entity(src + i, src + n)
        } else {
            0u64
        };
        let c = if e != 0 { e & 255 } else { byte(src + i) };
        if c <= 32 || c > 126 || prefix >= URL_LIMIT {
            return;
        }
        put(dst + prefix, c);
        prefix = prefix + 1;
        i = i + 1 + (e >> 8);
    }
    address(ui, dst, prefix);
    set(ui.s + EDIT, 2);
}
fn receive(ui: &App) {
    javascript::reset(ui);
    let d = ui.d + FIELD;
    let s = ui.s;
    let mut depth = get(s + DEPTH);
    let old = get(s + CURRENT);
    let prev = get(s + STATUS_CODE);
    if get(s + BACK) == 0 && old > 0 && old <= URL_LIMIT && prev != LOCAL_FILE {
        if depth == 5 {
            copy(d + 1024, d + 1536, 2048);
            copy(s + HISTORY, s + HISTORY + 8, 32);
            depth = 4;
        }
        copy(d + 1024 + depth * 512, d + 512, old);
        set(s + HISTORY + depth * 8, old);
        depth = depth + 1;
    }
    set(s + DEPTH, depth);
    set(s + BACK, 0);
    if ui.ev == LOAD {
        if ui.b == LOCAL_FILE {
            address(ui, ptr!(b"luma://dokument\0"), 15);
        } else {
            address(ui, ptr!(b"luma://start\0"), 12);
        }
    } else {
        set(s + EDIT_LEN, min(get(ui.d + LEN), URL_LIMIT));
    }
    let n = get(s + EDIT_LEN);
    copy(d + 512, d, n);
    set(s + CURRENT, n);
    set(s + SIZE, min(ui.a, BODY_LIMIT));
    set(s + STATUS_CODE, ui.b);
    set(s + SCROLL, 0);
    set(s + LAST, 0);
    set(s + EDIT, 0);
}
fn draw(ui: &App, rows: u64) {
    let s = ui.s;
    let n = get(s + EDIT_LEN);
    let code = get(s + STATUS_CODE);
    let cols = div(ui.w - 326, 12);
    let start = if n > cols && get(s + EDIT) == 1 {
        n - cols
    } else {
        0u64
    };
    ui.button(20, 70, 72, ptr!(b"<\0"), false);
    ui.button(100, 70, 86, ptr!(b"Start\0"), false);
    ui.panel(194, 70, ui.w - 302, 40, 11, 0x0b1e26);
    ui.text(
        207,
        83,
        if get(s + EDIT) == 0 { SOFT } else { WHITE },
        ui.d + FIELD + start,
        min(n - start, cols),
    );
    ui.button(ui.w - 100, 70, 80, ptr!(b"Los\0"), true);
    if get(s + EDIT) >= 2 && n > cols {
        label!(ui, 30, 123, PEACH, b"Linkziel / Enter zum Laden\0");
        ui.panel(20, 149, ui.w - 40, ui.h - 219, 10, INK);
        ui.wrap(30, 162, ui.d + FIELD, n, rows);
        if n > div(ui.w - 60, 12) * rows {
            label!(
                ui,
                30,
                ui.h - 44,
                PEACH,
                b"Zum Pruefen Fenster vergroessern.\0"
            );
        }
        let mut i = 0u64;
        while i < rows {
            set(s + ROWS + i * 8, 0);
            i = i + 1;
        }
        return;
    } else if get(s + EDIT) != 0 && n >= 8 && eq(ui.d + FIELD, 8, ptr!(b"https://\0")) {
        label!(ui, 30, 123, SOFT, b"Enter zum Laden   /   HTTPS\0");
    } else if get(s + EDIT) != 0 {
        label!(
            ui,
            30,
            123,
            PEACH,
            b"Enter zum Laden   /   HTTP im Klartext\0"
        );
    } else if code == LOCAL_PAGE {
        label!(ui, 30, 123, SOFT, b"Intern   /   LumaOS\0");
    } else if code == LOCAL_FILE {
        label!(ui, 30, 123, MINT, b"LumaFS   /   Lokales Dokument\0");
    } else if code >= 100 && get(ui.d + TLS_OK) == 1 {
        label!(ui, 30, 123, MINT, b"HTTPS       /   TLS 1.3 geprueft\0");
        ui.num(106, 123, MINT, code);
    } else if code >= 100 {
        label!(ui, 30, 123, PEACH, b"HTTP       /   Unverschluesselt\0");
        ui.num(94, 123, PEACH, code);
    } else {
        label!(ui, 30, 123, PEACH, b"Seite nicht geladen\0");
    }
    let mut off = get(s + SCROLL);
    let resized = get(s + 128) != ui.w || get(s + 136) != ui.h;
    if resized && off != 0 {
        let needed = layout(ui, 0, 0, false);
        off = min(off, if needed > rows { needed - rows } else { 0 });
        set(s + SCROLL, off);
    }
    set(s + 128, ui.w);
    set(s + 136, ui.h);
    let total = layout(ui, off, rows, false);
    if total == 0 {
        ui.label(
            30,
            TOP,
            WHITE,
            match code {
                1 => ptr!(b"Offline. Mit Netzwerk neu starten.\0"),
                2 => ptr!(b"Adresse ungueltig oder unbekannt.\0"),
                3 => ptr!(b"Name nicht aufgeloest.\0"),
                4 => ptr!(b"Verbindung fehlgeschlagen oder Zeitlimit.\0"),
                5 => ptr!(b"Ungueltige Antwort.\0"),
                6 => ptr!(b"Seite groesser als 8192 Byte.\0"),
                7 => ptr!(b"Format oder Protokoll nicht unterstuetzt.\0"),
                10 => ptr!(b"TLS-Ziel oder Zertifikat fehlt.\0"),
                11 => ptr!(b"TLS-Verbindung fehlgeschlagen.\0"),
                12 => ptr!(b"TLS erfordert VirtIO-Ethernet.\0"),
                _ => ptr!(b"Kein lesbarer Inhalt.\0"),
            },
        );
    }
    let last = if total > rows { total - rows } else { 0u64 };
    set(s + LAST, last);
    ui.panel(26, ui.h - 60, ui.w - 52, 1, 0, LINE);
    ui.label(
        30,
        ui.h - 36,
        MINT,
        match get(ui.d + NETWORK) {
            1 => ptr!(b"Ethernet\0"),
            2 => ptr!(b"WLAN\0"),
            _ => ptr!(b"Offline\0"),
        },
    );
    let js = javascript::badge(ui);
    if last > 0 {
        label!(ui, 170, ui.h - 36, SOFT, b"Zeile\0");
        ui.num(248, ui.h - 36, WHITE, min(off, last) + 1);
        if !js {
            label!(ui, ui.w - 210, ui.h - 36, SOFT, b"Pfeile zum Lesen\0");
        }
    } else if !js {
        label!(ui, ui.w - 304, ui.h - 36, SOFT, b"Textmodus   /   EL0\0");
    }
}
pub fn update(ui: &App) {
    let s = ui.s;
    let mut n = get(s + EDIT_LEN);
    let rows = div(ui.h - 60 - TOP, STEP);
    let off = get(s + SCROLL);
    if ui.ev == REPLY || ui.ev == LOAD {
        receive(ui);
    } else if ui.ev == DRAW {
        draw(ui, rows);
    } else if ui.key(134) {
        javascript::run(ui, 0);
        set(s + SCROLL, 0);
    } else if ui.hit(100, 70, 86, 40) {
        address(ui, ptr!(b"luma://start\0"), 12);
        request(ui, 12);
    } else if ui.hit(20, 70, 72, 40) || ui.key(140) {
        let depth = get(s + DEPTH);
        if depth > 0 {
            let index = depth - 1;
            let size = get(s + HISTORY + index * 8);
            address(ui, ui.d + FIELD + 1024 + index * 512, size);
            if size >= 7 && eq(ui.d + FIELD, 7, ptr!(b"luma://\0")) {
                set(s + DEPTH, index);
                set(s + BACK, 1);
                request(ui, size);
            } else {
                set(s + EDIT, 3);
            }
        }
    } else if ui.hit(ui.w - 100, 70, 80, 40) || ui.key(13) {
        if get(s + EDIT) >= 2 && n > div(ui.w - 60, 12) * rows {
            return;
        }
        if n > 0 && (get(s + EDIT) != 0 || get(s + STATUS_CODE) != LOCAL_FILE) {
            if get(s + EDIT) == 3 && get(s + DEPTH) > 0 {
                set(s + DEPTH, get(s + DEPTH) - 1);
                set(s + BACK, 1);
            } else if get(s + EDIT) == 0 {
                // Aktualisieren erzeugt keinen weiteren Verlaufseintrag.
                set(s + BACK, 1);
            }
            request(ui, n);
        }
    } else if ui.key(141) && off > 0 {
        set(s + SCROLL, off - 1);
    } else if ui.key(143) {
        set(s + SCROLL, min(off + 1, get(s + LAST)));
    } else if ui.ev == KEY && ui.a >= 32 && ui.a < 127 {
        if get(s + EDIT) != 1 {
            n = 0;
        }
        if n < URL_LIMIT {
            put(ui.d + FIELD + n, ui.a);
            set(s + EDIT_LEN, n + 1);
            set(s + EDIT, 1);
        }
    } else if ui.hit(194, 70, ui.w - 302, 40) || (ui.key(8) && get(s + EDIT) >= 2) {
        address(ui, ui.d + FIELD + URL_LIMIT, get(s + CURRENT));
        set(s + EDIT, 0);
    } else if ui.key(8) && n > 0 {
        set(s + EDIT_LEN, n - 1);
        set(s + EDIT, 1);
    } else if ui.ev == CLICK && ui.b >= TOP && ui.b < TOP + STEP * rows {
        let meta = get(s + ROWS + div(ui.b - TOP, STEP) * 8);
        if meta != 0 && ui.a >= 30 && ui.a < 30 + (meta >> 32) * 12 {
            if (meta & 0xffffffff) < 65536 {
                javascript::run(ui, meta & 65535);
            } else {
                link(ui, meta);
            }
        }
    }
}
