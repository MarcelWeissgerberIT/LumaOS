//! Ein Befehl für eine schreibgeschützte Momentaufnahme von /project.
//! Einzig write und append dürfen per SVC 1001 einen Vorschlag abgeben.
//! Kein externes Programm, keine Interpretation von Skripten oder Git-Hooks.
use super::{byte, equal, length, set, skip, split, sys, valid_text, MAX_FILE, MAX_LINE};

// Ausgerichtete Bereiche relativ zum .bss-Anfang. Die ersten 1025 Bytes
// sind für stdin. Alle Größen und Offsets im Baum werden vor Zugriff geprüft.
const HEADER: u64 = 4608;
const SIZE: u64 = 256;
const TREE: u64 = 4096;
const FILES: u64 = TREE + HEADER;
const WORK: u64 = FILES + 1024 * SIZE;
const INDEX: u64 = WORK + MAX_FILE;
const AUX: u64 = INDEX + MAX_FILE; // 2048 Zeiger oder 1024 Suchpräfixe
const OUTPUT: u64 = AUX + 16384;
const USED: u64 = 2048;
const FAILED: u64 = 2056;
const NUMBER: u64 = 2064;

fn word(p: u64) -> u64 {
    unsafe { *(p as *const u64) }
}
fn store(p: u64, x: u64) {
    unsafe {
        *(p as *mut u64) = x;
    }
}
fn same(a: u64, b: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if byte(a + i) != byte(b + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set(dst + i, byte(src + i));
        i = i + 1;
    }
}
fn flush(m: u64) {
    if word(m + FAILED) != 0 {
        return;
    }
    let n = word(m + USED);
    let mut pos = 0u64;
    while pos < n {
        let sent = sys(64, 1, m + OUTPUT + pos, n - pos);
        if sent == 0 || sent > n - pos {
            store(m + FAILED, 1);
            return;
        }
        pos = pos + sent;
    }
    store(m + USED, 0);
}
fn emit(m: u64, src: u64, n: u64) {
    let mut pos = 0u64;
    while pos < n && word(m + FAILED) == 0 {
        let used = word(m + USED);
        let len = if n - pos < 4096 - used {
            n - pos
        } else {
            4096 - used
        };
        copy(m + OUTPUT + used, src + pos, len);
        store(m + USED, used + len);
        if used + len == 4096 {
            flush(m);
        }
        pos = pos + len;
    }
}
fn text(m: u64, s: u64) {
    emit(m, s, length(s));
}
macro_rules! msg {
    ($m:expr,$s:literal) => {
        text($m, ptr!($s))
    };
}
fn number(m: u64, mut n: u64) {
    let end = m + NUMBER + 24;
    let mut p = end;
    loop {
        let q: u64;
        unsafe {
            asm!("udiv {}, {}, {}",out(reg)q,in(reg)n,in(reg)10u64,options(nostack,nomem));
        }
        p = p - 1;
        set(p, 48 + n - q * 10);
        n = q;
        if n == 0 {
            break;
        }
    }
    emit(m, p, end - p);
}
fn error(m: u64, s: u64) -> u64 {
    msg!(m, b"Fehler: \0");
    text(m, s);
    msg!(m, b"\n\0");
    2
}
fn missing(m: u64) -> u64 {
    error(m, ptr!(b"Pfad nicht freigegeben.\0"))
}
fn invalid(m: u64) -> u64 {
    error(m, ptr!(b"Befehl ungueltig. Hilfe mit help.\0"))
}
fn bad_data(m: u64) -> u64 {
    error(m, ptr!(b"Abbild oder UTF-8-Daten ungueltig.\0"))
}

// SVC 1000 liefert nur die angeforderte Teilansicht, keine Zeiger.
fn fetch(dst: u64, n: u64, off: u64) -> bool {
    let mut pos = 0u64;
    while pos < n {
        let want = if n - pos > 4096 { 4096 } else { n - pos };
        let got = sys(1000, dst + pos, want, off + pos);
        if got == 0 || got > want {
            return false;
        }
        pos = pos + got;
    }
    true
}
fn valid_path(p: u64, n: u64) -> bool {
    if n == 0 || n > 200 {
        return false;
    }
    let mut start = 0u64;
    let mut i = 0u64;
    while i <= n {
        if i == n || byte(p + i) == 47 {
            if start == i
                || (byte(p + start) == 46
                    && (i - start == 1 || (i - start == 2 && byte(p + start + 1) == 46)))
            {
                return false;
            }
            start = i + 1;
        } else {
            let c = byte(p + i);
            if !(c == 46
                || c == 45
                || c == 95
                || (c >= 48 && c <= 57)
                || (c >= 65 && c <= 90)
                || (c >= 97 && c <= 122))
            {
                return false;
            }
        }
        i = i + 1;
    }
    true
}
fn range(at: u64, n: u64, low: u64, high: u64) -> bool {
    n <= MAX_FILE && at >= low && at <= high && n <= high - at
}
fn limit(m: u64) -> u64 {
    m + FILES + word(m + TREE + 8) * SIZE
}
fn safe_field(p: u64, max: u64, multiline: bool) -> bool {
    let mut i = 0u64;
    while i <= max && byte(p + i) != 0 {
        i = i + 1;
    }
    i <= max && valid_text(p, i, multiline)
}
// Tabelle mit linearer Suche bei Kollisionen. Immer mindestens 1024 freie
// Plätze. Vergleiche den gesamten Namen vor jeder Verwendung eines Index.
fn slot(m: u64, path: u64, n: u64) -> u64 {
    let mut i = 0u64;
    let mut h = 0u64;
    while i < n {
        h = h * 131 + byte(path + i);
        i = i + 1;
    }
    loop {
        let p = m + AUX + 8 * (h & 2047);
        let item = word(p);
        if item == 0 || (word(item) == n && same(item + 56, path, n)) {
            return p;
        }
        h = h + 1;
    }
}
fn image(m: u64) -> bool {
    let t = m + TREE;
    if !fetch(t, HEADER, 0)
        || word(t) != 0x4c554d4154524531
        || word(t + 16) > 1
        || word(t + 8) > 1024
    {
        return false;
    }
    let high = word(t + 24);
    let low = HEADER + word(t + 8) * SIZE;
    if high < low || high > 34 * 1024 * 1024 || !fetch(m + FILES, low - HEADER, HEADER) {
        return false;
    }
    if word(t + 16) != 0 {
        if !safe_field(t + 32, 240, false)
            || !safe_field(t + 288, 40, false)
            || !safe_field(t + 352, 4096, true)
        {
            return false;
        }
        let h = t + 288;
        if byte(h) != 0 {
            if length(h) != 40 {
                return false;
            }
            let mut j = 0u64;
            while j < 40 {
                let c = byte(h + j);
                if !(c >= 48 && c <= 57 || c >= 97 && c <= 102 || c >= 65 && c <= 70) {
                    return false;
                }
                j = j + 1;
            }
        }
    }
    let mut d = m + FILES;
    while d < limit(m) {
        let n = word(d);
        let idx = word(d + 32);
        let sz = word(d + 40);
        if !valid_path(d + 56, n)
            || !range(word(d + 8), word(d + 16), low, high)
            || word(d + 24) > 1
            || (idx == 0 && sz != 0)
            || (idx != 0 && !range(idx, sz, low, high))
        {
            return false;
        }
        if word(t + 16) != 0 {
            let x = byte(d + 49);
            let y = byte(d + 48);
            if !(x == 32 || x == 65 || x == 77 || x == 33)
                || !(y == 32 || y == 77 || y == 63 || y == 33)
            {
                return false;
            }
        }
        let p = slot(m, d + 56, n);
        if word(p) != 0 {
            return false;
        }
        store(p, d);
        d = d + SIZE;
    }
    true
}
fn lookup(m: u64, path: u64) -> u64 {
    let n = length(path);
    if !valid_path(path, n) {
        0
    } else {
        word(slot(m, path, n))
    }
}
fn path(m: u64, d: u64) {
    emit(m, d + 56, word(d));
}
fn load(buf: u64, d: u64) -> bool {
    let n = word(d + 16);
    fetch(buf, n, word(d + 8)) && valid_text(buf, n, true)
}

fn list(m: u64, dir: u64, recursive: bool) -> u64 {
    let mut n = length(dir);
    if n > 0 && byte(dir + n - 1) == 47 {
        if n == 1 {
            return missing(m);
        }
        n = n - 1;
    }
    if n == 1 && byte(dir) == 46 {
        n = 0;
    }
    if n > 0 && !valid_path(dir, n) {
        return missing(m);
    }
    let mut found = n == 0;
    let mut d = m + FILES;
    // Ab hier nur noch Verzeichniseinträge vergleichen, keine Pfadauflösung.
    let mut dirs = 0u64;
    while d < limit(m) {
        let p = d + 56;
        if n == 0 || (word(d) > n && byte(p + n) == 47 && same(p, dir, n)) {
            found = true;
            if recursive {
                path(m, d);
                msg!(m, b"\n\0");
            } else {
                let start = if n == 0 { 0 } else { n + 1 };
                let mut end = start;
                while end < word(d) && byte(p + end) != 47 {
                    end = end + 1;
                }
                if end == word(d) {
                    emit(m, p + start, end - start);
                    msg!(m, b"\n\0");
                } else {
                    let mut j = 0u64;
                    while j < dirs && !same(word(m + AUX + j * 8), p, end + 1) {
                        j = j + 1;
                    }
                    if j == dirs {
                        store(m + AUX + dirs * 8, p);
                        dirs = dirs + 1;
                        emit(m, p + start, end - start + 1);
                        msg!(m, b"\n\0");
                    }
                }
            }
        }
        d = d + SIZE;
    }
    if found {
        0
    } else {
        missing(m)
    }
}
// Auch 64-KiB-Texte lassen sich mit der begrenzten Werkzeugantwort
// vollständig lesen. UTF-8 und CRLF bleiben an Seitengrenzen zusammen.
fn cat(m: u64, args: u64) -> u64 {
    let page = split(args);
    let d = lookup(m, args);
    if d == 0 {
        return missing(m);
    }
    let p = m + WORK;
    if !load(p, d) {
        return bad_data(m);
    }
    let n = word(d + 16);
    if byte(page) == 0 {
        emit(m, p, n);
        return 0;
    }
    if byte(page) < 49 || byte(page) > 57 || byte(page + 1) != 0 {
        return invalid(m);
    }
    let mut left = byte(page) - 48;
    let mut start = 0u64;
    loop {
        let mut end = start + 8192;
        if end >= n {
            end = n;
        } else {
            while (byte(p + end) & 192) == 128 {
                end = end - 1;
            }
            if byte(p + end - 1) == 13 {
                end = end - 1;
            }
        }
        if left == 1 {
            emit(m, p + start, end - start);
            return 0;
        }
        if end == n {
            return error(m, ptr!(b"Seite fehlt.\0"));
        }
        left = left - 1;
        start = end;
    }
}
fn write(m: u64, args: u64, append: bool) -> u64 {
    let value = split(args);
    let d = lookup(m, args);
    if d == 0 {
        return missing(m);
    }
    if word(d + 24) == 0 {
        return error(m, ptr!(b"Keine Schreibfreigabe.\0"));
    }
    let n = length(value);
    if n == 0 {
        return invalid(m);
    }
    let base = if append { word(d + 16) } else { 0 };
    if base + n + 1 > MAX_FILE {
        return error(m, ptr!(b"Mehr als 64 KiB.\0"));
    }
    if append && !load(m + WORK, d) {
        return bad_data(m);
    }
    copy(m + WORK + base, value, n);
    set(m + WORK + base + n, 10);
    let total = base + n + 1;
    if sys(1001, (d - m - FILES) >> 8, m + WORK, total) != total {
        return error(m, ptr!(b"Vorschlag abgelehnt.\0"));
    }
    msg!(m, b"OK\n\0");
    0
}
fn line_end(p: u64, end: u64) -> u64 {
    let mut q = p;
    while q < end && byte(q) != 10 {
        q = q + 1;
    }
    q
}
// Knuth-Morris-Pratt: auch bei langen, stark wiederholten Wörtern linear.
fn grep(m: u64, needle: u64) -> u64 {
    let file = split(needle);
    let n = length(needle);
    if n == 0 {
        return invalid(m);
    }
    let one = if byte(file) == 0 { 0 } else { lookup(m, file) };
    if byte(file) != 0 && one == 0 {
        return missing(m);
    }
    let prefix = m + AUX;
    store(prefix, 0);
    let mut i = 1u64;
    let mut k = 0u64;
    while i < n {
        while k != 0 && byte(needle + i) != byte(needle + k) {
            k = word(prefix + (k - 1) * 8);
        }
        if byte(needle + i) == byte(needle + k) {
            k = k + 1;
        }
        store(prefix + i * 8, k);
        i = i + 1;
    }
    let mut matched = false;
    let mut d = if one == 0 { m + FILES } else { one };
    while d < limit(m) && word(m + FAILED) == 0 {
        if !load(m + WORK, d) {
            return bad_data(m);
        }
        let mut start = m + WORK;
        let end = start + word(d + 16);
        let mut row = 1u64;
        while start < end && word(m + FAILED) == 0 {
            let stop = line_end(start, end);
            k = 0;
            i = start;
            while i < stop && k < n {
                while k != 0 && byte(i) != byte(needle + k) {
                    k = word(prefix + (k - 1) * 8);
                }
                if byte(i) == byte(needle + k) {
                    k = k + 1;
                }
                i = i + 1;
            }
            if k == n {
                matched = true;
                path(m, d);
                msg!(m, b":\0");
                number(m, row);
                msg!(m, b":\0");
                emit(m, start, stop - start);
                msg!(m, b"\n\0");
            }
            row = row + 1;
            start = stop + 1;
        }
        if one != 0 {
            break;
        }
        d = d + SIZE;
    }
    if matched {
        0
    } else {
        1
    }
}

#[path = "git.rs"]
mod git;
pub(super) fn once(m: u64) -> u64 {
    let mut n = 0u64;
    loop {
        let got = sys(63, 0, m + n, MAX_LINE + 1 - n);
        if got == 0 {
            break;
        }
        if got > MAX_LINE - n {
            return 2;
        }
        n = n + got;
    }
    if n == 0 || !valid_text(m, n, false) {
        return 2;
    }
    set(m + n, 0);
    let cmd = skip(m);
    let args = split(cmd);
    let rc = if image(m) {
        execute(m, cmd, args)
    } else {
        bad_data(m)
    };
    flush(m);
    if word(m + FAILED) != 0 {
        2
    } else {
        rc
    }
}
fn execute(m: u64, cmd: u64, args: u64) -> u64 {
    if equal(cmd, ptr!(b"echo\0")) {
        text(m, args);
        msg!(m, b"\n\0");
        0
    } else if equal(cmd, ptr!(b"write\0")) || equal(cmd, ptr!(b"append\0")) {
        write(m, args, byte(cmd) == 97)
    } else if equal(cmd, ptr!(b"ls\0")) || equal(cmd, ptr!(b"find\0")) {
        list(m, args, byte(cmd) == 102)
    } else if equal(cmd, ptr!(b"cat\0")) {
        cat(m, args)
    } else if equal(cmd, ptr!(b"grep\0")) {
        grep(m, args)
    } else if equal(cmd, ptr!(b"git\0")) {
        git::command(m, args)
    } else if byte(args) != 0 {
        invalid(m)
    } else if equal(cmd, ptr!(b"pwd\0")) {
        msg!(m, b"/project\n\0");
        0
    } else if equal(cmd, ptr!(b"help\0")) {
        msg!(m,b"help  pwd  ls [DIR]  find [DIR]  cat PATH [1-9]  grep WORT [PATH]\nwrite PATH TEXT  append PATH TEXT  echo TEXT\ngit status [--short]  git diff [PATH]  git branch  git log [--oneline]\ngit rev-parse HEAD  git ls-files\n\0");
        0
    } else {
        invalid(m)
    }
}
