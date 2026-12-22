//! PublicKeyCredential JSON input. No URL, origin, private key or user
//! presence bit can be supplied by a script. Only the browser and EL1 can
//! complete the operation. Unknown requirements are never silently dropped.
use super::*;

const CREATE: u64 = 1;
const GET: u64 = 2;
const RP: u64 = 3;
const USER: u64 = 4;
const SELECT: u64 = 5;
const DESCRIPTOR: u64 = 6;
const ALGORITHM: u64 = 7;
// Request policy at packet offset 48. Only EL1 can attest that verification
// actually succeeded. A GET without a credential ID asks for discovery.
const REQUIRE_UV: u64 = 1;
const RESIDENT: u64 = 2;

fn matches(v: u64, name: u64) -> bool {
    v >= STR && same(v & MASK, size(v), name, string(name))
}

// Unpadded base64url, with a unique representation even for a partial
// final quantum. Enforce each field's size before writing to the packet.
fn decode(v: u64, dst: u64, max: u64) -> u64 {
    if v < STR || size(v) & 3 == 1 {
        return 0;
    }
    let mut i = 0u64;
    let mut count = 0u64;
    let mut buf = 0u64;
    let mut bits = 0u64;
    while i < size(v) {
        let c = byte((v & MASK) + i);
        let x = if c >= 65 && c <= 90 {
            c - 65
        } else if c >= 97 && c <= 122 {
            c - 71
        } else if c >= 48 && c <= 57 {
            c + 4
        } else if c == 45 {
            62
        } else if c == 95 {
            63
        } else {
            return 0;
        };
        buf = (buf << 6) | x;
        bits = bits + 6;
        if bits >= 8 {
            if count == max {
                return 0;
            }
            bits = bits - 8;
            put(dst + count, (buf >> bits) & 255);
            count = count + 1;
            buf = buf & ((1u64 << bits) - 1);
        }
        i = i + 1;
    }
    if buf == 0 {
        count
    } else {
        0
    }
}

fn rp_id(v: u64, dst: u64) -> bool {
    if v < STR || size(v) == 0 || size(v) > 253 {
        return false;
    }
    let mut i = 0u64;
    while i < size(v) {
        let c = byte((v & MASK) + i);
        if !(c >= 97 && c <= 122 || c >= 48 && c <= 57 || c == 45 || c == 46) {
            return false;
        }
        i = i + 1;
    }
    copy(dst + 192, v & MASK, size(v));
    set(dst + 16, size(v));
    true
}

impl Reader {
    fn list(&mut self, kind: u64, dst: u64, empty: bool) -> bool {
        if !self.take(91) {
            return false;
        }
        self.skip();
        if self.take(93) {
            return empty;
        }
        let mut supported = false;
        let mut count = 0u64;
        loop {
            let item = self.dictionary(kind, dst);
            if item == 0 {
                return false;
            }
            count = count + 1;
            supported = supported || item == 1;
            self.skip();
            if self.take(93) {
                return supported;
            }
            if kind != ALGORITHM || count >= 16 || !self.take(44) {
                return false;
            }
            self.skip();
        }
    }

    fn local_transport(&mut self) -> bool {
        if !self.take(91) {
            return false;
        }
        self.skip();
        if self.take(93) {
            return true;
        }
        let mut local = false;
        loop {
            let name = self.quoted();
            if name < STR {
                return false;
            }
            local = local || matches(name, ptr!(b"internal\0"));
            self.skip();
            if self.take(93) {
                return local;
            }
            if !self.take(44) {
                return false;
            }
            self.skip();
        }
    }

    // Only the schema below enters a nested dictionary, never arbitrary
    // input. Return 2 for a well-formed alternative algorithm we must skip.
    fn dictionary(&mut self, kind: u64, dst: u64) -> u64 {
        if !self.take(123) {
            return 0;
        }
        self.skip();
        let mut seen = 0u64;
        let mut result = 1u64;
        let mut legacy_resident = false;
        if self.take(125) {
            return if kind == SELECT { 1 } else { 0 };
        }
        loop {
            let key = self.quoted();
            self.skip();
            if key < STR || !self.take(58) {
                return 0;
            }
            self.skip();
            // Quoted values reuse the key's scratch space. Select each
            // field before reading its value. One distinct bit per name.
            let field = if (kind == CREATE || kind == GET) && matches(key, ptr!(b"challenge\0")) {
                let n = decode(self.quoted(), dst + 64, 128);
                if n < 16 {
                    return 0;
                }
                set(dst + 8, n);
                1u64
            } else if kind == CREATE && matches(key, ptr!(b"rp\0")) {
                if self.dictionary(RP, dst) != 1 {
                    return 0;
                }
                2
            } else if kind == CREATE && matches(key, ptr!(b"user\0")) {
                if self.dictionary(USER, dst) != 1 {
                    return 0;
                }
                4
            } else if kind == CREATE && matches(key, ptr!(b"pubKeyCredParams\0")) {
                if !self.list(ALGORITHM, dst, false) {
                    return 0;
                }
                8
            } else if kind == CREATE && matches(key, ptr!(b"excludeCredentials\0")) {
                if !self.list(DESCRIPTOR, dst, true) {
                    return 0;
                }
                16
            } else if kind == CREATE && matches(key, ptr!(b"authenticatorSelection\0")) {
                if self.dictionary(SELECT, dst) != 1 {
                    return 0;
                }
                32
            } else if kind == CREATE && matches(key, ptr!(b"attestation\0")) {
                if !matches(self.quoted(), ptr!(b"none\0")) {
                    return 0;
                }
                64
            } else if kind == GET && matches(key, ptr!(b"allowCredentials\0")) {
                if !self.list(DESCRIPTOR, dst, true) {
                    return 0;
                }
                2
            } else if (kind == GET && matches(key, ptr!(b"rpId\0")))
                || (kind == RP && matches(key, ptr!(b"id\0")))
            {
                if !rp_id(self.quoted(), dst) {
                    return 0;
                }
                4
            } else if (kind == GET || kind == SELECT) && matches(key, ptr!(b"userVerification\0")) {
                let v = self.quoted();
                if matches(v, ptr!(b"required\0")) {
                    set(dst + 48, get(dst + 48) | REQUIRE_UV);
                } else if !matches(v, ptr!(b"discouraged\0")) && !matches(v, ptr!(b"preferred\0")) {
                    return 0;
                }
                8
            } else if (kind == CREATE || kind == GET) && matches(key, ptr!(b"timeout\0")) {
                let n = self.read(0);
                if n <= ZERO || n > 2 * ZERO {
                    return 0;
                }
                set(dst + 40, n - ZERO);
                128
            } else if (kind == CREATE || kind == GET) && matches(key, ptr!(b"extensions\0")) {
                if !self.take(123) {
                    return 0;
                }
                self.skip();
                if !self.take(125) {
                    return 0;
                }
                256
            } else if (kind == RP || kind == USER) && matches(key, ptr!(b"name\0")) {
                let v = self.quoted();
                if v < STR || size(v) == 0 {
                    return 0;
                }
                1
            } else if kind == USER && matches(key, ptr!(b"displayName\0")) {
                if self.quoted() < STR {
                    return 0;
                }
                2
            } else if kind == USER && matches(key, ptr!(b"id\0")) {
                let n = decode(self.quoted(), dst + 448, 64);
                if n == 0 {
                    return 0;
                }
                set(dst + 24, n);
                4
            } else if kind == SELECT && matches(key, ptr!(b"residentKey\0")) {
                let v = self.quoted();
                if matches(v, ptr!(b"required\0")) || matches(v, ptr!(b"preferred\0")) {
                    set(dst + 48, get(dst + 48) | RESIDENT);
                } else if !matches(v, ptr!(b"discouraged\0")) {
                    return 0;
                }
                1
            } else if kind == SELECT && matches(key, ptr!(b"requireResidentKey\0")) {
                let v = self.read(0);
                if v != TRUE && v != FALSE {
                    return 0;
                }
                legacy_resident = v == TRUE;
                2
            } else if kind == SELECT && matches(key, ptr!(b"authenticatorAttachment\0")) {
                if !matches(self.quoted(), ptr!(b"platform\0")) {
                    return 0;
                }
                4
            } else if (kind == DESCRIPTOR || kind == ALGORITHM) && matches(key, ptr!(b"type\0")) {
                if !matches(self.quoted(), ptr!(b"public-key\0")) {
                    return 0;
                }
                1
            } else if kind == DESCRIPTOR && matches(key, ptr!(b"id\0")) {
                if decode(self.quoted(), dst + 512, 32) != 32 {
                    return 0;
                }
                set(dst + 32, 32);
                2
            } else if kind == DESCRIPTOR && matches(key, ptr!(b"transports\0")) {
                if !self.local_transport() {
                    return 0;
                }
                4
            } else if kind == ALGORITHM && matches(key, ptr!(b"alg\0")) {
                let alg = self.read(0);
                if alg > 2 * ZERO {
                    return 0;
                }
                if alg != ZERO - 8 {
                    result = 2;
                }
                2
            } else {
                return 0;
            };
            if seen & field != 0 {
                return 0;
            }
            seen = seen | field;
            self.skip();
            if self.take(125) {
                break;
            }
            if !self.take(44) {
                return 0;
            }
            self.skip();
        }
        // The legacy boolean is a fallback only if residentKey was omitted.
        if kind == SELECT && seen & 1 == 0 && legacy_resident {
            set(dst + 48, get(dst + 48) | RESIDENT);
        }
        let required = match kind {
            CREATE => 15,
            USER => 7,
            RP | GET => 1,
            SELECT => 0,
            _ => 3,
        };
        if seen & required == required {
            result
        } else {
            0
        }
    }
}

impl Engine {
    // parse*FromJSON validates immediately. Keep immutable bytes in their
    // original JSON form until a fresh request is proposed to the browser.
    pub(in super::super) fn credential_options(
        &mut self,
        value: u64,
        op: u64,
        packet: u64,
    ) -> bool {
        if !self.valid(value) || get(self.d + TLS_OK) != 1 {
            return false;
        }
        let mut r = self.container(value);
        let wrapped = packet != 0;
        let dst = if wrapped {
            packet
        } else {
            self.fetch + fetch::TEMP_OPTIONS
        };
        if wrapped {
            if !r.take(123) {
                return false;
            }
            r.skip();
            if !matches(r.quoted(), ptr!(b"publicKey\0")) {
                return false;
            }
            r.skip();
            if !r.take(58) {
                return false;
            }
            r.skip();
        }
        wipe(dst, dst + 544);
        let valid = r.dictionary(op, dst) == 1;
        r.skip();
        if !valid || (wrapped && !r.take(125)) || r.p != r.end {
            wipe(dst, dst + 544);
            return false;
        }
        if wrapped {
            set(dst, op);
        } else {
            wipe(dst, dst + 544);
        }
        true
    }
}
