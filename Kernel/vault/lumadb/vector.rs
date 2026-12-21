//! Local exact vector search on CPU 0. Public candidates come from
//! the visibility bitmap. Private LumaFLY facts use their own stream.
//! No calls to the language model or to a command processor occur here.
use crate::memory::{byte, read, write};
use crate::vault;

#[rustc_builtin_macro]
macro_rules! include_bytes {
    () => {};
}

#[path = "postings.rs"]
mod postings;

// A transient query and streaming candidate, then metadata and a
// bounded arena for the small log. Large indexes use dedicated EL1 pages.
const BASE: u64 = 0xcec0_0000;
const STRIDE: u64 = 1664;
const QUERY: u64 = BASE;
const DOC: u64 = QUERY + STRIDE;
const RANKS: u64 = DOC + STRIDE;
const HIGH: u64 = BASE + 4096;
const CACHE: u64 = HIGH + 4096;
const SLOTS: u64 = 2032;
#[cfg(db_linear)]
const LINEAR: bool = true;
#[cfg(not(db_linear))]
const LINEAR: bool = false;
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
// Only nonzero topics need resetting or visiting for the next document.
// Up to 80 offsets fit after the lexical coordinates, within STRIDE.
const ACTIVE: u64 = SPARSE + TERMS * 8;
const OFFSETS: u64 = ACTIVE + 8;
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
    let n = load(doc + COUNT);
    if n >= TERMS || contains(doc, h) {
        return;
    }
    let mut features = lookup(include_bytes!("../../llm/search-model.bin"), h);
    if features == 0 {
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
        if id == 0 || id > TOPICS || weight == 0 || weight > 16 {
            return;
        }
        let offset = DENSE + (id - 1) * 8;
        let old = load(doc + offset);
        if old == 0 {
            let at = load(doc + ACTIVE);
            save(doc + OFFSETS + at * 8, offset);
            save(doc + ACTIVE, at + 1);
        }
        save(doc + offset, old + weight);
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
    while i < load(a + ACTIVE) {
        let offset = load(a + OFFSETS + i * 8);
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
    percent(d, norm)
}

fn percent(d: u64, norm: u64) -> u64 {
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

fn rank(mut similarity: u64, mut id: u64) {
    if id == 0 {
        return;
    }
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

/// Wipe the volatile index before reusing a log sequence or changing volumes.
pub fn invalidate() {
    clear();
    postings::reset();
}

pub fn begin(query: u64, n: u64) {
    clear();
    encode(QUERY, query, n);
    finish(QUERY);
}

fn build(doc: u64, key: u64, kn: u64, value: u64, vn: u64) {
    let mut i = 0u64;
    while i < load(doc + ACTIVE) {
        save(doc + load(doc + OFFSETS + i * 8), 0);
        i = i + 1;
    }
    save(doc + ACTIVE, 0);
    save(doc + COUNT, 0);
    encode(doc, key, kn);
    encode(doc, value, vn);
    finish(doc);
}

/// LumaFLY uses this streaming path for its own current facts only.
pub fn consider(id: u64, key: u64, kn: u64, value: u64, vn: u64) {
    build(DOC, key, kn, value, vn);
    rank(cosine(DOC), id);
}

/// CPU 0 calls this after publication and after replay. No uncommitted
/// keys enter the index. Clear the scratch containing the last document.
pub fn prepare() {
    if !LINEAR {
        if load(CACHED) != 0 {
            vault::clear(CACHED, 16 + ENTRIES * ENTRY_BYTES);
        }
        postings::prepare(crate::lumadb::count());
        clear();
    }
}

// Cache complete public results in the metadata page. Fingerprints in
// input order determine all topic weights in the immutable model. Verify
// every word, including its position. No plaintext or LumaFLY queries.
const CACHED: u64 = HIGH + 256;
const ENTRIES: u64 = 8;
const ENTRY_BYTES: u64 = 384;
const ANSWER: u64 = 8 + TERMS * 8;

fn cached() -> bool {
    let n = load(QUERY + COUNT);
    let mut at = 0u64;
    let used = load(CACHED);
    while at < ENTRIES && at < used {
        let p = CACHED + 16 + at * ENTRY_BYTES;
        if load(p) == n {
            let mut i = 0u64;
            while i < n && load(QUERY + SPARSE + i * 8) == load(p + 8 + i * 8) {
                i = i + 1;
            }
            if i == n {
                vault::copy(RANKS, p + ANSWER, TOP * 16);
                return true;
            }
        }
        at = at + 1;
    }
    false
}

fn cache_results() {
    let at = load(CACHED + 8);
    let p = CACHED + 16 + at * ENTRY_BYTES;
    let n = load(QUERY + COUNT);
    save(p, n);
    vault::copy(p + 8, QUERY + SPARSE, n * 8);
    vault::copy(p + ANSWER, RANKS, TOP * 16);
    save(CACHED + 8, (at + 1) & (ENTRIES - 1));
    if load(CACHED) < ENTRIES {
        save(CACHED, load(CACHED) + 1);
    }
}

/// The reference build and any suffix too large to index use exactly
/// the same scoring function as LumaFLY. Never omit a live candidate.
pub fn search(p: u64, n: u64) {
    use crate::lumadb as db;
    begin(p, n);
    if load(QUERY + NORM) == 0 {
        return;
    }
    let count = db::count();
    let mut seq = 1u64;
    if !LINEAR {
        if cached() {
            return;
        }
        seq = postings::search() + 1;
    }
    while seq <= count {
        if db::visible(seq) {
            consider(
                seq,
                db::key(seq),
                db::key_len(seq),
                db::value(seq),
                db::value_len(seq),
            );
        }
        seq = seq + 1;
    }
    if !LINEAR {
        cache_results();
    }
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
