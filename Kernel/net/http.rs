//! HTTP/1.1 uses explicit Connection: close and RFC 9112 message framing.
//! Desktop HTTPS may carry session cookies and a confirmed form body.
#[path = "session.rs"]
pub(super) mod session;
use super::*;
const BODY: u64 = RESPONSE + WINDOW;
const HEAD_MAX: u64 = 16384;

pub(super) struct Target {
    pub secure: bool,
    pub ip: u64,
    pub port: u64,
    pub host: u64,
    pub name_len: u64,
    authority: u64,
    path: u64,
    path_len: u64,
}

fn digit(c: u64) -> bool {
    c >= 48 && c <= 57
}
fn address(src: u64, n: u64) -> u64 {
    let mut ip = 0u64;
    let mut i = 0u64;
    let mut parts = 0u64;
    while i < n {
        let start = i;
        let mut octet = 0u64;
        while i < n && digit(b(src + i)) {
            octet = octet * 10 + (b(src + i) - 48);
            if octet > 255 || i - start > 2 {
                return 0;
            }
            i = i + 1;
        }
        if i == start || (i - start > 1 && b(src + start) == 48) {
            return 0;
        }
        ip = (ip << 8) | octet;
        parts = parts + 1;
        if i < n && (b(src + i) != 46 || i + 1 == n) {
            return 0;
        }
        i = i + 1;
    }
    if parts == 4 {
        ip
    } else {
        0
    }
}
fn append(dst: u64, src: u64) -> u64 {
    let mut i = 0u64;
    while b(src + i) != 0 {
        set(dst + i, b(src + i));
        i = i + 1;
    }
    dst + i
}
impl Target {
    pub(super) fn new() -> Self {
        Self {
            secure: false,
            ip: 0,
            port: 80,
            host: 0,
            name_len: 0,
            authority: 0,
            path: 0,
            path_len: 0,
        }
    }
    pub(super) fn parse(&mut self, src: u64, n: u64) -> bool {
        self.secure = n >= 9 && text_eq(src, 8, b"https://\0" as *const _ as u64);
        if self.secure {
            self.port = 443;
        } else if n < 8 || !text_eq(src, 7, b"http://\0" as *const _ as u64) {
            return false;
        }
        let mut i = if self.secure { 8u64 } else { 7 };
        let host = src + i;
        let mut end = src + n;
        while i < n {
            let c = b(src + i);
            if c <= 32 || c > 126 || c == 92 {
                return false;
            }
            if c == 35 && end == src + n {
                end = src + i;
            }
            i = i + 1;
        }
        let mut p = host;
        let mut label = 0u64;
        let mut numeric = true;
        while p < end {
            let c = fold(b(p));
            if c == 47 || c == 58 || c == 63 {
                break;
            }
            if c == 46 {
                if label == 0 || b(p - 1) == 45 {
                    return false;
                }
                label = 0;
            } else {
                if !digit(c) {
                    if !(c >= 97 && c <= 122) && !(c == 45 && label != 0) {
                        return false;
                    }
                    numeric = false;
                }
                label = label + 1;
                if label > 63 {
                    return false;
                }
            }
            p = p + 1;
        }
        if label == 0 || p - host > 253 || b(p - 1) == 45 {
            return false;
        }
        self.host = host;
        self.name_len = p - host;
        if numeric {
            self.ip = address(host, p - host);
            if !usable(self.ip) {
                return false;
            }
        }
        if p < end && b(p) == 58 {
            p = p + 1;
            let mut value = 0u64;
            while p < end && digit(b(p)) {
                value = value * 10 + (b(p) - 48);
                if value > 65535 {
                    return false;
                }
                p = p + 1;
            }
            if value == 0 || (p < end && b(p) != 47 && b(p) != 63) {
                return false;
            }
            self.port = value;
        }
        self.authority = p - host;
        self.path = p;
        self.path_len = end - p;
        true
    }
    pub(super) fn request(&self, data: u64, count: u64) -> u64 {
        let mut p = append(
            REQUEST,
            if data != 0 {
                b"POST \0" as *const _ as u64
            } else {
                b"GET \0" as *const _ as u64
            },
        );
        if self.path_len == 0 || b(self.path) != 47 {
            set(p, 47);
            p = p + 1;
        }
        copy(p, self.path, self.path_len);
        p = append(
            p + self.path_len,
            b" HTTP/1.1\r\nHost: \0" as *const _ as u64,
        );
        copy(p, self.host, self.authority);
        p = p + self.authority;
        if self.secure && crate::browser::busy() {
            p = session::write_header(self, p);
            if p == 0 {
                return 0;
            }
        }
        if data != 0 {
            p = append(p, b"\r\nOrigin: https://\0" as *const _ as u64);
            copy(p, self.host, self.authority);
            p = append(
                p + self.authority,
                b"\r\nContent-Type: \0" as *const _ as u64,
            );
            let format = crate::browser::api_type();
            p = append(
                p,
                if format == 1 {
                    b"text/plain;charset=UTF-8\0" as *const _ as u64
                } else if format == 2 {
                    b"application/json\0" as *const _ as u64
                } else {
                    b"application/x-www-form-urlencoded\0" as *const _ as u64
                },
            );
            p = append(p, b"\r\nContent-Length: \0" as *const _ as u64);
            let mut k = 1000u64;
            let mut left = count;
            while k > 1 && k > count {
                k = crate::paint::div(k, 10);
            }
            while k > 0 {
                let v = crate::paint::div(left, k);
                set(p, 48 + v);
                p = p + 1;
                left = left - v * k;
                k = crate::paint::div(k, 10);
            }
        }
        let accept = if crate::browser::api_active() {
            b"\r\nAccept: application/json, text/plain\r\nAccept-Encoding: gzip, identity\r\nConnection: close\r\n\r\n\0" as *const _ as u64
        } else if crate::browser::busy() {
            b"\r\nAccept: text/html, text/plain, */*;q=0.1\r\nAccept-Encoding: gzip, identity\r\nConnection: close\r\n\r\n\0" as *const _ as u64
        } else {
            b"\r\nAccept: text/html, text/plain, */*;q=0.1\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n\0" as *const _ as u64
        };
        p = append(p, accept);
        if count > 0 {
            copy(p, data, count);
        }
        p - REQUEST + count
    }
}

fn line(p: u64, end: u64) -> u64 {
    let mut i = p;
    while i + 1 < end {
        if u16be(i) == 0x0d0a {
            return i;
        }
        i = i + 1;
    }
    0
}
fn number(p: u64, end: u64, base: u64) -> u64 {
    if p == end {
        return LIMIT;
    }
    let mut i = p;
    let mut value = 0u64;
    while i < end {
        let c = fold(b(i));
        let v = if digit(c) {
            c - 48
        } else if c >= 97 && c <= 102 {
            c - 87
        } else {
            return LIMIT;
        };
        if v >= base {
            return LIMIT;
        }
        if value > WINDOW {
            return WINDOW + 1;
        }
        value = value * base + v;
        i = i + 1;
    }
    value
}
fn space(c: u64) -> bool {
    c == 32 || c == 9
}

// Honor an explicit legacy HTML encoding without applying it to scripts,
// stylesheets, binary assets or API JSON. Only parse a single charset
// parameter. Other content types and absent declarations remain UTF-8.
fn latin_html(start: u64, mut p: u64, end: u64) -> bool {
    if !text_eq(start, p - start, b"text/html\0" as *const _ as u64) {
        return false;
    }
    while p < end && space(b(p)) {
        p = p + 1;
    }
    if p == end || b(p) != 59 {
        return false;
    }
    p = p + 1;
    while p < end && space(b(p)) {
        p = p + 1;
    }
    if p + 7 >= end || !text_eq(p, 7, b"charset\0" as *const _ as u64) {
        return false;
    }
    p = p + 7;
    while p < end && space(b(p)) {
        p = p + 1;
    }
    if p == end || b(p) != 61 {
        return false;
    }
    p = p + 1;
    while p < end && space(b(p)) {
        p = p + 1;
    }
    let mut stop = end;
    if p + 1 < stop && b(p) == 34 && b(stop - 1) == 34 {
        p = p + 1;
        stop = stop - 1;
    }
    text_eq(p, stop - p, b"iso-8859-1\0" as *const _ as u64)
        || text_eq(p, stop - p, b"latin1\0" as *const _ as u64)
}

pub(super) struct Reader {
    response_code: u64,
    scan: u64,
    start: u64,
    len: u64,
    chunked: bool,
    cursor: u64,
    written: u64,
    trailers: bool,
    pub result: u64,
}
impl Reader {
    pub(super) fn new() -> Self {
        Self {
            response_code: 200,
            scan: 0,
            start: 0,
            len: LIMIT,
            chunked: false,
            cursor: 0,
            written: 0,
            trailers: false,
            result: 0,
        }
    }

    fn header(&mut self, end: u64, cap: u64) -> u64 {
        let first = line(RESPONSE, end);
        if first < RESPONSE + 12
            || (!text_eq(RESPONSE, 9, b"http/1.1 \0" as *const _ as u64)
                && !text_eq(RESPONSE, 9, b"http/1.0 \0" as *const _ as u64))
            || (first > RESPONSE + 12 && b(RESPONSE + 12) != 32)
        {
            return 5;
        }
        let code = number(RESPONSE + 9, RESPONSE + 12, 10);
        if code < 100 || code > 599 {
            return 5;
        }
        let with_body =
            code == 200 || (crate::browser::api_active() && (api_success(code) || api_error(code)));
        if !with_body && !redirect_status(code) && code != 204 && code != 401 {
            return code;
        }
        let mut p = first + 2;
        while p + 2 < end {
            let stop = line(p, end);
            if stop <= p {
                return 5;
            }
            let mut sep = p;
            while sep < stop && b(sep) != 58 {
                if b(sep) <= 32 || b(sep) >= 127 {
                    return 5;
                }
                sep = sep + 1;
            }
            if sep == p || sep == stop {
                return 5;
            }
            let mut start = sep + 1;
            let mut last = stop;
            while start < last && space(b(start)) {
                start = start + 1;
            }
            while last > start && space(b(last - 1)) {
                last = last - 1;
            }
            let mut k = start;
            while k < last {
                if (b(k) < 32 && b(k) != 9) || b(k) == 127 {
                    return 5;
                }
                k = k + 1;
            }
            if text_eq(p, sep - p, b"content-type\0" as *const _ as u64) {
                if at(MIME) != 0 {
                    return 5;
                }
                let mut e = start;
                while e < last && b(e) != 59 {
                    e = e + 1;
                }
                while e > start && space(b(e - 1)) {
                    e = e - 1;
                }
                let size = e - start;
                let kind = if text_eq(start, size, b"image/png\0" as *const _ as u64)
                    || text_eq(start, size, b"image/bmp\0" as *const _ as u64)
                    || text_eq(start, size, b"image/x-ms-bmp\0" as *const _ as u64)
                    || text_eq(start, size, b"image/gif\0" as *const _ as u64)
                    || text_eq(start, size, b"image/jpeg\0" as *const _ as u64)
                {
                    1
                } else if text_eq(start, size, b"text/javascript\0" as *const _ as u64)
                    || text_eq(start, size, b"application/javascript\0" as *const _ as u64)
                {
                    2
                } else if text_eq(start, size, b"text/css\0" as *const _ as u64) {
                    3
                } else if text_eq(start, size, b"text/plain\0" as *const _ as u64)
                    || text_eq(start, size, b"application/json\0" as *const _ as u64)
                {
                    crate::app_abi::WEB_FETCH_KIND
                } else {
                    5
                };
                save(MIME, kind);
                if latin_html(start, e, last) {
                    save(LATIN1, 1);
                }
            } else if text_eq(p, sep - p, b"content-length\0" as *const _ as u64) {
                if self.len != LIMIT {
                    return 5;
                }
                self.len = number(start, last, 10);
                if self.len == LIMIT {
                    return 5;
                }
            } else if text_eq(p, sep - p, b"transfer-encoding\0" as *const _ as u64) {
                if self.chunked || !text_eq(start, last - start, b"chunked\0" as *const _ as u64) {
                    return 7;
                }
                self.chunked = true;
            } else if text_eq(p, sep - p, b"content-encoding\0" as *const _ as u64) {
                if at(ENCODING) != 0 {
                    return 7;
                }
                if text_eq(start, last - start, b"identity\0" as *const _ as u64) {
                    save(ENCODING, 1);
                } else if crate::browser::busy()
                    && text_eq(start, last - start, b"gzip\0" as *const _ as u64)
                {
                    save(ENCODING, 2);
                } else {
                    return 7;
                }
            }
            p = stop + 2;
        }
        if self.len != LIMIT {
            if self.chunked {
                return 5;
            }
            if self.len > cap {
                return 6;
            }
        }
        session::validated(end);
        if with_body {
            self.response_code = code;
            0
        } else {
            code
        }
    }

    fn chunks(&mut self, end: u64, cap: u64) -> u64 {
        while self.cursor < end {
            let stop = line(self.cursor, end);
            if stop == 0 {
                return 0;
            }
            if self.trailers {
                if stop == self.cursor {
                    return 200;
                }
                self.cursor = stop + 2;
                continue;
            }
            let mut p = self.cursor;
            while p < stop && b(p) != 59 {
                p = p + 1;
            }
            let n = number(self.cursor, p, 16);
            if n == LIMIT {
                return 5;
            }
            if n > cap - self.written {
                return 6;
            }
            if n == 0 {
                self.trailers = true;
                self.cursor = stop + 2;
                continue;
            }
            if stop + 4 + n > end {
                return 0;
            }
            if u16be(stop + 2 + n) != 0x0d0a {
                return 5;
            }
            copy(BODY + self.written, stop + 2, n);
            self.written = self.written + n;
            self.cursor = stop + 4 + n;
        }
        0
    }

    pub(super) fn consume(&mut self, n: u64, closed: bool, dst: u64, cap: u64) -> bool {
        let end = RESPONSE + n;
        if self.start == 0 {
            while self.scan + 4 <= n && self.scan + 4 <= HEAD_MAX {
                if u32be(RESPONSE + self.scan) == 0x0d0a_0d0a {
                    self.start = RESPONSE + self.scan + 4;
                    self.cursor = self.start;
                    break;
                }
                self.scan = self.scan + 1;
            }
            if self.start == 0 {
                if n >= HEAD_MAX {
                    error(6);
                    return true;
                }
                if closed {
                    error(5);
                    return true;
                }
                return false;
            }
            let code = self.header(self.start, cap);
            if code != 0 {
                error(code);
                return true;
            }
        }
        if self.chunked {
            let code = self.chunks(end, cap);
            if code != 200 {
                if code != 0 || closed {
                    error(if code == 0 { 5 } else { code });
                    return true;
                }
                return false;
            }
            self.result = self.written;
            copy(dst, BODY, self.result);
        } else {
            let got = end - self.start;
            if got > cap {
                error(6);
                return true;
            }
            if self.len == LIMIT {
                if !closed {
                    return false;
                }
            } else if got != self.len {
                if closed || got > self.len {
                    error(5);
                    return true;
                }
                return false;
            }
            self.result = got;
            copy(dst, self.start, got);
        }
        save(STATUS, self.response_code);
        true
    }
}
