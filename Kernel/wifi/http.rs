//! Limited HTTP/1.0 client. No cookies, redirects, scripts or background
//! fetches. Each request uses a dedicated TCP connection.
use super::*;

fn lower(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn equal(src: u64, n: u64, s: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get8(s + i) == 0 || lower(get8(src + i)) != get8(s + i) {
            return false;
        }
        i = i + 1;
    }
    get8(s + n) == 0
}
fn letter(c: u64) -> bool {
    lower(c) >= 97 && lower(c) <= 122
}

fn append(mut pos: u64, src: u64) -> u64 {
    let mut i = 0u64;
    while get8(src + i) != 0 {
        set8(pos, get8(src + i));
        pos = pos + 1;
        i = i + 1;
    }
    pos
}
fn copy(dst: u64, src: u64, len: u64) {
    let mut i = 0u64;
    while i < len {
        set8(dst + i, get8(src + i));
        i = i + 1;
    }
}

// Decimal values up to 65535 keep loop counts bounded for every port.
fn number(mut value: u64, end: u64) -> bool {
    let mut div = 10000u64;
    while div > 1 && div > value {
        div = match div {
            10000 => 1000,
            1000 => 100,
            100 => 10,
            _ => 1,
        };
    }
    loop {
        let mut c = 48u64;
        while value >= div {
            value = value - div;
            c = c + 1;
        }
        if !uart::send(c, end) {
            return false;
        }
        if div == 1 {
            return true;
        }
        div = match div {
            10000 => 1000,
            1000 => 100,
            100 => 10,
            _ => 1,
        };
    }
}

struct Request {
    host: u64,
    host_len: u64,
    port: u64,
    size: u64,
}
impl Request {
    fn build(&mut self, url: u64, n: u64) -> bool {
        if n < 8 || n > 512 || !equal(url, 7, literal!(b"http://\0")) {
            return false;
        }
        let mut i = 7u64;
        let mut label = 0u64;
        while i < n {
            let c = get8(url + i);
            if c == 47 || c == 58 || c == 63 || c == 35 {
                break;
            }
            if c == 46 {
                if label == 0 || get8(url + i - 1) == 45 {
                    return false;
                }
                label = 0;
            } else {
                if !letter(c) && !digit(c) && !(c == 45 && label > 0) {
                    return false;
                }
                label = label + 1;
                if label > 63 {
                    return false;
                }
            }
            i = i + 1;
        }
        if label == 0 || i - 7 > 128 || get8(url + i - 1) == 45 {
            return false;
        }
        self.host = url + 7;
        self.host_len = i - 7;
        if i < n && get8(url + i) == 58 {
            i = i + 1;
            let start = i;
            let mut p = 0u64;
            while i < n && digit(get8(url + i)) {
                if i - start >= 5 {
                    return false;
                }
                p = p * 10 + get8(url + i) - 48;
                i = i + 1;
            }
            if p == 0 || p > 65535 {
                return false;
            }
            self.port = p;
        }
        if i < n && get8(url + i) != 47 && get8(url + i) != 63 && get8(url + i) != 35 {
            return false;
        }
        let authority = i - 7;
        let mut limit = i;
        while limit < n {
            let c = get8(url + limit);
            if c == 35 {
                break;
            }
            if c < 33 || c > 126 || c == 92 {
                return false;
            }
            limit = limit + 1;
        }
        // URL up to 512 bytes, host including port up to 134 bytes. The message
        // fits comfortably within the reserved 4 KiB buffer and the ESP send limit.
        let mut at = append(MESSAGE, literal!(b"GET \0"));
        if i == limit || get8(url + i) != 47 {
            set8(at, 47);
            at = at + 1;
        }
        copy(at, url + i, limit - i);
        at = append(at + limit - i, literal!(b" HTTP/1.0\r\nHost: \0"));
        copy(at, self.host, authority);
        at = append(
            at + authority,
            literal!(b"\r\nConnection: close\r\nAccept-Encoding: identity\r\n\r\n\0"),
        );
        self.size = at - MESSAGE;
        true
    }

    fn start(&self) -> bool {
        let end = until(10);
        text(literal!(b"AT+CIPSTART=\"TCP\",\"\0"), end)
            && bytes(self.host, self.host_len, end)
            && text(literal!(b"\",\0"), end)
            && number(self.port, end)
            && text(literal!(b",,,5000\r\n\0"), end)
            && result(end, false)
    }
    fn send(&self) -> bool {
        let end = until(3);
        if !text(literal!(b"AT+CIPSEND=\0"), end)
            || !number(self.size, end)
            || !text(literal!(b"\r\n\0"), end)
        {
            return false;
        }
        loop {
            let e = event(end);
            if e == PROMPT {
                return bytes(MESSAGE, self.size, end);
            }
            if e == DOWN {
                active(false);
                set_status(1);
                return false;
            }
            if e != OK && e != OTHER {
                set_status(if e == TIMEOUT { 4 } else { 5 });
                return false;
            }
        }
    }
}

fn line_end(pos: u64, end: u64) -> u64 {
    let mut i = pos;
    while i + 1 < end && i - RESPONSE <= 8192 {
        let c = get8(i);
        if c == 13 && get8(i + 1) == 10 {
            return i;
        }
        if (c < 32 && c != 9) || c == 127 {
            return 0;
        }
        i = i + 1;
    }
    0
}

fn parse(size: u64, dst: u64, cap: u64) -> u64 {
    let end = RESPONSE + size;
    let first = line_end(RESPONSE, end);
    if first < RESPONSE + 12
        || !matches(RESPONSE, 7, literal!(b"HTTP/1.\0"))
        || (get8(RESPONSE + 7) != 48 && get8(RESPONSE + 7) != 49)
        || get8(RESPONSE + 8) != 32
        || (first > RESPONSE + 12 && get8(RESPONSE + 12) != 32)
    {
        return set_status(5);
    }
    let mut code = 0u64;
    let mut p = RESPONSE + 9;
    while p < RESPONSE + 12 {
        let c = get8(p);
        if !digit(c) {
            return set_status(5);
        }
        code = code * 10 + c - 48;
        p = p + 1;
    }
    if code < 100 || code > 599 {
        return set_status(5);
    }
    p = first + 2;
    let mut bounded = false;
    let mut length = 0u64;
    loop {
        let stop = line_end(p, end);
        if stop == 0 {
            return set_status(5);
        }
        if stop == p {
            p = p + 2;
            break;
        }
        let name = p;
        while p < stop && get8(p) != 58 {
            let c = get8(p);
            if !letter(c) && !digit(c) && c != 45 && c != 95 {
                return set_status(5);
            }
            p = p + 1;
        }
        if p == stop || p == name {
            return set_status(5);
        }
        let n = p - name;
        p = p + 1;
        while p < stop && (get8(p) == 32 || get8(p) == 9) {
            p = p + 1;
        }
        let mut last = stop;
        while last > p && (get8(last - 1) == 32 || get8(last - 1) == 9) {
            last = last - 1;
        }
        if equal(name, n, literal!(b"content-length\0")) {
            if bounded || last == p {
                return set_status(5);
            }
            bounded = true;
            while p < last {
                if !digit(get8(p)) {
                    return set_status(5);
                }
                length = length * 10 + get8(p) - 48;
                if length > cap || length > LIMIT {
                    return set_status(6);
                }
                p = p + 1;
            }
        } else if equal(name, n, literal!(b"transfer-encoding\0"))
            || (equal(name, n, literal!(b"content-encoding\0"))
                && !equal(p, last - p, literal!(b"identity\0")))
        {
            return set_status(7);
        }
        p = stop + 2;
    }
    if bounded && length != end - p {
        return set_status(5);
    }
    if end - p > cap {
        return set_status(6);
    }
    set_status(code);
    copy(dst, p, end - p);
    end - p
}

// Incomplete framing can leave arbitrary payload bytes in the FIFO.
// Stop interpreting control replies from this stream.
fn abort_stream(code: u64) -> u64 {
    active(false);
    text(literal!(b"AT+CWQAP\r\n\0"), until(1));
    set_status(code)
}

// +IPD uses length-prefixed data. Even embedded lines such as "CLOSED"
// stay separate from the AT control stream.
fn receive(dst: u64, cap: u64, sent_bytes: u64) -> u64 {
    let mut total = 0u64;
    let mut sent = false;
    let end = until(15);
    loop {
        let e = event(end);
        if e >= IPD {
            let n = e - IPD;
            if n > LIMIT - total {
                return abort_stream(6);
            }
            let mut i = 0u64;
            while i < n {
                let b = uart::recv(end);
                if b == TIMEOUT {
                    return abort_stream(4);
                }
                set8(RESPONSE + total, b);
                total = total + 1;
                i = i + 1;
            }
            // ESP-AT exposes payload records rather than radio frames.
            // Count only complete records and acknowledged sends, never
            // control messages or UART bytes used during association.
            crate::pulse_io::completed(crate::pulse_io::RX, n);
        } else if e == SENT && !sent {
            crate::pulse_io::completed(crate::pulse_io::TX, sent_bytes);
            sent = true;
        } else if e == END {
            if !sent {
                return set_status(5);
            }
            return parse(total, dst, cap);
        } else if e == TIMEOUT {
            return abort_stream(4);
        } else if e == DOWN {
            active(false);
            return set_status(1);
        } else if e == ERROR || e == BROKEN {
            return abort_stream(5);
        }
    }
}

pub fn get(url: u64, len: u64, dst: u64, cap: u64) -> u64 {
    poll();
    if !online() {
        return set_status(1);
    }
    if unsafe { read(PENDING) != 0 } {
        return set_status(5);
    }
    if url == 0 || dst == 0 || len == 0 || cap == 0 || url + len < url || dst + cap < dst {
        return set_status(2);
    }
    if len >= 8 && equal(url, 8, literal!(b"https://\0")) {
        return set_status(7);
    }
    let mut req = Request {
        host: 0,
        host_len: 0,
        port: 80,
        size: 0,
    };
    if !req.build(url, len) {
        return set_status(2);
    }
    set_status(4);
    let n = if !req.start() {
        let code = status();
        if !online() {
            set_status(1)
        } else if code == 4 || code == 5 {
            abort_stream(code)
        } else {
            0
        }
    } else if !online() {
        set_status(1)
    } else if !req.send() {
        // A delayed send window could consume further AT commands as payload.
        // Stop writing to this session.
        active(false);
        0
    } else {
        receive(dst, cap, req.size)
    };
    clear(MESSAGE, req.size);
    clear(RESPONSE, LIMIT);
    n
}
