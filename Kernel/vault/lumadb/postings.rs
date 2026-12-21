//! Volatile, append-only inverted lists. Positive cosine requires a shared
//! topic or exact lexical fingerprint. Only those coordinates need work.
use super::*;
use crate::lumadb as db;

// Per-bank offsets. Erasure proceeds backwards so its cursor is last.
const REMAINING: u64 = 0;
const INDEXED: u64 = 8;
const USED: u64 = 16;
const FULL: u64 = 24;
const MAX_ROWS: u64 = (1 << 21) + SLOTS;
const LINK: u64 = (1 << 27) - 1;
const ID: u64 = (1 << 22) - 1;
const WEIGHT: u64 = (1 << 21) - 1;

struct Index {
    heads: u64,
    buckets: u64,
    cells: u64,
    pool: u64,
    words: u64,
}
impl Index {
    fn new(meta: u64) -> Self {
        let large = meta != SMALL;
        let start = meta + 4096;
        let end = if large {
            meta + (2 << 30) - LARGE
        } else {
            DIRECTORY
        };
        let buckets = if large { 1 << 20 } else { 1 << 13 };
        let cells = start + (buckets + TOPICS) * 8;
        let pool = cells + 8 * if large { MAX_ROWS } else { SLOTS };
        Self {
            heads: start,
            buckets,
            cells,
            pool,
            words: (end - pool) >> 3,
        }
    }

    fn bucket(&self, h: u64) -> u64 {
        self.heads + (TOPICS + (h & (self.buckets - 1))) * 8
    }

    // One 64-bit posting packs a 27-bit pool offset (in words), a
    // 22-bit sequence and a topic weight. A lexical posting stores
    // its complete 64-bit fingerprint in the following word.
    fn push(&self, head: u64, at: u64, seq: u64, weight: u64) {
        let old = load(head);
        if old == 0 {
            db::ram::vector(self.heads, head);
        }
        save(
            self.pool + at * 8,
            (old & LINK) | (seq << 27) | (weight << 49),
        );
        // A list head packs the link, minimum squared norm, maximum
        // weight and saturating length in 27, 21, 12 and 4 bits.
        let mut min = (old >> 27) & WEIGHT;
        let mut max = (old >> 48) & 4095;
        let mut size = old >> 60;
        let norm = load(DOC + NORM);
        if min == 0 || norm < min {
            min = norm;
        }
        if weight > max {
            max = weight;
        }
        if size < 15 {
            size = size + 1;
        }
        save(head, (at + 1) | (min << 27) | (max << 48) | (size << 60));
    }

    fn insert(&self, meta: u64, seq: u64) -> bool {
        build(
            DOC,
            db::key(seq),
            db::key_len(seq),
            db::value(seq),
            db::value_len(seq),
        );
        let n = load(DOC + COUNT);
        let mut at = load(meta + USED);
        // Reserve the entire row before changing any list head.
        let active = load(DOC + ACTIVE);
        if at + 2 * n + active > self.words || load(DOC + NORM) > WEIGHT {
            return false;
        }
        let mut i = 0u64;
        while i < n {
            let h = load(DOC + SPARSE + i * 8);
            self.push(self.bucket(h), at, seq, 0);
            save(self.pool + at * 8 + 8, h);
            at = at + 2;
            i = i + 1;
        }
        i = 0;
        while i < active {
            let offset = load(DOC + OFFSETS + i * 8);
            self.push(self.heads + offset - DENSE, at, seq, load(DOC + offset));
            at = at + 1;
            i = i + 1;
        }
        let cell = self.cells + (seq - 1) * 8;
        db::ram::vector(self.heads, cell);
        save(cell, load(DOC + NORM) << 43);
        save(meta + USED, at);
        true
    }

    // A row's accumulator packs norm, dot product and the next touched
    // sequence into 21 + 21 + 22 bits. With 40 terms and four topic
    // weights <=16 per term, each norm and dot is at most 1,640,960.
    // The first contribution links the row exactly once. Scoring clears
    // only those cells that received contributions.
    fn add(&self, seq: u64, amount: u64, mut first: u64) -> u64 {
        let cell = self.cells + (seq - 1) * 8;
        let mut data = load(cell);
        if (data >> 22) & WEIGHT == 0 {
            data = data | first;
            first = seq;
        }
        save(cell, data + (amount << 22));
        first
    }

    // When any list is long, score a short prefix of every relevant
    // list directly. A candidate still unseen can receive only the
    // contributions of lists with an unexamined tail.
    fn frequent(&self) -> bool {
        let mut i = 0u64;
        while i < load(QUERY + COUNT) {
            if load(self.bucket(load(QUERY + SPARSE + i * 8))) >> 60 == 15 {
                return true;
            }
            i = i + 1;
        }
        i = 0;
        while i < load(QUERY + ACTIVE) {
            let offset = load(QUERY + OFFSETS + i * 8);
            if load(self.heads + offset - DENSE) >> 60 == 15 {
                return true;
            }
            i = i + 1;
        }
        false
    }

    fn rank_prefix(&self) -> bool {
        let mut b = Bound {
            dot: 0,
            min_norm: UNKNOWN,
            newest: 0,
        };
        let mut i = 0u64;
        while i < load(QUERY + COUNT) {
            let h = load(QUERY + SPARSE + i * 8);
            b.probe(self.pool, load(self.bucket(h)), h, 0);
            i = i + 1;
        }
        i = 0;
        while i < load(QUERY + ACTIVE) {
            let offset = load(QUERY + OFFSETS + i * 8);
            b.probe(
                self.pool,
                load(self.heads + offset - DENSE),
                0,
                load(QUERY + offset),
            );
            i = i + 1;
        }
        b.complete()
    }

    // A single lexical coordinate contributes exactly once per matching
    // entry. Score in list order without modifying the per-row cells.
    fn literal(&self, h: u64) {
        let head = load(self.bucket(h));
        let mut link = head & LINK;
        if link == 0 {
            return;
        }
        let ceiling = if head >> 60 == 15 {
            percent(LEXICAL, LEXICAL * ((head >> 27) & WEIGHT))
        } else {
            101
        };
        while link != 0 {
            let p = self.pool + (link - 1) * 8;
            let entry = load(p);
            let seq = (entry >> 27) & ID;
            if load(p + 8) == h && db::visible(seq) {
                let norm = load(self.cells + (seq - 1) * 8) >> 43;
                rank(percent(LEXICAL, LEXICAL * norm), seq);
                // Every remaining row is older, so ties cannot displace
                // three hits already at the list's maximum possible score.
                if score(TOP - 1) >= ceiling {
                    return;
                }
            }
            link = entry & LINK;
        }
    }

    fn rank_matches(&self) {
        if load(QUERY + COUNT) == 1 && load(QUERY + ACTIVE) == 0 {
            self.literal(load(QUERY + SPARSE));
            return;
        }
        if self.frequent() {
            if self.rank_prefix() {
                return;
            }
            // The bound was inconclusive. Accumulate and rank all matches.
            vault::clear(RANKS, TOP * 16);
        }
        let mut first = 0u64;
        let mut i = 0u64;
        while i < load(QUERY + COUNT) {
            let h = load(QUERY + SPARSE + i * 8);
            let mut link = load(self.bucket(h)) & LINK;
            while link != 0 {
                let p = self.pool + (link - 1) * 8;
                let entry = load(p);
                if load(p + 8) == h {
                    first = self.add((entry >> 27) & ID, LEXICAL, first);
                }
                link = entry & LINK;
            }
            i = i + 1;
        }
        i = 0;
        while i < load(QUERY + ACTIVE) {
            let offset = load(QUERY + OFFSETS + i * 8);
            let weight = load(QUERY + offset);
            let mut link = load(self.heads + offset - DENSE) & LINK;
            while link != 0 {
                let entry = load(self.pool + (link - 1) * 8);
                first = self.add((entry >> 27) & ID, weight * (entry >> 49), first);
                link = entry & LINK;
            }
            i = i + 1;
        }
        let qnorm = load(QUERY + NORM);
        while first != 0 {
            let cell = self.cells + (first - 1) * 8;
            let data = load(cell);
            let norm = data >> 43;
            save(cell, norm << 43);
            if db::visible(first) {
                rank(percent((data >> 22) & WEIGHT, norm * qnorm), first);
            }
            first = data & ID;
        }
    }
}

struct Bound {
    dot: u64,
    min_norm: u64,
    newest: u64,
}

impl Bound {
    fn probe(&mut self, pool: u64, head: u64, hash: u64, weight: u64) {
        let mut link = head & LINK;
        let mut probes = 0u64;
        // Exhaust short lists, including hash collisions, to keep
        // their exact contributions out of the remaining upper bound.
        while link != 0 && (probes < 6 || (head >> 60) < 15) {
            let p = pool + (link - 1) * 8;
            let entry = load(p);
            let seq = (entry >> 27) & ID;
            if (weight != 0 || load(p + 8) == hash)
                && seq != result(0)
                && seq != result(1)
                && seq != result(2)
                && db::visible(seq)
            {
                consider(
                    seq,
                    db::key(seq),
                    db::key_len(seq),
                    db::value(seq),
                    db::value_len(seq),
                );
            }
            link = entry & LINK;
            probes = probes + 1;
        }
        if link != 0 {
            let seq = (load(pool + (link - 1) * 8) >> 27) & ID;
            if seq > self.newest {
                self.newest = seq;
            }
            let norm = (head >> 27) & WEIGHT;
            if norm < self.min_norm {
                self.min_norm = norm;
            }
            self.dot = self.dot
                + if weight == 0 {
                    LEXICAL
                } else {
                    weight * ((head >> 48) & 4095)
                };
        }
    }

    fn complete(&self) -> bool {
        if self.newest == 0 {
            return true;
        }
        // Unseen IDs below the third result cannot win a tie. Use the
        // next whole percent in that case. Bounds include obsolete rows
        // and bucket collisions, so deletion can only loosen the test.
        let mut need = score(TOP - 1);
        if need == 0 {
            need = CUTOFF;
        } else if self.newest < result(TOP - 1) {
            need = need + 1;
        }
        self.dot * self.dot * 10000 < need * need * self.min_norm * load(QUERY + NORM)
    }
}

// The sparse page map counts heads and cells. The posting pool grows
// contiguously from a potentially unaligned address, separately per bank.
pub(super) fn ram_bytes(meta: u64) -> u64 {
    if load(meta + INDEXED) == 0 {
        return 4096;
    }
    let index = Index::new(meta);
    let prefix = index.cells - meta + load(meta + INDEXED) * 8;
    let remaining = load(meta + REMAINING);
    let bytes = if remaining == 0 {
        load(meta + USED) * 8
    } else if remaining > prefix {
        remaining - prefix
    } else {
        0
    };
    if bytes == 0 {
        return 4096;
    }
    let first = index.pool & 0xffff_ffff_ffff_f000;
    let last = vault::page_bytes(index.pool + bytes);
    let shared = if db::ram::shares_pool(index.heads, index.pool) {
        4096
    } else {
        0
    };
    let directory = if meta == SMALL && last > DIRECTORY && load(DIRECTORY) != 0 {
        4096
    } else {
        0
    };
    4096 + last - first - shared - directory
}

// Treat the metadata, heads, indexed cells and occupied pool as one
// logical range. Skip the unused gap between cells and pool. The cursor
// and all lengths needed to resume are in the first metadata words.
pub(super) fn reclaim(meta: u64, budget: u64) -> bool {
    let index = Index::new(meta);
    let prefix = index.cells - meta + load(meta + INDEXED) * 8;
    let mut end = load(meta + REMAINING);
    if end == 0 {
        end = if load(meta + INDEXED) == 0 {
            4096
        } else {
            prefix + load(meta + USED) * 8
        };
    }
    let bytes = (budget >> 3) << 3;
    let left = if bytes < end { end - bytes } else { 0 };
    if end > prefix {
        let start = if left > prefix { left } else { prefix };
        vault::clear(index.pool + start - prefix, end - start);
        end = prefix;
    }
    if left < end {
        vault::clear(meta + left, end - left);
        // A terminal reset discards the whole map in one operation.
        if budget < 2 << 30 {
            db::ram::scrub_vector(index.heads, left, end);
        }
    }
    if left != 0 {
        save(meta + REMAINING, left);
    }
    left == 0
}

pub(super) fn prepare(meta: u64, count: u64) {
    // Never retry an arbitrarily long suffix on the next small append.
    // It remains searchable by the streaming scorer until the next bank.
    if load(meta + FULL) != 0 {
        return;
    }
    let index = Index::new(meta);
    let limit = if meta != SMALL { MAX_ROWS } else { SLOTS };
    let mut seq = load(meta + INDEXED);
    while seq < count && seq < limit {
        if db::visible(seq + 1) && !index.insert(meta, seq + 1) {
            save(meta + FULL, 1);
            break;
        }
        seq = seq + 1;
    }
    save(meta + INDEXED, seq);
}

pub(super) fn search(meta: u64) -> u64 {
    let count = load(meta + INDEXED);
    if count != 0 {
        Index::new(meta).rank_matches();
    }
    count
}
