//! ESP32 mit ESP-AT über einen eigenen PL011. Zugriff nur auf CPU 0.
//! Ohne explizites Startsignal kein UART1-Zugriff und keine Netzanfrage.
use crate::memory::{byte, put, read, write};
mod uart;
use self::uart::{now, until, TIMEOUT};

const CONTROL: u64 = 0xca000000;
const ACTIVE: u64 = CONTROL + 8;
const STATUS: u64 = CONTROL + 16;
const PENDING: u64 = CONTROL + 24;
const IDLE: u64 = CONTROL + 1024;
const SECRET: u64 = CONTROL + 64;
const LINE: u64 = CONTROL + 256;
const MESSAGE: u64 = CONTROL + 4096;
const RESPONSE: u64 = CONTROL + 8192;
const LIMIT: u64 = 65536;
const OK: u64 = 1;
const DOWN: u64 = 2;
const IP: u64 = 3;
const ERROR: u64 = 4;
const SENT: u64 = 5;
const END: u64 = 6;
const NAME_ERROR: u64 = 7;
const PROMPT: u64 = 8;
const OTHER: u64 = 9;
const BROKEN: u64 = 10;
const IPD: u64 = 1024;

fn get8(a: u64) -> u64 {
    unsafe { byte(a) }
}
fn set8(a: u64, c: u64) {
    unsafe {
        put(a, c);
    }
}
fn clear(a: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set8(a + i, 0);
        i = i + 1;
    }
}
fn active(yes: bool) {
    unsafe {
        write(ACTIVE, if yes { 1 } else { 0 });
    }
}
fn set_status(code: u64) -> u64 {
    unsafe {
        write(STATUS, code);
    }
    0
}
pub fn status() -> u64 {
    unsafe { read(STATUS) }
}

fn matches(data: u64, len: u64, text: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        let c = get8(text + i);
        if c == 0 || c != get8(data + i) {
            return false;
        }
        i = i + 1;
    }
    get8(text + len) == 0
}
macro_rules! literal {
    ($s:literal) => {
        $s as *const _ as u64
    };
}
macro_rules! eq {
    ($n:expr,$s:literal) => {
        matches(LINE, $n, literal!($s))
    };
}
fn digit(c: u64) -> bool {
    c >= 48 && c <= 57
}

fn event(end: u64) -> u64 {
    let mut n = 0u64;
    loop {
        let c = uart::recv(end);
        if c == TIMEOUT {
            return TIMEOUT;
        }
        if c == 13 {
            continue;
        }
        if n == 0 && c == 62 {
            return PROMPT;
        }
        if c == 10 {
            if n == 0 {
                continue;
            }
            if eq!(n, b"OK\0") {
                return OK;
            }
            if eq!(n, b"ERROR\0") || eq!(n, b"FAIL\0") || eq!(n, b"SEND FAIL\0") {
                return ERROR;
            }
            if eq!(n, b"SEND OK\0") {
                return SENT;
            }
            if eq!(n, b"WIFI GOT IP\0") {
                return IP;
            }
            if eq!(n, b"WIFI DISCONNECT\0") || eq!(n, b"ready\0") {
                return DOWN;
            }
            if eq!(n, b"CLOSED\0") {
                return END;
            }
            if eq!(n, b"DNS Fail\0") || eq!(n, b"DNS fail\0") {
                return NAME_ERROR;
            }
            return OTHER;
        }
        if n >= 512 {
            return BROKEN;
        }
        set8(LINE + n, c);
        n = n + 1;
        if n == 5 && eq!(5, b"+IPD,\0") {
            let mut size = 0u64;
            let mut count = 0u64;
            loop {
                let b = uart::recv(end);
                if b == TIMEOUT {
                    return TIMEOUT;
                }
                if b == 58 && count > 0 {
                    return IPD + size;
                }
                if !digit(b) || count >= 6 {
                    return BROKEN;
                }
                size = size * 10 + (b - 48);
                count = count + 1;
            }
        }
    }
}

fn bytes(src: u64, n: u64, end: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if !uart::send(get8(src + i), end) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn text(p: u64, end: u64) -> bool {
    let mut i = 0u64;
    while get8(p + i) != 0 {
        if !uart::send(get8(p + i), end) {
            return false;
        }
        i = i + 1;
    }
    true
}

fn result(end: u64, join: bool) -> bool {
    let mut ip = false;
    let mut dns = false;
    loop {
        let code = event(end);
        if code == IP {
            ip = true;
        }
        if code == DOWN {
            active(false);
            ip = false;
        }
        if code == NAME_ERROR {
            dns = true;
        }
        if code == OK {
            if dns {
                set_status(3);
                return false;
            }
            return !join || ip;
        }
        if code == ERROR || code == TIMEOUT || code == BROKEN || code >= IPD {
            set_status(if dns {
                3
            } else if code == TIMEOUT {
                4
            } else {
                5
            });
            return false;
        }
    }
}
fn command(src: u64) -> bool {
    let end = until(2);
    text(src, end) && result(end, false)
}
fn station() -> bool {
    uart::configure();
    let mut tries = 0u64;
    while !command(literal!(b"AT\r\n\0")) {
        tries = tries + 1;
        if tries >= 3 {
            return false;
        }
    }
    // Erst Echofunktion und dauerhafte Speicherung abschalten. Die
    // Zugangsdaten gelangen ausschließlich auf diese serielle Verbindung.
    command(literal!(b"ATE0\r\n\0"))
        && command(literal!(b"AT+SYSSTORE=0\r\n\0"))
        && command(literal!(b"AT+CWMODE=1,0\r\n\0"))
        && command(literal!(b"AT+CIPMODE=0\r\n\0"))
        && command(literal!(b"AT+CIPMUX=0\r\n\0"))
        && command(literal!(b"AT+CIPDINFO=0\r\n\0"))
        && command(literal!(b"AT+CIPRECVTYPE=0\r\n\0"))
}

fn host_byte(end: u64) -> u64 {
    while now() < end {
        let c = unsafe { crate::tasks::poll_uart() };
        if c <= 255 {
            return c;
        }
    }
    TIMEOUT
}
fn join() -> bool {
    let timeout = until(5);
    let name = host_byte(timeout);
    let password = host_byte(timeout);
    if name > 255 || password > 255 {
        return false;
    }
    let mut valid = name > 0 && name <= 32 && password >= 8 && password <= 63;
    let mut i = 0u64;
    while i < name + password {
        let c = host_byte(timeout);
        if c == TIMEOUT {
            return false;
        }
        if c < 32 || c > 126 || c == 34 || c == 44 || c == 92 {
            valid = false;
        }
        if valid {
            set8(SECRET + i, c);
        }
        i = i + 1;
    }
    if !valid || !station() {
        return false;
    }
    // ESP-AT: mindestens WPA2-PSK, kein automatischer Wiederaufbau.
    let end = until(25);
    let sent = text(literal!(b"AT+CWJAP=\"\0"), end)
        && bytes(SECRET, name, end)
        && text(literal!(b"\",\"\0"), end)
        && bytes(SECRET + name, password, end)
        && text(literal!(b"\",,3,0\r\n\0"), end);
    clear(SECRET, 96);
    if !sent {
        return false;
    }
    let connected = result(end, true);
    if !connected {
        command(literal!(b"AT+CWQAP\r\n\0"));
    }
    connected
}
pub fn init() {
    active(false);
    set_status(0);
    unsafe {
        write(PENDING, 0);
    }
    if unsafe { read(CONTROL) } != 0x57494649 {
        return;
    }
    say!(b"WIFI READY\r\n\0");
    let success = join();
    clear(SECRET, 96);
    clear(LINE, 512);
    active(success);
    if success {
        set_status(0);
        say!(b"WIFI CONNECTED\r\n\0");
    } else {
        set_status(1);
        say!(b"WIFI OFFLINE\r\n\0");
    }
}
pub fn online() -> bool {
    unsafe { read(ACTIVE) != 0 }
}

/// Nur beim Leerlauf auf CPU 0. Kein Warten auf weitere Zeichen. Angefangene
/// Statusmeldungen werden im nächsten Durchlauf fortgesetzt.
pub fn poll() {
    if !online() {
        return;
    }
    let mut n = unsafe { read(PENDING) };
    let mut budget = 64u64;
    while budget > 0 && uart::readable() {
        let c = uart::take();
        if c == TIMEOUT || n >= 128 {
            active(false);
            set_status(1);
            n = 0;
            break;
        }
        if c == 10 {
            if matches(IDLE, n, literal!(b"WIFI DISCONNECT\0"))
                || matches(IDLE, n, literal!(b"ready\0"))
            {
                active(false);
                set_status(1);
                n = 0;
                break;
            }
            n = 0;
        } else if c != 13 {
            set8(IDLE + n, c);
            n = n + 1;
        }
        budget = budget - 1;
    }
    unsafe {
        write(PENDING, n);
    }
}
pub fn disconnect() {
    let was_online = online();
    active(false);
    set_status(1);
    if was_online && command(literal!(b"AT+CWQAP\r\n\0")) {
        say!(b"WIFI DISCONNECTED\r\n\0");
    } else {
        say!(b"WIFI OFFLINE\r\n\0");
    }
}
mod http;
pub use self::http::get;
