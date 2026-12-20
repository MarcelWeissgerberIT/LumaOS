//! Ein enges Linux/AArch64-Profil für manuell gestartete Konsolenprogramme.
//! Kein Dateipfad, SVC oder Puffer wird an ein Hostsystem weitergereicht.
use crate::text::commands;
use crate::text::console;
use crate::{
    agent, lumafs as fs,
    memory::{byte, put, read, write, Frames, SYSTEM},
    vault,
};
#[path = "linux/abi.rs"]
mod abi;
#[path = "linux/elf.rs"]
mod elf;
#[path = "linux/events.rs"]
mod events;
#[path = "linux/home.rs"]
mod home;
#[path = "linux/internet.rs"]
mod internet;
#[path = "linux/packages.rs"]
mod packages;
#[path = "linux/runtime.rs"]
mod runtime;
#[path = "linux/session.rs"]
mod session;
#[path = "linux/tty.rs"]
mod tty;

// CPU 0 führt höchstens eine Anwendung synchron aus. Nur EL1 kann auf
// diese Ausgabepuffer zugreifen. Ein Byte je Ausgabebyte hält den Kanal.
const USED: u64 = 0xcf00_0000;
const OUT: u64 = USED + 4096;
const MAX_OUT: u64 = 16384;
const FD: u64 = OUT + MAX_OUT;
const REQUEST: u64 = 0xc300_f000;
const LIMIT: u64 = 384 << 20;
const HEADER: u64 = 32;
const IMAGE: u64 = 0xe000_0000; // Transfer-/Migrationspuffer nach Abschluss des Imports
const BAD_ARGS: u64 = 256;
const NOT_INSTALLED: u64 = 261;
const STORAGE: u64 = 262;
const INVALID: u64 = 263;
const EXISTS: u64 = 264;

fn get(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn set(p: u64, c: u64) {
    unsafe { put(p, c) }
}
fn out(c: u64) {
    unsafe { crate::uart_byte(c) }
}
fn error(n: u64) -> u64 {
    0u64 - n
}

fn append(fd: u64, src: u64, n: u64) {
    let pos = unsafe { read(USED) };
    vault::copy(OUT + pos, src, n);
    let mut i = 0u64;
    while i < n {
        set(FD + pos + i, fd);
        i = i + 1;
    }
    unsafe { write(USED, pos + n) }
}

// Keine Umwandlung eines Gastzeigers in einen Kernelzeiger. Bei einem
// Fehler sind die bis dahin kopierten Teilstücke nicht sichtbar.
fn send(table: u64, fd: u64, ptr: u64, len: u64, deadline: u64) -> u64 {
    let base = unsafe { read(USED) };
    if len > MAX_OUT - base {
        return error(27);
    }
    if len != 0 && (ptr >= 0x40000000 || len > 0x40000000 - ptr) {
        return error(14);
    }
    let mut n = 0u64;
    while n < len {
        let at = ptr + n;
        let src = runtime::resolve(table, at, false);
        if src == 0 || runtime::expired(deadline) {
            unsafe { write(USED, base) }
            return error(14);
        }
        let page = 4096 - (at & 4095);
        let chunk = if len - n < page { len - n } else { page };
        append(fd, src, chunk);
        n = n + chunk;
    }
    len
}

// Linux iovec, jeweils zwei 64-Bit-Felder. Auch nicht ausgerichtete
// Deskriptoren und der Wechsel auf eine neue Seite sind zulässig.
fn vectors(table: u64, fd: u64, ptr: u64, count: u64, deadline: u64) -> u64 {
    if count > 64 {
        return error(22);
    }
    if count == 0 {
        return 0;
    }
    if ptr >= 0x40000000 || count * 16 > 0x40000000 - ptr {
        return error(14);
    }
    let start = unsafe { read(USED) };
    let mut i = 0u64;
    while i < count {
        let mut a = 0u64;
        let mut b = 0u64;
        let mut j = 0u64;
        while j < 16 {
            let p = runtime::resolve(table, ptr + i * 16 + j, false);
            if p == 0 {
                unsafe { write(USED, start) }
                return error(14);
            }
            if j < 8 {
                a = a | (get(p) << (j * 8));
            } else {
                b = b | (get(p) << ((j - 8) * 8));
            }
            j = j + 1;
        }
        let r = send(table, fd, a, b, deadline);
        if r != b || r > MAX_OUT {
            unsafe { write(USED, start) }
            return r;
        }
        i = i + 1;
    }
    unsafe { read(USED) - start }
}

fn syscall(ctx: u64, table: u64, deadline: u64) -> u64 {
    let nr = unsafe { read(ctx + 64) } & 0xffff_ffff;
    let fd = unsafe { read(ctx) } & 0xffff_ffff;
    let p = unsafe { read(ctx + 8) };
    let n = unsafe { read(ctx + 16) };
    let console =
        (session::interactive() || session::asking()) && (fd <= 2 || (fd >= 48 && fd <= 55));
    let mut result = match nr {
        1000 | 1001 if session::batch() => {
            session::batch_call(nr, table, unsafe { read(ctx) }, p, n)
        }
        63 if fd == 0 && !console => session::stdin(table, p, n),
        64 | 66 if console && !tty::writable(fd) => error(9),
        64 if console || fd == 1 || fd == 2 => send(table, fd, p, n, deadline),
        66 if console || fd == 1 || fd == 2 => vectors(table, fd, p, n, deadline),
        66 if fd < 16 => error(9),
        _ => return abi::call(nr, ctx, table, deadline),
    };
    if session::batch() && (nr == 64 || nr == 66) && (fd == 1 || fd == 2) && result <= MAX_OUT {
        if !session::batch_output(OUT, result) {
            result = error(27);
        }
        vault::clear(OUT, MAX_OUT);
        unsafe { write(USED, 0) }
    }
    if console && result <= MAX_OUT {
        if session::interactive() {
            tty::send(fd, OUT, result);
        }
        vault::clear(OUT, result);
        unsafe { write(USED, 0) }
    }
    unsafe { write(ctx, result) }
    0
}

pub fn install(name: u64, n: u64, size: u64) {
    let result = packages::install(name, n, size);
    if size <= LIMIT {
        vault::clear(IMAGE, size + HEADER);
    }
    say!(b"APP INSTALL \0");
    crate::hex(result);
    crate::newline();
}

fn nibble(x: u64) {
    out(if x < 10 { 48 + x } else { 87 + x });
}
fn output(machine: bool) {
    let len = unsafe { read(USED) };
    let mut i = 0u64;
    let mut line = true;
    if machine {
        say!(b"APP DATA \0");
    }
    while i < len {
        let c = get(OUT + i);
        if machine {
            // Nur Hex-Ziffern im Protokoll, auch wenn ein Programm die
            // Zeichenfolge der Statusmeldung in seiner Ausgabe verwendet.
            nibble(get(FD + i));
            nibble(c >> 4);
            nibble(c & 15);
        } else {
            if line {
                say!(b"| \0");
            }
            line = c == 10;
            if line {
                crate::newline();
            } else {
                out(if c >= 32 && c < 127 { c } else { 63 });
            }
        }
        i = i + 1;
    }
    if machine || !line {
        crate::newline();
    }
    vault::clear(OUT, MAX_OUT * 2);
    unsafe { write(USED, 0) }
}

fn equal(p: u64, word: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(p + i) != get(word + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn action(frames: &mut Frames, kernel: u64, p: u64, n: u64) -> u64 {
    if !fs::encrypted() {
        return STORAGE;
    }
    if n == 0 || n > 133 {
        return BAD_ARGS;
    }
    let mut i = 0u64;
    while i < n {
        if get(p + i) < 32 || get(p + i) > 126 {
            return BAD_ARGS;
        }
        i = i + 1;
    }
    if n == commands::LIST_LEN
        && equal(p, commands::LIST_RAW as *const _ as u64, commands::LIST_LEN)
    {
        return packages::list();
    }
    if n > commands::REMOVE_LEN
        && equal(
            p,
            commands::REMOVE_RAW as *const _ as u64,
            commands::REMOVE_LEN,
        )
    {
        return packages::remove(p + commands::REMOVE_LEN, n - commands::REMOVE_LEN);
    }
    if n > commands::START_LEN
        && equal(
            p,
            commands::START_RAW as *const _ as u64,
            commands::START_LEN,
        )
    {
        return packages::start(
            frames,
            kernel,
            p + commands::START_LEN,
            n - commands::START_LEN,
        );
    }
    packages::start(frames, kernel, p, n)
}

fn execute(frames: &mut Frames, kernel: u64, p: u64, n: u64, machine: bool) {
    let before = frames.free;
    unsafe { write(USED, 0) }
    let result = action(frames, kernel, p, n);
    crate::ensure(frames.free == before, 0xb90);
    output(machine);
    if machine {
        say!(b"APP STATUS \0");
        crate::hex(result);
        crate::newline();
        return;
    }
    match result {
        0 => say!(console::APPS_OK),
        BAD_ARGS => say!(console::APPS_USAGE),
        257 => say!(console::APPS_MEMORY),
        258 => say!(console::APPS_TIMEOUT),
        259 => say!(console::APPS_EXCEPTION),
        260 => say!(console::APPS_STOPPED),
        NOT_INSTALLED => say!(console::APPS_MISSING),
        STORAGE => say!(console::APPS_STORAGE),
        INVALID => say!(console::APPS_INVALID),
        _ => {
            say!(console::APPS_EXIT);
            crate::hex(result);
            crate::newline();
        }
    }
}

pub fn batch(frames: &mut Frames, kernel: u64) {
    if unsafe { read(REQUEST) } == 0x4c554d4141505031 {
        execute(
            frames,
            kernel,
            REQUEST + 16,
            unsafe { read(REQUEST + 8) },
            true,
        );
        vault::clear(REQUEST, 160);
        unsafe { crate::park() }
    }
}
pub fn console(frames: &mut Frames, kernel: u64) {
    if !fs::encrypted() {
        say!(console::APPS_STORAGE);
        return;
    }
    let buf = frames.need(SYSTEM);
    say!(console::APPS_HELP);
    loop {
        say!(console::APPS_PROMPT);
        let mut n = 0u64;
        let mut bad = false;
        loop {
            let c = agent::wait_key(frames, kernel);
            if c == 10 || c == 13 {
                break;
            }
            if c == 8 || c == 127 {
                if n > 0 {
                    n = n - 1;
                    say!(b"\x08 \x08\0");
                }
            } else if c >= 32 && c < 127 && n < 133 {
                set(buf + n, c);
                out(c);
                n = n + 1;
            } else {
                bad = true;
            }
        }
        crate::newline();
        if bad {
            say!(console::APPS_INVALID_INPUT);
            continue;
        }
        if n == commands::EXIT_LEN
            && equal(
                buf,
                commands::EXIT_RAW as *const _ as u64,
                commands::EXIT_LEN,
            )
        {
            break;
        }
        if n > 0 {
            execute(frames, kernel, buf, n, false);
        }
    }
    frames.put(SYSTEM, buf);
    say!(b"APPS END\r\n\0");
}
