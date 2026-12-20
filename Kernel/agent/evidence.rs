//! Lokale Zeilensuche. Bis zu sechs verschiedene Suchwörter und sechs
//! Fundstellen. Das Ranking und die Quellenanzeige laufen ohne Sprachmodell.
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
    macro_rules! skip {
        ($($token:expr),+) => {
            $(
                let t=$token as *const _ as u64;
                let mut i=0u64;
                while i<n && get(t+i)!=0 && get(t+i)==fold(get(p+i)) {i=i+1;}
                if i==n && get(t+i)==0 {return true;}
            )+
        };
    }
    skip!(
        lexicon::IGNORE_ARTICLE_NOMINATIVE,
        lexicon::IGNORE_ARTICLE_ACCUSATIVE,
        lexicon::IGNORE_ARTICLE_DATIVE,
        lexicon::IGNORE_ARTICLE_GENITIVE,
        lexicon::IGNORE_ARTICLE_FEMININE,
        lexicon::IGNORE_ARTICLE_NEUTER,
        lexicon::IGNORE_INDEFINITE_ACCUSATIVE,
        lexicon::IGNORE_INDEFINITE_FEMININE,
        lexicon::IGNORE_INDEFINITE_NEUTER,
        lexicon::IGNORE_AND,
        lexicon::IGNORE_IS,
        lexicon::IGNORE_IN_THE,
        lexicon::IGNORE_IN,
        lexicon::IGNORE_WITH,
        lexicon::IGNORE_OF,
        lexicon::IGNORE_TO,
        lexicon::IGNORE_TO_THE,
        lexicon::IGNORE_FOR,
        lexicon::IGNORE_WE
    );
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
    // Gleiche Wertung bleibt in der Reihenfolge des Dateibaums.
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
    add!(out, messages::LINE_MARKER);
    out.number(val(record + 16));
    out.push(10);
    let mut from = if hit > first + 12 { hit - 12 } else { first };
    let cap = limit - out.n;
    if from + cap > stop && stop > first + cap {
        from = stop - cap;
    }
    if from > first {
        add!(out, messages::ELLIPSIS);
    }
    let mut len = stop - from;
    let cut = len > limit - out.n;
    if cut {
        len = limit - out.n - 3;
    }
    if fs::read_at(id, tmp, len, from) != len {
        return false;
    }
    out.bytes(tmp, len);
    if cut {
        add!(out, messages::ELLIPSIS);
    }
    true
}
pub(super) fn page(out: &mut Text, tmp: u64, direction: u64) {
    let total = val(TOTAL);
    if total == 0 {
        add!(out, messages::SEARCH_NO_RESULTS);
        return;
    }
    let mut index = val(PAGE);
    if direction == words::MORE {
        if index + 2 >= total || index >= 4 {
            add!(out, messages::SEARCH_LAST_PAGE);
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
    add!(out, messages::FIELD_SEPARATOR);
    out.number(total);
    add!(out, messages::SEARCH_RESULT_COUNT);
    if val(LIMITED) != 0 {
        add!(out, messages::SEARCH_PARTIAL);
    }
    let mut i = index;
    while i < index + 2 && i < total {
        if !snippet(out, i, tmp) {
            out.n = 0;
            add!(out, messages::SEARCH_RETRY);
            wipe(START);
            return;
        }
        i = i + 1;
    }
    out.push(10);
    if i < total && i < 6 {
        add!(out, messages::SEARCH_MORE);
    }
    add!(out, messages::SEARCH_READ_HIT);
    out.number(index + 1);
}
pub(super) fn show(out: &mut Text, p: u64, n: u64, tmp: u64) {
    if n != 1 || get(p) < 49 || get(p) > 54 || get(p) - 48 > val(TOTAL) {
        add!(out, messages::SEARCH_HIT_NUMBER);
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
        add!(out, messages::SEARCH_TERM_REQUIRED);
        return;
    }
    if !scan(val(ROOT), 0, tmp) || !fs::encrypted() {
        wipe(START);
        add!(out, messages::SEARCH_FAILED);
        return;
    }
    if val(TOTAL) == 0 {
        add!(out, messages::SEARCH_NO_MATCH_IN);
        out.bytes(FOLDER, val(LEN_ROOT));
        if val(LIMITED) != 0 {
            add!(out, messages::SEARCH_PARTIAL_SCOPE);
        }
        add!(out, messages::SEARCH_TRY_AGAIN);
        return;
    }
    page(out, tmp, 0);
}
