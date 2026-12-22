//! EL1 brokers individual fetches requested by the user.
//! The browser parses HTML and link targets in its own EL0 address space.
use crate::app_abi::*;
use crate::text::web;
use crate::{
    lumafs,
    memory::{byte, put, read, write, Frames},
    net,
    program::Program,
    wifi,
};

mod authenticator;
mod loader;
pub use self::loader::{
    api_active, api_type, approved, asset, auth_finish, auth_prompt, busy, cancel, cooperate,
    cross_site, document_get, enqueue, init, poll, post, provider_post, ram_bytes, stop,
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
        if unsafe { read(0xc300d030) } == 1 {
            3
        } else {
            1
        }
    } else if net::ready() {
        4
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
fn deliver(proc: &Program, src: u64, n: u64) {
    transfer(proc, src, n, WEB_BODY_PAGE);
    // The transport clears BODY_LIMIT bytes. The rest of the active
    // document may still contain an older tab's decompressed HTML.
    let mut i = BODY_LIMIT >> 12;
    while i < (DOCUMENT_LIMIT >> 12) {
        crate::memory::clear_page(proc.page(WEB_BODY_PAGE + i));
        i = i + 1;
    }
}
fn transfer(proc: &Program, src: u64, n: u64, first: u64) {
    let mut i = 0u64;
    while i < BODY_LIMIT {
        let dst = proc.page(first + (i >> 12));
        let size = if n <= i {
            0
        } else if n >= i + 4096 {
            4096
        } else {
            n - i
        };
        crate::vault::copy(dst, src + i, size);
        crate::vault::clear(dst + size, 4096 - size);
        i = i + 4096;
    }
}
fn copy_page(proc: &Program, n: u64) {
    deliver(proc, STAGE, n);
    crate::vault::clear(STAGE, BODY_LIMIT);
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
    local(proc, web::HOME_HTML.addr())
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
// Only Files and explicit LumaFLY results may supply local file IDs.
// The URL parser never accepts file paths.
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
fn valid(url: u64, n: u64) -> bool {
    if n == 0 || n > URL_LIMIT {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = get(url + i);
        if c < 33 || c > 126 || c == 64 || c == 92 || c == 34 || c == 60 || c == 62 {
            return false;
        }
        i = i + 1;
    }
    true
}
fn load(proc: &Program, n: u64, allow_http: bool) -> Page {
    let url = proc.page(2);
    let invalid = Page { n: 0, status: 2 };
    if !valid(url, n) {
        return invalid;
    }
    if starts(url, n, b"luma://\0" as *const _ as u64, false) {
        let size = if starts(url, n, b"luma://start\0" as *const _ as u64, true) {
            home(proc)
        } else if starts(url, n, b"luma://hilfe\0" as *const _ as u64, true)
            || starts(url, n, b"luma://help\0" as *const _ as u64, true)
        {
            local(proc, web::HELP_HTML.addr())
        } else if starts(url, n, b"luma://agent\0" as *const _ as u64, true) {
            local(proc, web::LUMA_HTML.addr())
        } else if starts(url, n, b"luma://modelle\0" as *const _ as u64, true)
            || starts(url, n, b"luma://models\0" as *const _ as u64, true)
        {
            local(proc, web::MODELS_HTML.addr())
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
    let page = download(url, n, STAGE, secure);
    if secure && page.status >= 100 && page.status <= 599 {
        unsafe {
            write(proc.page(0) + TLS_OK, 1);
        }
    }
    copy_page(proc, page.n);
    page
}
fn download(url: u64, n: u64, dest: u64, secure: bool) -> Page {
    let mut count = 0u64;
    let status = if wifi::online() && secure {
        12u64
    } else if wifi::online() {
        count = wifi::get(url, n, dest, BODY_LIMIT);
        wifi::status()
    } else if net::online() {
        count = net::get(url, n, dest, BODY_LIMIT);
        net::status()
    } else {
        1u64
    };
    if count > BODY_LIMIT {
        return Page { n: 0, status: 6 };
    }
    Page { n: count, status }
}
pub fn fetch(proc: &Program, n: u64, allow_http: bool) -> Page {
    unsafe {
        write(proc.page(0) + TLS_OK, 0);
    }
    // Both the desktop and the terminal browser use the requesting Web process.
    let previous = crate::pulse_resources::enter(proc.mode());
    let page = load(proc, n, allow_http);
    crate::pulse_resources::leave(previous);
    report(&page, unsafe { read(proc.page(0) + TLS_OK) } == 1);
    page
}
fn report(page: &Page, secure: bool) {
    if secure {
        if net::tls_public() {
            say!(b"BROWSER TLS1.3 CA PASS\r\n\0");
        } else {
            say!(b"BROWSER TLS1.3 PIN PASS\r\n\0");
        }
    }
    say!(b"BROWSER HTTP status=\0");
    crate::hex(page.status);
    say!(b" bytes=\0");
    crate::hex(page.n);
    crate::newline();
}
fn render(proc: &mut Program, page: &Page) {
    let d = proc.page(0);
    unsafe {
        write(d + LANGUAGE, crate::language_id());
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
        if (head & 65535 == LABEL
            || head & 65535 == CAPTION
            || head & 65535 == HEADING
            || head & 65535 == STRONG)
            && n <= TEXT_BYTES
            && y >= 150
            && y < 570
        {
            let mut j = 0u64;
            while j < n {
                j = j + crate::uart_character(cmd + 24 + j, n - j, 46);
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
    say!(web::URL_PROMPT.ptr());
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
