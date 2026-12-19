//! SentencePiece für druckbares ASCII, mit Leerzeichenmarker und Byte-Fallback.
//! Bei eingebetteter Merge-Liste bestimmt deren Reihenfolge die Priorität.
use super::*;
const PAIRS: u64 = BUFFER + 8192;
const MASK: u64 = 262143;
const MISSING: u64 = 0xffffffff;

fn hash(a: u64, len: u64) -> u64 {
    let mut x = 1u64;
    let mut i = 0u64;
    while i < len {
        x = x * 65599 + byte(a + i);
        i = i + 1;
    }
    (x + (x >> 19) + (x >> 38)) & MASK
}
fn insert(table: u64, a: u64, len: u64, value: u64) -> bool {
    let slot = hash(a, len);
    let mut n = 0u64;
    while n < 256 {
        let p = table + 8 * ((slot + n) & MASK);
        if word(p) == 0 {
            store(p, value);
            return true;
        }
        n = n + 1;
    }
    false
}
pub(super) fn index(m: &Model) -> bool {
    let mut i = 0u64;
    while i <= MASK {
        store(m.work + HASH + i * 8, 0);
        if m.merge_count > 0 {
            store(m.work + PAIRS + i * 8, 0);
        }
        i = i + 1;
    }
    i = 0;
    while i < m.vocab {
        let p = word(m.work + INDEX + i * 8);
        let len = wide(p);
        if len > 0 && !insert(m.work + HASH, p + 8, len, i + 1) {
            return false;
        }
        i = i + 1;
    }
    let mut p = m.merges;
    i = 0;
    while i < m.merge_count {
        let size = wide(p);
        if p - m.merges >= MISSING
            || size > 8192
            || !insert(
                m.work + PAIRS,
                p + 8,
                size,
                ((i + 1) << 32) | (p - m.merges),
            )
        {
            return false;
        }
        p = p + 8 + size;
        i = i + 1;
    }
    true
}
fn lookup(m: &Model, a: u64, n: u64, pair: bool) -> u64 {
    let table = m.work + if pair { PAIRS } else { HASH };
    let slot = hash(a, n);
    let mut i = 0u64;
    while i < 256 {
        let cell = word(table + 8 * ((slot + i) & MASK));
        if cell == 0 {
            return MISSING;
        }
        let p = if pair {
            m.merges + (cell & 0xffffffff)
        } else {
            word(m.work + INDEX + (cell - 1) * 8)
        };
        if wide(p) == n {
            let mut j = 0u64;
            while j < n && byte(p + 8 + j) == byte(a + j) {
                j = j + 1;
            }
            if j == n {
                return if pair { (cell >> 32) - 1 } else { cell - 1 };
            }
        }
        i = i + 1;
    }
    MISSING
}
fn hex(n: u64) -> u64 {
    if n < 10 {
        48 + n
    } else {
        55 + n
    }
}
fn unhex(n: u64) -> u64 {
    if n >= 48 && n <= 57 {
        return n - 48;
    }
    if n >= 65 && n <= 70 {
        return n - 55;
    }
    256
}
fn fallback(m: &Model, c: u64) -> u64 {
    let p = m.work + BUFFER + 7000;
    put(p, 60);
    put(p + 1, 48);
    put(p + 2, 120);
    put(p + 3, hex(c >> 4));
    put(p + 4, hex(c & 15));
    put(p + 5, 62);
    lookup(m, p, 6, false)
}
fn merge_rank(m: &Model, a: u64, n: u64, split: u64) -> u64 {
    let tmp = m.work + BUFFER + 6000;
    let mut j = 0u64;
    while j < n {
        put(tmp + j + if j >= split { 1 } else { 0 }, byte(a + j));
        j = j + 1;
    }
    put(tmp + split, 32);
    lookup(m, tmp, n + 1, true)
}
pub(super) fn encode(m: &Model, text: u64, len: u64) -> u64 {
    let ids = m.work + BUFFER;
    let spans = ids + 2048;
    let input = ids + 4096;
    let mut n = 0u64;
    let mut end = input;
    let mut i = 0u64;
    let prefix = if m.prefix { 1u64 } else { 0u64 };
    while i < len + prefix {
        let c = if i < prefix {
            32
        } else {
            byte(text + i - prefix)
        };
        if c < 32 || c > 126 {
            return 0;
        }
        store(spans + n * 8, end);
        if c == 32 {
            put(end, 226);
            put(end + 1, 150);
            put(end + 2, 129);
            end = end + 3;
        } else {
            put(end, c);
            end = end + 1;
        }
        i = i + 1;
        n = n + 1;
    }
    store(spans + n * 8, end);
    // Ein Scan pro Verschmelzung. Höchstens 129 Startsymbole.
    while n > 1 {
        let mut best = NONE;
        let mut high = 0.0f32;
        i = 0;
        while i + 1 < n {
            let a = word(spans + i * 8);
            let stop = word(spans + (i + 2) * 8);
            let id = lookup(m, a, stop - a, false);
            if id != MISSING {
                let rank = if m.merge_count == 0 {
                    0
                } else {
                    merge_rank(m, a, stop - a, word(spans + (i + 1) * 8) - a)
                };
                if rank != MISSING {
                    let score = if m.merge_count == 0 {
                        as_float(scalar(m.scores + 4 * id))
                    } else {
                        0.0 - (rank as f32)
                    };
                    if best == NONE || score > high {
                        best = i;
                        high = score;
                    }
                }
            }
            i = i + 1;
        }
        if best == NONE {
            break;
        }
        i = best + 1;
        while i < n {
            store(spans + 8 * i, word(spans + 8 * (i + 1)));
            i = i + 1;
        }
        n = n - 1;
    }
    let mut count = 0u64;
    if m.add_bos {
        store(ids, m.bos);
        count = 1;
    }
    i = 0;
    while i < n {
        let mut a = word(spans + 8 * i);
        let stop = word(spans + 8 * (i + 1));
        let id = lookup(m, a, stop - a, false);
        if id == MISSING {
            while a < stop {
                let item = fallback(m, byte(a));
                if item == MISSING || count >= MAX_TOKENS {
                    return 0;
                }
                store(ids + 8 * count, item);
                count = count + 1;
                a = a + 1;
            }
        } else {
            if count >= MAX_TOKENS {
                return 0;
            }
            store(ids + 8 * count, id);
            count = count + 1;
        }
        i = i + 1;
    }
    count
}
pub(super) fn append(m: &Model, id: u64, out: u64, size: u64) -> u64 {
    let kind = if m.types == 0 {
        1
    } else {
        scalar(m.types + 4 * id)
    };
    if id == m.bos || kind == 3 || kind == 5 {
        return NONE;
    }
    let p = word(m.work + INDEX + 8 * id);
    let n = wide(p);
    let a = p + 8;
    let mut j = 0u64;
    let mut next = size;
    while j < n {
        let mut c = byte(a + j);
        if kind == 6 && n == 6 && j == 0 {
            c = 16 * unhex(byte(a + 3)) + unhex(byte(a + 4));
            j = 6;
        } else if c == 226 && j + 2 < n && byte(a + j + 1) == 150 && byte(a + j + 2) == 129 {
            c = 32;
            j = j + 3;
        } else {
            j = j + 1;
            if c >= 128 {
                while j < n && byte(a + j) & 192 == 128 {
                    j = j + 1;
                }
            }
        }
        if c == 10 || c == 9 || c == 13 {
            c = 32;
        }
        if c < 32 || c > 126 {
            c = 63;
        }
        if next >= 256 {
            return NONE;
        }
        if next > 0 || c != 32 {
            put(out + next, c);
            next = next + 1;
        }
    }
    next
}
