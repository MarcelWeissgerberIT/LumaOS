//! Local line search with up to six distinct terms and six saved hits.
//! Ranking and source citations work independently of the model.
use super::*;

const START: u64 = BASE + 640;
const TOTAL: u64 = START;
const PAGE: u64 = START + 8;
const SEEN: u64 = START + 16;
const LIMITED: u64 = START + 24;
const TERMS: u64 = START + 32;
const TOKENS: u64 = START + 64;
const HITS: u64 = START + 256;
const RECORD: u64 = 48;

fn word(c: u64) -> bool {
    let v = fold(c);
    (v >= 97 && v <= 122) || (v >= 48 && v <= 57) || c == 95
}
fn ignored(p: u64, n: u64) -> bool {
    // Each language chooses its own space-separated list of stop words.
    let words = lexicon::SEARCH_STOP_WORDS.addr();
    let size = lexicon::SEARCH_STOP_WORDS.len();
    let mut i = 0u64;
    while i < size {
        let start = i;
        while i < size && get(words + i) != 32 {
            i = i + 1;
        }
        if i - start == n && same(words + start, p, n) {
            return true;
        }
        i = i + 1;
    }
    false
}
fn split() {
    let mut i = 0u64;
    let n = val(LEN_QUERY);
    while i < n {
        if !word(get(QUERY + i)) {
            i = i + 1;
            continue;
        }
        let first = i;
        while i < n && word(get(QUERY + i)) {
            i = i + 1;
        }
        let len = i - first;
        if ignored(QUERY + first, len) {
            continue;
        }
        let mut j = 0u64;
        while j < val(TERMS) {
            let at = TOKENS + j * 16;
            if val(at + 8) == len && same(QUERY + first, QUERY + val(at), len) {
                break;
            }
            j = j + 1;
        }
        if j == val(TERMS) {
            if j == 6 {
                save(LIMITED, 1);
                return;
            }
            save(TOKENS + j * 16, first);
            save(TOKENS + j * 16 + 8, len);
            save(TERMS, j + 1);
        }
    }
}

fn remember(id: u64, line: u64, start: u64, stop: u64, hit: u64, score: u64) {
    // Break ties by traversal order.
    let mut slot = 0u64;
    while slot < 6 && val(HITS + slot * RECORD) >= score {
        slot = slot + 1;
    }
    save(TOTAL, val(TOTAL) + 1);
    if slot >= 6 {
        return;
    }
    let mut p = HITS + 6 * RECORD;
    let dst = HITS + slot * RECORD;
    while p > dst + RECORD {
        p = p - 8;
        save(p, val(p - RECORD));
    }
    save(dst, score);
    save(dst + 8, id);
    save(dst + 16, line);
    save(dst + 24, start);
    save(dst + 32, stop);
    save(dst + 40, hit);
}
fn score_line(id: u64, buf: u64, line: u64, start: u64, stop: u64) {
    let mut i = start;
    let mut used = 0u64;
    let mut score = 0u64;
    let mut hit = 0u64;
    while i < stop {
        if !word(get(buf + i)) {
            i = i + 1;
            continue;
        }
        let at = i;
        while i < stop && word(get(buf + i)) {
            i = i + 1;
        }
        let mut t = 0u64;
        while t < val(TERMS) {
            let term = TOKENS + t * 16;
            let len = val(term + 8);
            let exact = i - at == len;
            if (used & (1 << t)) == 0
                && (exact || (len >= 4 && i - at > len))
                && same(buf + at, QUERY + val(term), len)
            {
                if score == 0 {
                    hit = at;
                }
                score = score + if exact { 12 } else { 10 };
                used = used | (1 << t);
                break;
            }
            t = t + 1;
        }
    }
    if score != 0 {
        remember(id, line, start, stop, hit, score);
    }
}

fn scan(id: u64, depth: u64, tmp: u64) -> bool {
    let count = fs::count(id);
    let mut i = 0u64;
    while i < count {
        if val(SEEN) >= 48 {
            save(LIMITED, 1);
            return true;
        }
        let child = fs::item(id, i);
        if child == 0 {
            return false;
        }
        save(SEEN, val(SEEN) + 1);
        if fs::is_dir(child) {
            if depth == 2 {
                save(LIMITED, 1);
            } else if !scan(child, depth + 1, tmp) {
                return false;
            }
        } else if readable(child) {
            let mut n = fs::size(child);
            if n > 4096 {
                n = 4096;
                save(LIMITED, 1);
            }
            if fs::read_at(child, tmp, n, 0) != n {
                return false;
            }
            if text(tmp, n) {
                let mut pos = 0u64;
                let mut line = 1u64;
                while pos < n {
                    let first = pos;
                    while pos < n && get(tmp + pos) != 10 && get(tmp + pos) != 13 {
                        pos = pos + 1;
                    }
                    score_line(child, tmp, line, first, pos);
                    if pos + 1 < n && get(tmp + pos) == 13 && get(tmp + pos + 1) == 10 {
                        pos = pos + 1;
                    }
                    pos = pos + 1;
                    line = line + 1;
                }
            } else {
                save(LIMITED, 1);
            }
        }
        i = i + 1;
    }
    true
}

fn snippet(out: &mut Text, index: u64, tmp: u64) -> bool {
    let record = HITS + index * RECORD;
    let id = val(record + 8);
    let first = val(record + 24);
    let stop = val(record + 32);
    let hit = val(record + 40);
    let limit = out.n + 94;
    out.push(10);
    out.number(index + 1);
    out.push(32);
    if !relative(out, id, 0) || stop > 4096 || hit < first || hit >= stop {
        return false;
    }
    add!(out, messages::LINE_MARKER.ptr());
    out.number(val(record + 16));
    out.push(10);
    let cap = limit - out.n;
    let mut from = first;
    if stop - first > cap && hit - first > 12 {
        from = hit - 12;
        if stop - from < cap {
            from = stop - cap;
        }
    }
    if from > first {
        add!(out, messages::ELLIPSIS.ptr());
    }
    let cut = stop - from > limit - out.n;
    let budget = if cut {
        limit - out.n - messages::ELLIPSIS.len()
    } else {
        stop - from
    };
    // Read up to three lookahead bytes so neither edge splits a scalar.
    let len = if stop - from > budget + 3 {
        budget + 3
    } else {
        stop - from
    };
    if fs::read_at(id, tmp, len, from) != len {
        return false;
    }
    let skip = if from == first {
        0u64
    } else {
        skip_partial(tmp, len)
    };
    out.bytes(
        tmp + skip,
        crate::utf8::prefix(tmp + skip, len - skip, budget - skip),
    );
    if cut {
        add!(out, messages::ELLIPSIS.ptr());
    }
    true
}
pub(super) fn page(out: &mut Text, tmp: u64, direction: u64) {
    let total = val(TOTAL);
    if total == 0 {
        add!(out, messages::SEARCH_NO_RESULTS.ptr());
        return;
    }
    let mut index = val(PAGE);
    if direction == words::MORE {
        if index + 2 >= total || index >= 4 {
            add!(out, messages::SEARCH_LAST_PAGE.ptr());
            return;
        }
        index = index + 2;
    } else if direction == words::PREVIOUS {
        if index >= 2 {
            index = index - 2;
        }
    }
    save(PAGE, index);
    out.bytes(FOLDER, val(LEN_ROOT));
    add!(out, messages::FIELD_SEPARATOR.ptr());
    out.number(total);
    if total == 1 {
        add!(out, messages::SEARCH_ONE_RESULT.ptr());
    } else {
        add!(out, messages::SEARCH_RESULT_COUNT.ptr());
    }
    if val(LIMITED) != 0 {
        add!(out, messages::SEARCH_PARTIAL.ptr());
    }
    let mut i = index;
    while i < index + 2 && i < total {
        if !snippet(out, i, tmp) {
            out.n = 0;
            add!(out, messages::SEARCH_RETRY.ptr());
            wipe(START);
            return;
        }
        i = i + 1;
    }
    out.push(10);
    if i < total && i < 6 {
        add!(out, messages::SEARCH_MORE.ptr());
    }
    add!(out, messages::SEARCH_READ_HIT.ptr());
    out.number(index + 1);
}
pub(super) fn show(out: &mut Text, p: u64, n: u64, tmp: u64) {
    if n != 1 || get(p) < 49 || get(p) > 54 || get(p) - 48 > val(TOTAL) {
        add!(out, messages::SEARCH_HIT_NUMBER.ptr());
        return;
    }
    let rec = HITS + (get(p) - 49) * RECORD;
    let hit = val(rec + 40);
    let start = val(rec + 24);
    preview(
        out,
        val(rec + 8),
        if hit > start + 96 { hit - 48 } else { start },
        tmp,
    );
}
pub(super) fn search(out: &mut Text, tmp: u64) {
    wipe(START);
    save(FILE, 0);
    split();
    if val(TERMS) == 0 {
        add!(out, messages::SEARCH_TERM_REQUIRED.ptr());
        return;
    }
    if !scan(val(ROOT), 0, tmp) || !fs::encrypted() {
        wipe(START);
        add!(out, messages::SEARCH_FAILED.ptr());
        return;
    }
    if val(TOTAL) == 0 {
        add!(out, messages::SEARCH_NO_MATCH_IN.ptr());
        out.bytes(FOLDER, val(LEN_ROOT));
        if val(LIMITED) != 0 {
            add!(out, messages::SEARCH_PARTIAL_SCOPE.ptr());
        }
        add!(out, messages::SEARCH_TRY_AGAIN.ptr());
        return;
    }
    page(out, tmp, 0);
}
