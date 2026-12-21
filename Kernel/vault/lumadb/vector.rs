//! CPU 0's read-only semantic search. Callers must select only live records
//! in the authorized namespace. Inputs, scratch and IDs never leave EL1.
//! No calls to the language model or to a command processor occur here.
use crate::memory::{byte, read, write};
use crate::vault;

#[rustc_builtin_macro]
macro_rules! include_bytes {
    () => {};
}

// The fixed workspace lies between the MCP and Linux ABI buffers. One
// transient query and one streaming candidate, then at most 2,032 cached
// records. No persistent index is needed to recover an interrupted write.
const BASE: u64 = 0xcec0_0000;
const STRIDE: u64 = 1024;
const QUERY: u64 = BASE;
const DOC: u64 = QUERY + STRIDE;
const RANKS: u64 = DOC + STRIDE;
const HIGH: u64 = BASE + 4096;
const CACHE: u64 = HIGH + 4096;
const SLOTS: u64 = 2032;
const TOP: u64 = 3;
const CUTOFF: u64 = 22;

// Each vector contains its squared norm, token count, 80 context weights,
// then a sparse set of 40 word fingerprints for names and out-of-vocabulary
// text. The dimensions are disjoint. Each lexical coordinate has weight 8.
const NORM: u64 = 0;
const COUNT: u64 = 8;
const TOPICS: u64 = 80;
const TERMS: u64 = 40;
const DENSE: u64 = 16;
const SPARSE: u64 = DENSE + TOPICS * 8;
const LEXICAL: u64 = 8 * 8;
const UNKNOWN: u64 = 0xffff_ffff_ffff_ffff;

fn load(p: u64) -> u64 {
    unsafe { read(p) }
}
fn save(p: u64, n: u64) {
    unsafe { write(p, n) }
}

fn lookup<const N: usize>(data: &[u8; N], needle: u64) -> u64 {
    let ptr = data as *const _ as u64;
    let mut lo = 0u64;
    let mut hi = (N as u64) >> 4;
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let row = ptr + mid * 16;
        let key = load(row);
        if key == needle {
            return load(row + 8);
        }
        if key < needle {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    UNKNOWN
}

fn contains(doc: u64, h: u64) -> bool {
    let mut i = 0u64;
    while i < load(doc + COUNT) {
        if load(doc + SPARSE + i * 8) == h {
            return true;
        }
        i = i + 1;
    }
    false
}

fn term(doc: u64, h: u64) {
    let mut features = lookup(include_bytes!("../../llm/search-model.bin"), h);
    if features == 0 || contains(doc, h) {
        return;
    }
    let n = load(doc + COUNT);
    if n >= TERMS {
        return;
    }
    save(doc + SPARSE + n * 8, h);
    save(doc + COUNT, n + 1);
    if features == UNKNOWN {
        return;
    }
    while features != 0 {
        let id = features & 255;
        let weight = (features >> 8) & 255;
        if id == 0 || id > TOPICS || weight > 16 {
            return;
        }
        let p = doc + DENSE + (id - 1) * 8;
        save(p, load(p) + weight);
        features = features >> 16;
    }
}

fn encode(doc: u64, p: u64, n: u64) {
    if n == 0 || n > 128 || p == 0 || p > UNKNOWN - n {
        return;
    }
    let mut i = 0u64;
    let mut h = 0xcbf29ce484222325u64;
    let mut active = false;
    while i < n {
        let mut c = unsafe { byte(p + i) };
        if c >= 65 && c <= 90 {
            c = c + 32;
        }
        if (c >= 97 && c <= 122) || (c >= 48 && c <= 57) {
            active = true;
            h = (h ^ c) * 0x100000001b3;
        } else if active {
            term(doc, h);
            h = 0xcbf29ce484222325;
            active = false;
        }
        i = i + 1;
    }
    if active {
        term(doc, h);
    }
}

fn dot(a: u64, b: u64) -> u64 {
    let mut sum = 0u64;
    let mut i = 0u64;
    while i < TOPICS {
        let offset = DENSE + i * 8;
        sum = sum + load(a + offset) * load(b + offset);
        i = i + 1;
    }
    sum
}

fn finish(doc: u64) {
    save(doc + NORM, dot(doc, doc) + LEXICAL * load(doc + COUNT));
}

// Cosine measured in whole percent. All coordinates are nonnegative,
// so compare squared ratios with integers. At most 40 tokens each add
// four weights <= 16. Even (40*16)^4 * 4^2 * 10000 fits in u64.
fn cosine(doc: u64) -> u64 {
    let norm = load(QUERY + NORM) * load(doc + NORM);
    if norm == 0 {
        return 0;
    }
    let mut d = dot(doc, QUERY);
    let mut i = 0u64;
    while i < load(QUERY + COUNT) {
        if contains(doc, load(QUERY + SPARSE + i * 8)) {
            d = d + LEXICAL;
        }
        i = i + 1;
    }
    let numerator = d * d * 10000;
    let mut lo = CUTOFF;
    let mut hi = 101u64;
    if lo * lo * norm > numerator {
        return 0;
    }
    while hi > lo + 1 {
        let mid = (lo + hi) >> 1;
        if mid * mid * norm <= numerator {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn rank(doc: u64, mut id: u64) {
    if id == 0 {
        return;
    }
    let mut similarity = cosine(doc);
    let mut i = 0u64;
    while i < TOP && similarity != 0 {
        let p = RANKS + i * 16;
        let prev = load(p);
        let old = load(p + 8);
        if similarity > old || (similarity == old && id > prev) {
            save(p, id);
            save(p + 8, similarity);
            similarity = old;
            id = prev;
        }
        i = i + 1;
    }
}

/// Clear temporary query and ranked IDs after preparing the reply.
pub fn clear() {
    vault::clear(BASE, 4096);
}

/// Drop derived data before reusing a log sequence or changing the
/// searchable view. Clear the high-water mark with the cached rows.
pub fn invalidate() {
    clear();
    let used = load(HIGH);
    let count = if used > SLOTS { SLOTS } else { used };
    vault::clear(HIGH, 4096 + count * STRIDE);
}

pub fn begin(query: u64, n: u64) {
    clear();
    encode(QUERY, query, n);
    finish(QUERY);
}

fn build(doc: u64, key: u64, kn: u64, value: u64, vn: u64) {
    vault::clear(doc, STRIDE);
    encode(doc, key, kn);
    encode(doc, value, vn);
    finish(doc);
}

/// LumaFLY uses this streaming path for its own current facts only.
pub fn consider(id: u64, key: u64, kn: u64, value: u64, vn: u64) {
    build(DOC, key, kn, value, vn);
    rank(DOC, id);
}

/// Each cache row represents one immutable record of the current bank.
/// Cache only records already selected by the database's visibility filter.
pub fn consider_record(seq: u64, key: u64, kn: u64, value: u64, vn: u64) {
    if seq == 0 || seq > SLOTS {
        consider(seq, key, kn, value, vn);
        return;
    }
    let doc = CACHE + (seq - 1) * STRIDE;
    if seq > load(HIGH) {
        save(HIGH, seq);
    }
    let flags = HIGH + 8 + ((seq - 1) >> 6) * 8;
    let valid = 1u64 << ((seq - 1) & 63);
    if load(flags) & valid == 0 {
        build(doc, key, kn, value, vn);
        save(flags, load(flags) | valid);
    }
    rank(doc, seq);
}

pub fn result(i: u64) -> u64 {
    if i >= TOP {
        0
    } else {
        load(RANKS + i * 16)
    }
}
pub fn score(i: u64) -> u64 {
    if i >= TOP {
        0
    } else {
        load(RANKS + i * 16 + 8)
    }
}
