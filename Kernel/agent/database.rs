//! Direct Luma console and desktop commands for the private LumaDB log.
//! The caller bounds user input to 128 bytes and replies to 256 bytes.
//! Only verbs are case-insensitive. Keys and values retain their exact bytes.
use super::*;
use crate::lumadb as db;

struct Word {
    p: u64,
    n: u64,
}
impl crate::lang::Copy for Word {}
impl Word {
    fn is(self, literal: u64) -> bool {
        let mut i = 0u64;
        while i < self.n && get(literal + i) != 0 && fold(get(self.p + i)) == get(literal + i) {
            i = i + 1;
        }
        i == self.n && get(literal + i) == 0
    }

    fn matches(self, key: u64, n: u64) -> bool {
        if self.n > n {
            return false;
        }
        let mut i = 0u64;
        while i < self.n && get(self.p + i) == get(key + i) {
            i = i + 1;
        }
        i == self.n
    }
}
macro_rules! is {
    ($word:expr, $bytes:literal) => {
        $word.is($bytes as *const _ as u64)
    };
}

struct Input {
    at: u64,
    end: u64,
}
impl Input {
    fn word(&mut self) -> Word {
        while self.at < self.end && get(self.at) == 32 {
            self.at = self.at + 1;
        }
        let p = self.at;
        while self.at < self.end && get(self.at) != 32 {
            self.at = self.at + 1;
        }
        // Keep the delimiter. For put, consume just one space before the value.
        Word { p, n: self.at - p }
    }
    fn page(&mut self) -> u64 {
        let token = self.word();
        if token.n == 0 {
            return 1;
        }
        if token.n > 7 || self.word().n != 0 {
            return 0;
        }
        let mut page = 0u64;
        let mut i = 0u64;
        while i < token.n {
            let digit = get(token.p + i);
            if digit < 48 || digit > 57 {
                return 0;
            }
            page = page * 10 + digit - 48;
            i = i + 1;
        }
        page
    }
}

fn error(out: &mut Text, status: u64) {
    let entry = match status {
        db::OFFLINE => messages::DB_OFFLINE,
        db::DAMAGED => messages::DB_DAMAGED,
        db::BAD_KEY => messages::DB_BAD_KEY,
        db::BAD_VALUE => messages::DB_BAD_VALUE,
        db::NOT_FOUND => messages::DB_NOT_FOUND,
        db::FULL => messages::DB_FULL,
        db::BUSY => messages::DB_BUSY,
        db::INVALID => messages::DB_TRANSACTION,
        db::PINNED => messages::DB_PINNED,
        db::NO_SNAPSHOT => messages::DB_NO_SNAPSHOT,
        db::STAGED => messages::DB_STAGED,
        db::MAINTENANCE => messages::DB_MAINTENANCE,
        _ => messages::DB_IO,
    };
    add!(out, entry.ptr());
}

fn acknowledge(out: &mut Text, status: u64, removed: bool) {
    if status != db::OK {
        error(out, status);
        return;
    }
    if removed {
        add!(out, messages::DB_DELETED.ptr());
    } else {
        add!(out, messages::DB_SAVED.ptr());
    }
    add!(out, b" #\0");
    out.number(db::count());
}

fn stats(out: &mut Text) {
    add!(out, b"LumaDB 1.2\n\0");
    add!(out, messages::DB_KEYS.ptr());
    out.push(32);
    out.number(db::live());
    out.push(10);
    add!(out, messages::DB_RECORDS.ptr());
    out.push(32);
    out.number(db::count());
    out.push(47);
    out.number(db::capacity());
    if crate::vault::expanded() {
        out.push(10);
        add!(out, messages::DB_MAXIMUM.ptr());
        out.push(32);
        out.number(db::maximum());
    }
    out.push(10);
    add!(out, messages::DB_EPOCH.ptr());
    out.push(32);
    out.number(db::epoch());
    if db::cores() > 0 {
        out.push(10);
        add!(out, messages::DB_REPLAY.ptr());
        out.push(32);
        out.number(db::replay_us());
        add!(out, b" us / CPU \0");
        out.number(db::cores());
    }
    if db::snapshot() != 0 {
        add!(out, b"\nsnapshot #\0");
        out.number(db::snapshot() - 1);
    }
    if db::active() {
        out.push(10);
        add!(out, messages::DB_ACTIVE.ptr());
    }
    if db::recovered() {
        out.push(10);
        add!(out, messages::DB_RECOVERED.ptr());
    }
}

fn more(out: &mut Text, page: u64) {
    out.push(10);
    add!(out, messages::DB_NEXT.ptr());
    out.push(32);
    out.number(page + 1);
}

// Show six current keys in order of last update. A prefix is literal,
// including numeric keys. To page through all keys use db list * PAGE.
fn list(out: &mut Text, prefix: Word, page: u64) {
    if page == 0 {
        error_page(out);
        return;
    }
    let mut skip = (page - 1) * 6;
    let mut seq = 1u64;
    let mut shown = 0u64;
    while seq <= db::count() {
        let key = db::key(seq);
        let n = db::key_len(seq);
        if db::visible(seq) && prefix.matches(key, n) {
            if skip > 0 {
                skip = skip - 1;
            } else if shown == 6 {
                more(out, page);
                return;
            } else {
                if shown > 0 {
                    out.push(10);
                }
                out.bytes(key, n);
                shown = shown + 1;
            }
        }
        seq = seq + 1;
    }
    if shown == 0 {
        if page > 1 {
            error_page(out);
        } else {
            add!(out, messages::DB_EMPTY.ptr());
        }
    }
}
fn error_page(out: &mut Text) {
    add!(out, messages::DB_BAD_PAGE.ptr());
}
fn value(out: &mut Text, seq: u64) {
    add!(out, b" = \0");
    out.bytes(db::value(seq), db::value_len(seq));
}

// Two full 96-byte values and their sequence numbers always fit the reply.
fn history(out: &mut Text, key: Word, page: u64) {
    if page == 0 {
        error_page(out);
        return;
    }
    let mut seq = db::latest(key.p, key.n);
    if seq == 0 {
        error(out, db::NOT_FOUND);
        return;
    }
    let mut skip = (page - 1) * 2;
    while skip > 0 && seq != 0 {
        seq = db::previous(seq);
        skip = skip - 1;
    }
    if seq == 0 {
        error_page(out);
        return;
    }
    let mut shown = 0u64;
    while seq != 0 {
        if shown == 2 {
            more(out, page);
            return;
        }
        if shown > 0 {
            out.push(10);
        }
        out.push(35);
        out.number(seq);
        if db::deleted(seq) {
            out.push(32);
            add!(out, messages::DB_DELETED.ptr());
        } else {
            value(out, seq);
        }
        shown = shown + 1;
        seq = db::previous(seq);
    }
}

fn decimal(w: Word) -> u64 {
    let bad = 0xffffffffffffffffu64;
    if w.n == 0 || w.n > 20 {
        return bad;
    }
    let mut i = 0u64;
    let mut num = 0u64;
    while i < w.n {
        let c = get(w.p + i);
        if c < 48 || c > 57 || num > 1844674407370955161 || (num == 1844674407370955161 && c >= 53)
        {
            return bad;
        }
        num = num * 10 + (c - 48);
        i = i + 1;
    }
    num
}

fn cursor(out: &mut Text, last: u64) {
    add!(out, b"db changes \0");
    out.number(db::epoch());
    out.push(32);
    out.number(last);
}

// Each reply includes a resumable position after at most four public
// events. Consumers may poll the same position again on an empty page.
fn changes(out: &mut Text, generation: Word, input: &mut Input) {
    let mut last = 0u64;
    if generation.n != 0 {
        last = decimal(input.word());
        if input.word().n != 0 || decimal(generation) != db::epoch() || last > db::count() {
            add!(out, messages::DB_CURSOR.ptr());
            return;
        }
    }
    let mut shown = 0u64;
    while last < db::count() && shown < 4 {
        last = last + 1;
        if db::public(last) {
            out.push(35);
            out.number(last);
            if db::deleted(last) {
                add!(out, b" delete \0");
            } else {
                add!(out, b" put \0");
            }
            out.bytes(db::key(last), db::key_len(last));
            out.push(10);
            shown = shown + 1;
        }
    }
    if shown == 0 {
        add!(out, messages::DB_NO_CHANGES.ptr());
    } else {
        cursor(out, last);
    }
}

fn search(out: &mut Text, p: u64, n: u64) {
    use crate::lumadb::vector;
    vector::search(p, n);
    let mut rank = 0u64;
    while rank < 3 {
        let id = vector::result(rank);
        if id == 0 || id > db::count() || out.n + 9 + db::key_len(id) + db::value_len(id) > 256 {
            break;
        }
        if rank > 0 {
            out.push(10);
        }
        out.number(vector::score(rank));
        add!(out, b"% \0");
        out.bytes(db::key(id), db::key_len(id));
        value(out, id);
        rank = rank + 1;
    }
    vector::clear();
    if rank == 0 {
        add!(out, messages::DB_EMPTY.ptr());
    }
}

fn run(out: &mut Text, input: &mut Input) {
    let verb = input.word();
    if verb.n == 0 || is!(verb, b"help\0") {
        add!(out, messages::DB_HELP.ptr());
        return;
    }
    let status = db::status();
    if status != db::OK {
        error(out, status);
        return;
    }
    let mut key = input.word();
    if is!(verb, b"maintenance\0") && is!(key, b"timing\0") && input.word().n == 0 {
        add!(out, b"slices=\0");
        out.number(db::metric(0));
        add!(out, b" max_us=\0");
        out.number(db::metric(1));
        add!(out, b" switch_us=\0");
        out.number(db::metric(2));
        add!(out, b" replayed=\0");
        out.number(db::metric(3));
        add!(out, b" read_us=\0");
        out.number(crate::storage::peak_us(crate::storage::IN));
        add!(out, b" write_us=\0");
        out.number(crate::storage::peak_us(crate::storage::OUT));
        add!(out, b" flush_us=\0");
        out.number(crate::storage::peak_us(crate::storage::FLUSH));
        return;
    }
    if is!(verb, b"maintenance\0") && key.n == 0 {
        add!(out, b"phase=\0");
        out.number(db::phase());
        add!(out, b" scanned=\0");
        out.number(db::scanned());
        add!(out, b" copied=\0");
        out.number(db::copied());
        add!(out, b" target=\0");
        out.number(db::target());
        add!(out, b" epoch=\0");
        out.number(db::epoch());
        return;
    }
    if is!(verb, b"compact\0") && is!(key, b"async\0") && input.word().n == 0 {
        let code = db::schedule();
        if code == db::OK {
            add!(out, messages::DB_DONE.ptr());
        } else {
            error(out, code);
        }
        return;
    }
    #[cfg(db_bench)]
    if is!(verb, b"speed\0") && key.n == 0 {
        add!(out, b"get_ns=\0");
        out.number(db::speed(false));
        add!(out, b" search_ns=\0");
        out.number(db::speed(true));
        return;
    }
    #[cfg(db_bench)]
    if (is!(verb, b"fill\0") || is!(verb, b"revise\0")) && input.word().n == 0 {
        let code = db::fill(decimal(key), is!(verb, b"revise\0"));
        if code == db::OK {
            stats(out);
        } else {
            error(out, code);
        }
        return;
    }
    if key.n == 0
        && (is!(verb, b"begin\0")
            || is!(verb, b"rollback\0")
            || is!(verb, b"commit\0")
            || is!(verb, b"snapshot\0")
            || is!(verb, b"release\0")
            || is!(verb, b"compact\0"))
    {
        let mut reply = messages::DB_DONE;
        let code = if is!(verb, b"begin\0") {
            reply = messages::DB_ACTIVE;
            db::begin()
        } else if is!(verb, b"rollback\0") {
            if !db::active() {
                db::INVALID
            } else {
                db::rollback();
                db::OK
            }
        } else if is!(verb, b"commit\0") {
            db::commit()
        } else if is!(verb, b"compact\0") {
            reply = messages::DB_COMPACTED;
            db::compact(0, 0)
        } else {
            db::pin(is!(verb, b"snapshot\0"))
        };
        if code == db::OK {
            add!(out, reply.ptr());
        } else {
            error(out, code);
        }
    } else if is!(verb, b"compact\0") && is!(key, b"delete\0") {
        let target = input.word();
        if target.n == 0 || input.word().n != 0 {
            error(out, db::BAD_KEY);
            return;
        }
        let code = db::compact(target.p, target.n);
        if code == db::OK {
            add!(out, messages::DB_COMPACTED.ptr());
        } else {
            error(out, code);
        }
    } else if is!(verb, b"search\0") && key.n != 0 {
        search(out, key.p, input.end - key.p);
    } else if is!(verb, b"changes\0") {
        changes(out, key, input);
    } else if is!(verb, b"cursor\0") && key.n == 0 {
        cursor(out, db::count());
    } else if is!(verb, b"list\0") {
        if is!(key, b"*\0") {
            key.n = 0;
        }
        if key.n != 0 && !db::valid_key(key.p, key.n) {
            error(out, db::BAD_KEY);
            return;
        }
        list(out, key, input.page());
    } else if is!(verb, b"stats\0") && key.n == 0 {
        stats(out);
    } else if is!(verb, b"put\0")
        || is!(verb, b"get\0")
        || is!(verb, b"at\0")
        || is!(verb, b"delete\0")
        || is!(verb, b"history\0")
    {
        if !db::valid_key(key.p, key.n) {
            error(out, db::BAD_KEY);
            return;
        }
        if is!(verb, b"put\0") {
            if input.at + 1 >= input.end {
                error(out, db::BAD_VALUE);
                return;
            }
            let p = input.at + 1;
            acknowledge(out, db::put(key.p, key.n, p, input.end - p), false);
        } else if is!(verb, b"history\0") {
            history(out, key, input.page());
        } else if input.word().n != 0 {
            add!(out, messages::DB_HELP.ptr());
        } else if is!(verb, b"delete\0") {
            acknowledge(out, db::delete(key.p, key.n), true);
        } else {
            let seq = if is!(verb, b"at\0") {
                if db::snapshot() == 0 {
                    error(out, db::NO_SNAPSHOT);
                    return;
                }
                db::at(key.p, key.n)
            } else {
                db::latest(key.p, key.n)
            };
            if seq == 0 || db::deleted(seq) {
                error(out, db::NOT_FOUND);
            } else {
                out.bytes(key.p, key.n);
                value(out, seq);
            }
        }
    } else {
        add!(out, messages::DB_HELP.ptr());
    }
}

pub(super) fn command(out: &mut Text, p: u64, n: u64) -> bool {
    let mut input = Input { at: p, end: p + n };
    let cmd = input.word();
    if !is!(cmd, b"db\0") && !is!(cmd, b"/db\0") {
        return false;
    }
    run(out, &mut input);
    true
}
