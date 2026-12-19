//! EL1 vermittelt nur einzelne, vom Benutzer ausgelöste Abrufe.
//! HTML und Linkziele verarbeitet der Browser in einem eigenen EL0-Adressraum.
use crate::app_abi::*;
use crate::{
    lumafs,
    memory::{byte, put, read, write, Frames},
    net,
    program::Program,
    wifi,
};

const STAGE: u64 = 0xcd00_0000;
const TMP: u64 = STAGE + BODY_LIMIT;
pub struct Page {
    pub n: u64,
    pub status: u64,
}

pub fn network() -> u64 {
    if wifi::online() {
        2
    } else if net::online() {
        1
    } else {
        0
    }
}
fn get(at: u64) -> u64 {
    unsafe { byte(at) }
}
fn set(at: u64, c: u64) {
    unsafe {
        put(at, c);
    }
}
fn starts(src: u64, n: u64, word: u64, exact: bool) -> bool {
    let mut i = 0u64;
    while get(word + i) != 0 {
        if i >= n || get(word + i) != get(src + i) {
            return false;
        }
        i = i + 1;
    }
    !exact || i == n
}
fn copy_page(proc: &Program, n: u64) {
    let mut i = 0u64;
    while i < BODY_LIMIT {
        let dst = proc.page(3 + (i >> 12));
        let end = i + 4096;
        while i < end {
            set(dst + (i & 4095), if i < n { get(STAGE + i) } else { 0 });
            set(STAGE + i, 0);
            i = i + 1;
        }
    }
}
fn local(proc: &Program, html: u64) -> u64 {
    let mut i = 0u64;
    while i < BODY_LIMIT && get(html + i) != 0 {
        set(STAGE + i, get(html + i));
        i = i + 1;
    }
    copy_page(proc, i);
    i
}
pub fn home(proc: &Program) -> u64 {
    local(proc,b"<h1>Willkommen im Web</h1><p>Lokale Seiten und kleine HTML-Dateien lesen.</p><h2>Entdecken</h2><a href='luma://agent'>01   Aufgaben an Luma delegieren</a><a href='luma://modelle'>02   Lokale Modelle und vier Kerne</a><a href='luma://hilfe'>03   Seiten und Dateien oeffnen</a><h2>Privatsphaere</h2><p>HTTPS mit Pin. HTTP bleibt unverschluesselt.</p>\0" as *const _ as u64)
}
pub fn html_file(id: u64) -> bool {
    let n = lumafs::name(id, TMP, 15);
    if n < 5 || n > 15 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = get(TMP + i);
        set(TMP + i, if c >= 65 && c <= 90 { c + 32 } else { c });
        i = i + 1;
    }
    let html = starts(TMP + n - 5, 5, b".html\0" as *const _ as u64, true)
        || starts(TMP + n - 4, 4, b".htm\0" as *const _ as u64, true);
    while i > 0 {
        i = i - 1;
        set(TMP + i, 0);
    }
    html
}
// Diese Funktion ist nur dem Dateimanager zugänglich. Kein Dateipfad im URL-Parser.
pub fn file(proc: &Program, id: u64) -> u64 {
    let n = lumafs::size(id);
    if n > BODY_LIMIT || lumafs::read_at(id, STAGE, n, 0) != n {
        let mut i = 0u64;
        while i < BODY_LIMIT {
            set(STAGE + i, 0);
            i = i + 1;
        }
        return BODY_LIMIT + 1;
    }
    copy_page(proc, n);
    n
}
fn load(proc: &Program, n: u64, allow_http: bool) -> Page {
    let url = proc.page(2);
    let invalid = Page { n: 0, status: 2 };
    if n == 0 || n > URL_LIMIT {
        return invalid;
    }
    let mut i = 0u64;
    while i < n {
        let c = get(url + i);
        if c < 33 || c > 126 || c == 64 || c == 92 || c == 34 || c == 60 || c == 62 {
            return invalid;
        }
        i = i + 1;
    }
    if starts(url, n, b"luma://\0" as *const _ as u64, false) {
        let size = if starts(url, n, b"luma://start\0" as *const _ as u64, true) {
            home(proc)
        } else if starts(url, n, b"luma://hilfe\0" as *const _ as u64, true) {
            local(proc,b"<h1>Seiten und Dateien</h1><p>Adresse tippen und mit Enter laden. Externe Links zuerst auswaehlen, dann mit Los bestaetigen.</p><p>Pfeile auf und ab scrollen. Zurueck laedt die letzte Adresse erneut.</p><p>Lokale HTML-Dateien bis 8192 Byte mit F4 in Dateien oeffnen. F7 aktiviert JavaScript pro Seite.</p><a href='luma://start'>Zur Startseite</a>\0" as *const _ as u64)
        } else if starts(url, n, b"luma://agent\0" as *const _ as u64, true) {
            local(proc,b"<h1>Der lokale Systemagent</h1><p>F5 oeffnet Luma. Pro Zeile einen Auftrag eingeben.</p><h2>Ein Projekt planen</h2><p>ziel Atlas Was ist ein Kernel?</p><p>aufgaben</p><p>stopp</p><p>Luma plant lokal und schreibt in einen eigenen Ordner. F10 beendet den Auftrag.</p><a href='luma://start'>Zur Startseite</a>\0" as *const _ as u64)
        } else if starts(url, n, b"luma://modelle\0" as *const _ as u64, true) {
            local(proc,b"<h1>Modelle auf dem eigenen Rechner</h1><p>LumaLM ist eingebaut. Ein GGUF-Modell wird beim Start mit --model ausgewaehlt.</p><h2>Gemeinsam rechnen</h2><p>Vier Kerne teilen sich Matrixzeilen. Mit --cores 1 laesst sich die serielle Ausfuehrung vergleichen.</p><a href='luma://start'>Zur Startseite</a>\0" as *const _ as u64)
        } else {
            return invalid;
        };
        return Page {
            n: size,
            status: LOCAL_PAGE,
        };
    }
    let secure = starts(url, n, b"https://\0" as *const _ as u64, false);
    if !allow_http || (!secure && !starts(url, n, b"http://\0" as *const _ as u64, false)) {
        return Page { n: 0, status: 7 };
    }
    let mut count = 0u64;
    let status = if wifi::online() && secure {
        12u64
    } else if wifi::online() {
        count = wifi::get(url, n, STAGE, BODY_LIMIT);
        wifi::status()
    } else if net::online() {
        count = net::get(url, n, STAGE, BODY_LIMIT);
        net::status()
    } else {
        1u64
    };
    if count > BODY_LIMIT {
        return Page { n: 0, status: 6 };
    }
    if secure && status >= 100 && status <= 599 {
        unsafe {
            write(proc.page(0) + TLS_OK, 1);
        }
    }
    copy_page(proc, count);
    Page { n: count, status }
}
pub fn fetch(proc: &Program, n: u64, allow_http: bool) -> Page {
    unsafe {
        write(proc.page(0) + TLS_OK, 0);
    }
    let page = load(proc, n, allow_http);
    if unsafe { read(proc.page(0) + TLS_OK) } == 1 {
        say!(b"BROWSER TLS1.3 PIN PASS\r\n\0");
    }
    say!(b"BROWSER HTTP status=\0");
    crate::hex(page.status);
    say!(b" bytes=\0");
    crate::hex(page.n);
    crate::newline();
    page
}
fn render(proc: &mut Program, page: &Page) {
    let d = proc.page(0);
    unsafe {
        write(d + WIDTH_IN, 1220);
        write(d + HEIGHT_IN, 630);
        write(d + NETWORK, network());
        write(d + EVENT, REPLY);
        write(d + A, page.n);
        write(d + B, page.status);
    }
    if proc.run() != 0 {
        return;
    }
    unsafe {
        write(d + EVENT, DRAW);
        write(d + NPAINT, 0);
    }
    if proc.run() != 0 {
        return;
    }
    let count = unsafe { read(d + NPAINT) };
    let mut i = 0u64;
    while count <= MAX_CMDS && i < count {
        let cmd = proc.page(5 + (i >> 5)) + (i & 31) * CMD_BYTES;
        let head = unsafe { read(cmd) };
        let n = unsafe { read(cmd + 16) };
        let y = (head >> 32) & 65535;
        if head & 65535 == LABEL && n <= TEXT_BYTES && y >= 150 && y < 570 {
            let mut j = 0u64;
            while j < n {
                let c = get(cmd + 24 + j);
                unsafe {
                    crate::uart_byte(if c >= 32 && c < 127 { c } else { 46 });
                }
                j = j + 1;
            }
            crate::newline();
        }
        i = i + 1;
    }
}
pub fn console(frames: &mut Frames, kernel: u64) {
    let mut proc = Program::create(frames, kernel, WEB_PROCESS);
    let url = proc.page(2);
    let mut n = 0u64;
    let mut bad = false;
    say!(b"URL> \0");
    loop {
        let c = crate::agent::wait_key(frames, kernel);
        if c == 13 || c == 10 {
            break;
        }
        if c == 8 || c == 127 {
            if n > 0 {
                n = n - 1;
                say!(b"\x08 \x08\0");
            }
        } else if n < URL_LIMIT && c >= 32 && c < 127 {
            set(url + n, c);
            n = n + 1;
            unsafe {
                crate::uart_byte(c);
            }
        } else {
            bad = true;
        }
    }
    crate::newline();
    unsafe {
        write(proc.page(0) + LEN, n);
    }
    let page = fetch(&proc, if bad { 0 } else { n }, true);
    render(&mut proc, &page);
    proc.destroy(frames);
    say!(b"BROWSER END\r\n\0");
}
