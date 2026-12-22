//! Bounded TCP client following RFC 9293 for one HTTP request.
//! Stop-and-wait for short GETs, cumulative ACKs and sequence checks.
//! No listeners, persistent connections or offloads.
use super::*;

const FIN: u64 = 1;
const SYN: u64 = 2;
const RST: u64 = 4;
const PSH: u64 = 8;
const ACK: u64 = 16;

struct Client {
    peer: u64,
    remote: u64,
    local: u64,
    seq: u64,
    ack: u64,
    mss: u64,
}

impl Client {
    fn send(&self, flags: u64, src: u64, n: u64) -> bool {
        if !online() {
            return false;
        }
        let p = link::PAYLOAD;
        let h = if flags & SYN != 0 { 24u64 } else { 20u64 };
        if n > 1460 || h + n > 1480 {
            return false;
        }
        put16(p, self.local);
        put16(p + 2, self.remote);
        put32(p + 4, self.seq);
        put32(p + 8, self.ack);
        set(p + 12, h << 2);
        set(p + 13, flags);
        put16(p + 14, 16384);
        put32(p + 16, 0);
        if h == 24 {
            put32(p + 20, 0x0204_05b4);
        }
        copy(p + h, src, n);
        link::send(self.peer, 6, h + n)
    }

    fn recv(&self, until: u64, p: &mut u64) -> u64 {
        while ticks() < until && !crate::browser::cooperate() {
            let n = link::packet(self.peer, 6, until, p);
            if n == 0 {
                break;
            }
            let h = (b(*p + 12) >> 4) << 2;
            if h >= 20 && h <= n && u16be(*p) == self.remote && u16be(*p + 2) == self.local {
                return n;
            }
        }
        0
    }

    fn options(&mut self, mut p: u64, end: u64) -> bool {
        while p < end {
            let kind = b(p);
            if kind == 0 {
                break;
            }
            if kind == 1 {
                p = p + 1;
                continue;
            }
            if p + 2 > end {
                return false;
            }
            let len = b(p + 1);
            if len < 2 || p + len > end {
                return false;
            }
            if kind == 2 {
                if len != 4 {
                    return false;
                }
                let mss = u16be(p + 2);
                if mss < 64 {
                    return false;
                }
                self.mss = if mss > 1460 { 1460 } else { mss };
            }
            p = p + len;
        }
        true
    }

    fn connect(&mut self) -> bool {
        let mut attempt = 0u64;
        let mut p = 0u64;
        while attempt < 3 && !crate::browser::cooperate() {
            if !self.send(SYN, 0, 0) {
                return false;
            }
            let until = ticks() + second();
            while self.recv(until, &mut p) != 0 {
                let flags = b(p + 13);
                if flags & ACK == 0 || u32be(p + 8) != (self.seq + 1) & MASK {
                    continue;
                }
                if flags & RST != 0 {
                    return false;
                }
                if flags & (SYN | FIN) != SYN {
                    continue;
                }
                if !self.options(p + 20, p + ((b(p + 12) >> 4) << 2)) {
                    return false;
                }
                self.ack = (u32be(p + 4) + 1) & MASK;
                self.seq = (self.seq + 1) & MASK;
                return self.send(ACK, 0, 0);
            }
            attempt = attempt + 1;
        }
        false
    }

    fn close(&mut self, finished: bool) {
        if !self.send(FIN | ACK, 0, 0) || finished {
            return;
        }
        self.seq = (self.seq + 1) & MASK;
        let mut p = 0u64;
        let until = ticks() + (second() >> 4);
        while self.recv(until, &mut p) != 0 {
            if b(p + 13) & RST != 0 {
                return;
            }
            if b(p + 13) & FIN != 0 && u32be(p + 4) == self.ack {
                self.ack = (self.ack + 1) & MASK;
                self.send(ACK, 0, 0);
                return;
            }
        }
    }

    fn exchange(
        &mut self,
        target: &http::Target,
        modulus: u64,
        request: u64,
        dst: u64,
        cap: u64,
    ) -> u64 {
        let secure = target.secure;
        let mut session = tls::Session::new(request, modulus);
        let source = if secure { tls::TX } else { REQUEST };
        let mut size = if secure {
            session.hello(target)
        } else {
            request
        };
        if size == 0 {
            return error(11);
        }
        let mut reader = http::Reader::new();
        let mut received = 0u64;
        let mut sent = 0u64;
        let mut retries = 0u64;
        let mut p = 0u64;
        let end = ticks() + second() * if secure { 12 } else { 6 };
        while ticks() < end && !crate::browser::cooperate() {
            let left = size - sent;
            let n = if left > self.mss { self.mss } else { left };
            if n > 0 {
                if retries >= 3 || !self.send(PSH | ACK, source + sent, n) {
                    break;
                }
                retries = retries + 1;
            }
            let deadline = ticks() + second();
            let until = if n == 0 || deadline > end {
                end
            } else {
                deadline
            };
            while ticks() < until && !crate::browser::cooperate() {
                let len = self.recv(until, &mut p);
                if len == 0 {
                    break;
                }
                let flags = b(p + 13);
                let seq = u32be(p + 4);
                if flags & RST != 0 {
                    if seq == self.ack {
                        return error(4);
                    }
                    continue;
                }
                let h = (b(p + 12) >> 4) << 2;
                let fin = flags & FIN != 0;
                // A retransmitted segment may contain both acknowledged and new
                // data. When there is a gap, skip modulo 2^32 exceeds every
                // possible segment length.
                let skip = (self.ack - seq) & MASK;
                if flags & ACK == 0
                    || flags & SYN != 0
                    || skip > len - h
                    || (skip > 0 && skip == len - h && !fin)
                {
                    if !self.send(ACK, 0, 0) {
                        return error(4);
                    }
                    continue;
                }
                let delta = (u32be(p + 8) - self.seq) & MASK;
                if delta > n {
                    continue;
                }
                if delta > 0 {
                    sent = sent + delta;
                    self.seq = (self.seq + delta) & MASK;
                    retries = 0;
                }
                let data = len - h - skip;
                if data > 0 || fin {
                    self.ack = (self.ack + data + if fin { 1 } else { 0 }) & MASK;
                    if secure {
                        if !session.feed(p + h + skip, data) {
                            self.send(RST | ACK, 0, 0);
                            return error(11);
                        }
                        if session.pending != 0 {
                            if fin || sent != size {
                                return error(11);
                            }
                            size = session.pending;
                            session.pending = 0;
                            sent = 0;
                            retries = 0;
                            if !self.send(ACK, 0, 0) {
                                return error(4);
                            }
                            break;
                        }
                        received = session.received;
                    } else {
                        if data > WINDOW - received {
                            self.send(RST | ACK, 0, 0);
                            return error(6);
                        }
                        copy(RESPONSE + received, p + h + skip, data);
                        received = received + data;
                    }
                    // A TCP FIN alone cannot authenticate an incomplete TLS
                    // response without a length field.
                    let closed = if secure { session.closed } else { fin };
                    if reader.consume(received, closed, dst, cap) {
                        if status() == 200
                            || (crate::browser::api_active()
                                && (api_success(status()) || api_error(status())))
                        {
                            if secure && sent == size {
                                let size = tls::goodbye();
                                if size > 0 && self.send(PSH | ACK, source, size) {
                                    self.seq = (self.seq + size) & MASK;
                                }
                            }
                            self.close(fin);
                        } else {
                            self.send(RST | ACK, 0, 0);
                        }
                        return reader.result;
                    }
                    if secure && fin {
                        return error(11);
                    }
                    if !self.send(ACK, 0, 0) {
                        return error(4);
                    }
                }
                if delta > 0 {
                    break;
                }
            }
        }
        self.send(RST | ACK, 0, 0);
        error(4)
    }
}

pub(super) fn fetch(target: &http::Target, size: u64, dst: u64, cap: u64, modulus: u64) -> u64 {
    let mut client = Client {
        peer: target.ip,
        remote: target.port,
        local: port(),
        seq: ticks() & MASK,
        ack: 0,
        mss: 536,
    };
    if !client.connect() {
        return error(4);
    }
    client.exchange(target, modulus, size, dst, cap)
}

#[path = "wire.rs"]
pub(crate) mod wire;
