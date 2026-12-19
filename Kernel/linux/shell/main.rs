//! lsh. Ein eigener EL0-Prozess, nur Linux/AArch64-Systemaufrufe.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../../lang.rs"]
pub mod lang;
#[rustc_builtin_macro]
macro_rules! asm {
    () => {};
}
macro_rules! ptr {
    ($s:literal) => {
        $s as *const _ as u64
    };
}
macro_rules! say {
    ($s:literal) => {
        print(ptr!($s))
    };
}

mod run;

const MAX_LINE: u64 = 1024;
const MAX_FILE: u64 = 65536;
const NOFOLLOW: u64 = 0x8000;
const DIR: u64 = 0x4000;
const TRUNC: u64 = 512;
const APPEND: u64 = 1024;

fn sys(nr: u64, a: u64, b: u64, c: u64) -> u64 {
    let result: u64;
    unsafe {
        asm!("svc #0",in("x8")nr,inlateout("x0")a=>result,in("x1")b,in("x2")c,in("x3")0u64,options(nostack));
    }
    result
}
fn byte(p: u64) -> u64 {
    unsafe { *(p as *const u8) as u64 }
}
fn set(p: u64, c: u64) {
    unsafe {
        *(p as *mut u8) = c as u8;
    }
}
fn length(s: u64) -> u64 {
    let mut p = s;
    while byte(p) != 0 {
        p = p + 1;
    }
    p - s
}
fn out(p: u64, n: u64) {
    let mut at = 0u64;
    while at < n {
        let size = if n - at > 4096 { 4096 } else { n - at };
        let done = sys(64, 1, p + at, size);
        if done == 0 || done > size {
            return;
        }
        at = at + done;
    }
}
fn print(p: u64) {
    out(p, length(p));
}
fn equal(p: u64, s: u64) -> bool {
    let mut i = 0u64;
    while byte(p + i) == byte(s + i) {
        if byte(s + i) == 0 {
            return true;
        }
        i = i + 1;
    }
    false
}
fn name(p: u64, n: u64) -> bool {
    if n == 0 || n > 54 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        let letter =
            (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95;
        let sep = i > 0 && (c == 45 || (c == 46 && i + 1 < n && byte(p + i - 1) != 46));
        if !letter && !sep {
            return false;
        }
        i = i + 1;
    }
    true
}

// Gültiges UTF-8 ohne Steuerzeichen, Überlängen, Surrogate und unsichtbare
// Richtungswechsel. 0 bedeutet unzulässig, 5 bedeutet noch unvollständig.
fn scalar(p: u64, n: u64) -> u64 {
    let b = byte(p);
    if b >= 32 && b < 127 {
        return 1;
    }
    if b < 194 || b > 244 {
        return 0;
    }
    let bytes = if b < 224 {
        2
    } else if b < 240 {
        3
    } else {
        4
    };
    let mut code = b & (127 >> bytes);
    let mut i = 1u64;
    while i < bytes {
        if i >= n {
            return 5;
        }
        let next = byte(p + i);
        if next & 192 != 128 {
            return 0;
        }
        code = (code << 6) | (next & 63);
        i = i + 1;
    }
    if code < 160
        || (bytes == 3 && code < 2048)
        || (bytes == 4 && code < 65536)
        || (code >= 0xd800 && code <= 0xdfff)
        || code > 0x10ffff
        || code == 0x061c
        || (code >= 0x200b && code <= 0x200f)
        || (code >= 0x2028 && code <= 0x202e)
        || (code >= 0x2060 && code <= 0x206f)
        || code == 0xfeff
    {
        0
    } else {
        bytes
    }
}
fn valid_text(p: u64, n: u64, multiline: bool) -> bool {
    // Erst vollständig prüfen. ESC, isoliertes CR und unvollständiges
    // UTF-8 gelangen auch am Ende einer großen Datei nicht ans Terminal.
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        let size = if multiline
            && (c == 10 || c == 9 || (c == 13 && i + 1 < n && byte(p + i + 1) == 10))
        {
            1
        } else {
            scalar(p + i, n - i)
        };
        if size == 0 || size > 4 {
            return false;
        }
        i = i + size;
    }
    true
}
fn show(p: u64, n: u64) {
    if !valid_text(p, n, true) {
        say!(b"Fehler: kein sicherer UTF-8-Text.\n\0");
        return;
    }
    let mut used = 0u64;
    let mut i = 0u64;
    while i < n {
        let c = byte(p + i);
        if c != 13 {
            set(p + used, c);
            used = used + 1;
        }
        i = i + 1;
    }
    out(p, used);
    if used != 0 && byte(p + used - 1) != 10 {
        say!(b"\n\0");
    }
}
fn list(dir: u64, buf: u64) {
    if sys(62, dir, 0, 0) != 0 {
        say!(b"Fehler beim Suchen.\n\0");
        return;
    }
    loop {
        let n = sys(61, dir, buf, 4096);
        if n == 0 {
            return;
        }
        if n > 4096 {
            say!(b"Fehler beim Lesen von /project.\n\0");
            return;
        }
        let mut i = 0u64;
        while i < n {
            let record = buf + i;
            if n - i < 20 {
                return;
            }
            let size = byte(record + 16) | (byte(record + 17) << 8);
            if size < 20 || size > n - i {
                return;
            }
            let mut j = 19u64;
            while j < size && byte(record + j) != 0 {
                j = j + 1;
            }
            if j < size && byte(record + 18) == 8 && name(record + 19, j - 19) {
                out(record + 19, j - 19);
                say!(b"\n\0");
            }
            i = i + size;
        }
    }
}
fn open(dir: u64, path: u64, flags: u64) -> u64 {
    if !name(path, length(path)) {
        say!(b"Fehler: ungueltiger Dateiname.\n\0");
        return 0;
    }
    let fd = sys(56, dir, path, flags | NOFOLLOW);
    if fd >= 3 && fd < 96 {
        return fd;
    }
    if fd == 0xffff_ffff_ffff_fffe {
        say!(b"Fehler: Datei fehlt in /project.\n\0");
    } else if flags != 0 {
        say!(b"Fehler: keine Schreibfreigabe.\n\0");
    } else {
        say!(b"Fehler beim Oeffnen.\n\0");
    }
    0
}
fn cat(dir: u64, path: u64, buf: u64) {
    let fd = open(dir, path, 0);
    if fd == 0 {
        return;
    }
    let mut used = 0u64;
    while used <= MAX_FILE {
        let n = sys(63, fd, buf + used, MAX_FILE + 1 - used);
        if n == 0 {
            break;
        }
        if n > MAX_FILE - used {
            used = MAX_FILE + 1;
            break;
        }
        used = used + n;
    }
    sys(57, fd, 0, 0);
    if used > MAX_FILE {
        say!(b"Fehler: Text nicht lesbar oder zu gross.\n\0");
        return;
    }
    show(buf, used);
}
fn write(dir: u64, path: u64, text: u64, n: u64, append: bool) {
    // Alle Prüfungen vor O_TRUNC. Kein O_CREAT, jede Ausgabe ein write.
    let fd = open(dir, path, 1 | if append { APPEND } else { TRUNC });
    if fd == 0 {
        return;
    }
    if append && sys(62, fd, 0, 2) > MAX_FILE - (n + 1) {
        say!(b"Fehler: Datei waere groesser als 64 KiB.\n\0");
    } else {
        set(text + n, 10);
        if sys(64, fd, text, n + 1) == n + 1 {
            say!(b"OK\n\0");
        } else {
            say!(b"Fehler beim Schreiben.\n\0");
        }
    }
    sys(57, fd, 0, 0);
}
fn skip(mut p: u64) -> u64 {
    while byte(p) == 32 {
        p = p + 1;
    }
    p
}
fn split(mut p: u64) -> u64 {
    while byte(p) != 0 && byte(p) != 32 {
        p = p + 1;
    }
    if byte(p) == 0 {
        return p;
    }
    set(p, 0);
    skip(p + 1)
}
fn syntax() {
    say!(b"Fehler: Eingabe pruefen. Hilfe mit help.\n\0");
}

// Ein optionales Paar Anführungszeichen um den gesamten Text. Nur echo
// versteht eine abschließende Umleitung. Keine Expansion, Pipes oder Shell.
fn text_command(dir: u64, args: u64, echo: bool, mut append: bool) {
    let mut path = args;
    let mut text = if echo { args } else { split(path) };
    if !echo && byte(text) == 0 {
        syntax();
        return;
    }
    let mut end = text + length(text);
    let quote = byte(text);
    let quoted = quote == 34 || quote == 39;
    let mut tail = end;
    if quoted {
        text = text + 1;
        let mut pos = text;
        while pos < end && byte(pos) != quote {
            pos = pos + 1;
        }
        if pos == end {
            syntax();
            return;
        }
        tail = skip(pos + 1);
        end = pos;
    } else if echo {
        let mut pos = text;
        while pos < end {
            if byte(pos) == 62 && (pos == text || byte(pos - 1) == 32) {
                tail = pos;
                end = pos;
                while end > text && byte(end - 1) == 32 {
                    end = end - 1;
                }
                break;
            }
            pos = pos + 1;
        }
    }
    if byte(tail) != 0 {
        if !echo || byte(tail) != 62 {
            syntax();
            return;
        }
        append = byte(tail + 1) == 62;
        path = skip(tail + if append { 2 } else { 1 });
        if byte(path) == 0 {
            syntax();
            return;
        }
    } else if echo {
        out(text, end - text);
        say!(b"\n\0");
        return;
    }
    write(dir, path, text, end - text, append);
}
fn execute(dir: u64, line: u64, buf: u64) -> bool {
    let cmd = skip(line);
    if byte(cmd) == 0 {
        return true;
    }
    let args = split(cmd);
    if equal(cmd, ptr!(b"echo\0")) {
        text_command(dir, args, true, false);
    } else if equal(cmd, ptr!(b"write\0")) {
        text_command(dir, args, false, false);
    } else if equal(cmd, ptr!(b"append\0")) {
        text_command(dir, args, false, true);
    } else if equal(cmd, ptr!(b"cat\0")) {
        cat(dir, args, buf);
    } else if byte(args) != 0 {
        syntax();
    } else if equal(cmd, ptr!(b"exit\0")) {
        return false;
    } else if equal(cmd, ptr!(b"help\0")) {
        say!(b"pwd              Arbeitsordner\nls               Freigegebene Dateien\ncat NAME         Text lesen\necho TEXT        Text ausgeben\nwrite NAME TEXT  Datei ersetzen\nappend NAME TEXT Zeile anhaengen\necho TEXT > NAME oder >> NAME\nexit             Sitzung beenden\n\0");
    } else if equal(cmd, ptr!(b"pwd\0")) {
        say!(b"/project\n\0");
    } else if equal(cmd, ptr!(b"ls\0")) {
        list(dir, buf);
    } else {
        syntax();
    }
    true
}
fn prompt() {
    say!(b"lsh /project $ \0");
}
fn interact(dir: u64, line: u64) -> u64 {
    let input = line + 1536;
    let mut n = 0u64;
    let mut shown = 0u64;
    let mut bad = false;
    say!(b"LumaOS | lsh   Befehle mit help\n\0");
    prompt();
    loop {
        let count = sys(63, 0, input, 512);
        if count == 0 {
            return 0;
        }
        if count > 512 {
            return 1;
        }
        let mut i = 0u64;
        while i < count {
            let c = byte(input + i);
            i = i + 1;
            if c == 4 && n == 0 && !bad {
                say!(b"\n\0");
                return 0;
            }
            if c == 10 || c == 3 || c == 21 {
                say!(b"\n\0");
                if c == 10 {
                    if bad || shown != n {
                        say!(b"Fehler: ungueltige Zeile, maximal 1024 Bytes.\n\0");
                    } else {
                        while n > 0 && byte(line + n - 1) == 32 {
                            n = n - 1;
                        }
                        set(line + n, 0);
                        if !execute(dir, line, line + 4096) {
                            return 0;
                        }
                    }
                }
                n = 0;
                shown = 0;
                bad = false;
                prompt();
                continue;
            }
            if bad {
                continue;
            }
            if c == 127 || c == 8 {
                if n > shown {
                    n = shown;
                } else if n > 0 {
                    n = n - 1;
                    while n > 0 && byte(line + n) & 192 == 128 {
                        n = n - 1;
                    }
                    shown = n;
                    say!(b"\x08 \x08\0");
                }
                continue;
            }
            if n >= MAX_LINE {
                bad = true;
                continue;
            }
            set(line + n, if c == 9 { 32 } else { c });
            n = n + 1;
            let size = scalar(line + shown, n - shown);
            if size == 0 {
                bad = true;
            } else if size != 5 {
                out(line + shown, size);
                shown = n;
            }
        }
    }
}
#[no_mangle]
pub extern "C" fn shell(mem: u64, argc: u64, arg: u64) -> u64 {
    if argc == 2 && arg != 0 && equal(arg, ptr!(b"run\0")) {
        return run::once(mem);
    }
    if argc != 1 {
        return 2;
    }
    let saved = mem + 2048;
    let raw = saved + 64;
    if sys(17, mem, 256, 0) != 9 || !equal(mem, ptr!(b"/project\0")) {
        say!(b"lsh braucht eine Projektsitzung.\n\0");
        return 1;
    }
    let dir = sys(56, 0xffff_ffff_ffff_ff9c, ptr!(b".\0"), DIR | NOFOLLOW);
    if dir < 3 || dir >= 96 {
        return 1;
    }
    if sys(29, 0, 0x5401, saved) != 0 || sys(29, 0, 0x5401, raw) != 0 {
        return 1;
    }
    // Eingabe selbst prüfen, bevor ein Byte als Echo zurück ans Terminal geht.
    set(raw + 12, byte(raw + 12) & 0xf4); // ISIG, ICANON, ECHO aus
    set(raw + 22, 0);
    set(raw + 23, 1);
    if sys(29, 0, 0x5402, raw) != 0 {
        return 1;
    }
    let result = interact(dir, mem);
    sys(29, 0, 0x5402, saved);
    sys(57, dir, 0, 0);
    result
}
