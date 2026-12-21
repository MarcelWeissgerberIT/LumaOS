//! Decode one scalar within a caller-supplied readable byte range.
//! Malformed or truncated sequences consume one byte and display as '?'.
pub struct Scalar {
    pub code: u64,
    pub len: u64,
}

pub fn decode(p: u64, remaining: u64) -> Scalar {
    if remaining == 0 {
        return Scalar { code: 0, len: 0 };
    }
    let first = unsafe { *(p as *const u8) as u64 };
    if first < 128 {
        return Scalar {
            code: first,
            len: 1,
        };
    }
    let invalid = Scalar { code: 63, len: 1 };
    if first < 194 || first > 244 {
        return invalid;
    }
    let len = if first < 224 {
        2u64
    } else if first < 240 {
        3u64
    } else {
        4u64
    };
    if remaining < len {
        return invalid;
    }
    let mut code = first & (127 >> len);
    let mut i = 1u64;
    while i < len {
        let c = unsafe { *((p + i) as *const u8) as u64 };
        if (c & 192) != 128 {
            return invalid;
        }
        code = (code << 6) | (c & 63);
        i = i + 1;
    }
    if (len == 3 && code < 2048)
        || (len == 4 && code < 65536)
        || (code >= 0xd800 && code <= 0xdfff)
        || code > 0x10ffff
    {
        return invalid;
    }
    Scalar { code, len }
}

// The regular monospaced editor and firmware use two cells for wide glyphs.
pub fn cells(c: u64) -> u64 {
    if c >= 256 {
        2
    } else {
        1
    }
}

pub fn previous(p: u64, end: u64) -> u64 {
    if end == 0 {
        return 0;
    }
    let mut i = end - 1;
    while i > 0 && end - i < 4 && (unsafe { *((p + i) as *const u8) as u64 } & 192) == 128 {
        i = i - 1;
    }
    if i + decode(p + i, end - i).len == end {
        i
    } else {
        end - 1
    }
}

pub fn prefix(p: u64, n: u64, limit: u64) -> u64 {
    if n <= limit {
        return n;
    }
    let mut i = 0u64;
    while i < limit {
        let next = i + decode(p + i, n - i).len;
        if next > limit {
            break;
        }
        i = next;
    }
    i
}

pub fn fixed_width(p: u64, n: u64) -> u64 {
    let mut i = 0u64;
    let mut width = 0u64;
    while i < n {
        let ch = decode(p + i, n - i);
        width = width + 12 * cells(ch.code);
        i = i + ch.len;
    }
    width
}

// Permit printable text, excluding C0/C1 and directional overrides.
pub fn printable(c: u64) -> bool {
    c >= 32 && (c < 127 || c >= 160) && (c < 0x202a || c > 0x202e) && (c < 0x2066 || c > 0x2069)
}
