//! Cooperative HTTP client for the optional VirtIO network device.
//! CPU 0 handles one explicit fetch at a time. No background connections.
//! IPv4 configuration for QEMU user networking without DHCP.
use crate::memory::{byte, put, read, write};
use crate::virtio;

#[path = "net/dns.rs"]
mod dns;
#[path = "net/http.rs"]
mod http;
#[path = "net/link.rs"]
mod link;
#[path = "net/tcp.rs"]
mod tcp;
#[path = "net/tls.rs"]
mod tls;
pub(crate) use tls::hash as sha256;

// All addresses lie in non-executable EL1 memory.
const BASE: u64 = 0xc800_0000;
const STATE: u64 = BASE + 0x8000;
const DEVICE: u64 = STATE;
const STATUS: u64 = STATE + 8;
const MAC: u64 = STATE + 16;
const ROUTER: u64 = STATE + 24;
const PORT: u64 = STATE + 32;
const ID: u64 = STATE + 40;
const OUT: u64 = BASE + 0x20000 + 12;
const IN: u64 = BASE + 0x21000;
// Two disjoint 16 KiB regions. Leave DNS at BASE+0x23000.
// The application record and Finished fit together in the second region.
const REQUEST: u64 = BASE + 0x24000;
const RESPONSE: u64 = BASE + 0x30000;
const WINDOW: u64 = 524288;
// Only private Location headers in a reviewed OAuth flow may exceed the
// normal 512-byte address bar. Still fits the transport's fixed first page.
pub(crate) const AUTH_URL: u64 = 2048;
const MIME: u64 = STATE + 48;
const ENCODING: u64 = STATE + 56;
const LATIN1: u64 = STATE + 64;
const OUR_IP: u64 = 0x0a00_020f;
const GATEWAY: u64 = 0x0a00_0202;
const DNS: u64 = 0x0a00_0203;
const MASK: u64 = 0xffff_ffff;
const LIMIT: u64 = 0xffff_ffff_ffff_ffff;

fn at(p: u64) -> u64 {
    unsafe { read(p) }
}
fn save(p: u64, v: u64) {
    unsafe {
        write(p, v);
    }
}
fn b(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn set(p: u64, v: u64) {
    unsafe {
        put(p, v);
    }
}
fn u16be(p: u64) -> u64 {
    (b(p) << 8) | b(p + 1)
}
fn u32be(p: u64) -> u64 {
    (u16be(p) << 16) | u16be(p + 2)
}
fn put16(p: u64, v: u64) {
    set(p, v >> 8);
    set(p + 1, v);
}
fn put32(p: u64, v: u64) {
    put16(p, v >> 16);
    put16(p + 2, v);
}
fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set(dst + i, b(src + i));
        i = i + 1;
    }
}
fn eq(a: u64, c: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if b(a + i) != b(c + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn fold(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn text_eq(p: u64, n: u64, pattern: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if b(pattern + i) == 0 || fold(b(p + i)) != b(pattern + i) {
            return false;
        }
        i = i + 1;
    }
    b(pattern + i) == 0
}
fn ticks() -> u64 {
    let v: u64;
    unsafe {
        asm!("isb","mrs {}, cntpct_el0",out(reg)v,options(nostack));
    }
    v
}
fn second() -> u64 {
    let v: u64;
    unsafe {
        asm!("mrs {}, cntfrq_el0",out(reg)v,options(nostack));
    }
    v
}
fn idle() {
    unsafe {
        asm!("yield", options(nostack));
    }
}
fn port() -> u64 {
    let value = (at(PORT) + 1) & 0x3fff;
    save(PORT, value);
    value + 49152
}
fn usable(ip: u64) -> bool {
    let head = ip >> 24;
    head > 0 && head < 224 && ip != OUR_IP && ip != 0x0a00_02ff && ip != 0x0a00_0200
}

pub fn init() {
    if crate::smp::id() != 0 {
        return;
    }
    tls::init();
    save(DEVICE, 0);
    save(STATUS, 0);
    let dev = virtio::find(1, 0);
    if dev == 0 {
        return;
    }
    if virtio::find(1, dev + 0x200) != 0 || !link::start(dev) {
        virtio::set(dev, 0x70, 0);
        say!(b"NET OFFLINE\r\n\0");
        return;
    }
    save(PORT, ticks() & 0x3fff);
    save(ID, 1);
    save(DEVICE, dev);
    say!(b"NET READY virtio-net IPv4=10.0.2.15\r\n\0");
}
pub fn start_clock() {
    tls::start_clock();
}
pub fn tls_public() -> bool {
    tls::public_roots()
}
const GATE: u64 = 0xc300_d098;
pub fn online() -> bool {
    ready() && at(GATE) == 0
}
pub fn enable(enabled: bool) {
    if ready() {
        save(GATE, if enabled { 0 } else { 1 });
    }
}
pub fn ready() -> bool {
    crate::smp::id() == 0 && at(DEVICE) != 0 && virtio::reg(at(DEVICE), 0x70) == 15
}
pub fn ram_bytes() -> u64 {
    let state = 4096 + tls::ram_bytes();
    if at(DEVICE) == 0 {
        return state;
    }
    // Two queues and 32 receive buffers, then TX, input, request,
    // DNS, decoded body and encoded response buffer.
    state
        + 6 * 4096
        + 65536
        + 11 * 4096
        + http::session::BYTES
        + crate::app_abi::BODY_LIMIT
        + WINDOW
}
pub(crate) fn api_success(code: u64) -> bool {
    code == 200 || code == 201 || code == 202
}
pub(crate) fn api_error(code: u64) -> bool {
    code == 400
        || code == 401
        || code == 403
        || code == 404
        || code == 409
        || code == 422
        || code == 500
}
pub fn status() -> u64 {
    at(STATUS)
}
fn error(code: u64) -> u64 {
    save(STATUS, code);
    0
}

// Cookie operations stay in the EL1 network service.
pub fn clear_cookies() {
    http::session::clear();
}
pub fn has_cookies() -> bool {
    http::session::any()
}

// GET navigation can follow all five common HTTPS redirects. Other
// operations retain their existing handling of 302 and 303 only.
pub(crate) fn redirect_status(code: u64) -> bool {
    code == 302
        || code == 303
        || ((code == 301 || code == 307 || code == 308) && crate::browser::document_get())
}

pub fn get(url: u64, len: u64, dst: u64, cap: u64) -> u64 {
    exchange(url, len, dst, cap, 0, 0)
}

// Never retry a POST as a second HTTP request. A single same-origin
// 302/303 after confirmation starts a fresh authenticated GET.
pub fn submit(url: u64, length: u64, dst: u64, data: u64, count: u64, follow: bool) -> u64 {
    let n = exchange(
        url,
        at(length),
        dst,
        crate::app_abi::BODY_LIMIT,
        data,
        count,
    );
    if follow && (status() == 302 || status() == 303) && http::session::redirect(url, length) {
        say!(b"ZUNDER POST REDIRECT GET\r\n\0");
        return get(url, at(length), dst, crate::app_abi::BODY_LIMIT);
    }
    n
}
fn exchange(url: u64, len: u64, dst: u64, cap: u64, data: u64, count: u64) -> u64 {
    if crate::smp::id() != 0 {
        return 0;
    }
    save(MIME, 0);
    save(ENCODING, 0);
    save(LATIN1, 0);
    http::session::begin();
    let n = fetch(url, len, dst, cap, data, count);
    tls::wipe();
    // Clear only the private working copies. The device still owns the
    // receive ring. Wait for DMA to complete before clearing transmit data.
    let mut p = if ready() { OUT - 12 } else { IN };
    while p < BASE + 0x2c000 {
        save(p, 0);
        p = p + 8;
    }
    p = RESPONSE;
    while p < BASE + 0xf0000 {
        save(p, 0);
        p = p + 8;
    }
    n
}

fn fetch(url: u64, len: u64, dst: u64, cap: u64, data: u64, count: u64) -> u64 {
    if !online() {
        return error(1);
    }
    if url == 0
        || len == 0
        || len > AUTH_URL
        || url > LIMIT - len
        || dst == 0
        || cap == 0
        || dst > LIMIT - cap
    {
        return error(2);
    }
    let mut target = http::Target::new();
    if !target.parse(url, len) {
        return error(2);
    }
    let modulus = if target.secure {
        let key = tls::authorize(&mut target);
        if key == 0 {
            return error(10);
        }
        key
    } else {
        0u64
    };
    if target.ip == 0 {
        target.ip = dns::resolve(target.host, target.name_len);
        if !usable(target.ip) {
            return error(3);
        }
    }
    if !link::route(target.ip) {
        return error(4);
    }
    if data != 0
        && (!target.secure || !crate::browser::busy() || count > crate::app_abi::WEB_POST_LIMIT)
    {
        return error(7);
    }
    let size = target.request(data, count);
    if size == 0 || size > 16000 {
        return error(6);
    }
    let max = crate::app_abi::BODY_LIMIT;
    let limit = if cap > max { max } else { cap };
    let n = tcp::fetch(&target, size, dst, limit, modulus);
    if target.secure
        && crate::browser::busy()
        && (status() == 200
            || (crate::browser::api_active() && (api_success(status()) || api_error(status())))
            || redirect_status(status())
            || status() == 204
            || status() == 401)
    {
        http::session::commit(&target);
    }
    n
}

pub(crate) use tcp::wire;

/// CPU 0 only, including while a network job is suspended. Uses the
/// dedicated external SHA-256 workspace. n < 512 MiB, 32 output bytes.
pub(crate) fn digest(p: u64, n: u64, out: u64) {
    tls::digest(p, n, out);
}

// Validate the origin independently of both the EL0 URL resolver and
// the mutable address bar. host is a bounded ASCII DNS name or IPv4.
pub fn same_origin(a: u64, na: u64, b0: u64, nb: u64) -> bool {
    let mut origin = http::Target::new();
    let mut target = http::Target::new();
    if !origin.parse(a, na)
        || !target.parse(b0, nb)
        || (origin.secure && !target.secure)
        || (!origin.secure && target.secure)
        || origin.port != target.port
        || origin.name_len != target.name_len
    {
        return false;
    }
    let mut i = 0u64;
    while i < origin.name_len {
        if fold(b(origin.host + i)) != fold(b(target.host + i)) {
            return false;
        }
        i = i + 1;
    }
    true
}
pub(crate) use http::session::{begin as forget_headers, location, navigation_location};
pub(crate) fn time() -> u64 {
    tls::now()
}
pub fn mime() -> u64 {
    at(MIME)
}

pub(crate) fn latin1() -> bool {
    at(LATIN1) == 1
}
pub fn gzip() -> bool {
    at(ENCODING) == 2
}
