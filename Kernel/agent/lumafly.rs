//! LumaFLY holds a private 4 KiB page backed by a LumaDB batch. Only CPU 0
//! mutates it. The Luma window receives a bounded projection, never the page.
//! Only direct user input and completed reminders can register typed tasks.
use super::*;
use crate::text::{entry::Entry, fly};
use crate::vault::{clear, copy};
#[path = "fly_learn.rs"]
mod learn;
#[path = "fly_db.rs"]
mod persistence;
#[path = "fly_plan.rs"]
mod plan;
#[path = "pulse.rs"]
pub(super) mod pulse;
#[path = "fly_script.rs"]
pub(super) mod script;

const PAGE: u64 = 0xce00_4000;
const MAGIC: u64 = 0x31594c46414d554c; // LUMAFLY1
const PRIVATE: u64 = PAGE + 8;
const RESUME: u64 = PAGE + 16;
const PROJECTS: u64 = PAGE + 128; // 4 x 96
const FACTS: u64 = PAGE + 512; // 16 x 128
const TASKS: u64 = PAGE + 2560; // 8 x 176
const READY: u64 = PAGE + 4096;
const LAST: u64 = READY + 8;
const NOTICE: u64 = READY + 16;
const TMP: u64 = READY + 64;

fn val(p: u64) -> u64 {
    unsafe { read(p) }
}
fn put64(p: u64, x: u64) {
    unsafe {
        write(p, x);
    }
}
fn available() -> bool {
    val(READY) == 1 && fs::encrypted()
}
fn save() -> bool {
    if available() && persistence::save() {
        return true;
    }
    // A capacity rejection leaves the device healthy. Restore the last
    // committed page without replaying project selection or resetting
    // a script session. An uncertain I/O result still disables access.
    if available() && crate::lumadb::status() == crate::lumadb::OK && restore_page() {
        return false;
    }
    clear(PAGE, 8192);
    false
}
fn commit(out: &mut Text) -> bool {
    if save() {
        return true;
    }
    out.n = 0;
    out.msg(
        if available() && crate::lumadb::count() + 11 > crate::lumadb::capacity() {
            messages::DB_FULL
        } else {
            fly::ERROR
        },
    );
    false
}
impl Text {
    fn msg(&mut self, entry: Entry) {
        self.label(entry.addr());
    }
    fn line(&mut self) {
        self.push(10);
    }
    fn space(&mut self) {
        self.push(32);
    }
}

struct Span {
    p: u64,
    n: u64,
}
impl crate::lang::Copy for Span {}
impl Span {
    fn after(self, mut count: u64) -> Span {
        if count > self.n {
            count = self.n;
        }
        while count < self.n && get(self.p + count) == 32 {
            count = count + 1;
        }
        Span {
            p: self.p + count,
            n: self.n - count,
        }
    }
    fn word(self) -> Span {
        let mut len = 0u64;
        while len < self.n && get(self.p + len) != 32 {
            len = len + 1;
        }
        Span { p: self.p, n: len }
    }
    fn rest(self) -> Span {
        self.after(self.word().n)
    }
    fn prefix(self, p: u64, n: u64) -> bool {
        self.n >= n && (self.n == n || get(self.p + n) == 32) && same(self.p, p, n)
    }
    fn begins(self, e: Entry) -> bool {
        self.prefix(e.addr(), e.len())
    }
    fn matches(self, e: Entry) -> bool {
        if self.n == e.len() && same(self.p, e.addr(), self.n) {
            return true;
        }
        let p = e.ptr_for(0) as u64;
        let mut i = 0u64;
        while i < self.n && get(p + i) != 0 && fold(get(self.p + i)) == get(p + i) {
            i = i + 1;
        }
        i == self.n && get(p + i) == 0
    }
    fn number(self) -> u64 {
        if self.n == 0 || self.n > 6 {
            return 0;
        }
        let mut result = 0u64;
        let mut i = 0u64;
        while i < self.n {
            let b = get(self.p + i);
            if b < 48 || b > 57 {
                return 0;
            }
            result = result * 10 + b - 48;
            i = i + 1;
        }
        result
    }
    fn printable(self) -> bool {
        let mut i = 0u64;
        while i < self.n {
            let c = get(self.p + i);
            if c < 32 || c > 126 {
                return false;
            }
            i = i + 1;
        }
        true
    }
    fn contains(self, needle: Span) -> bool {
        let mut i = 0u64;
        while i + needle.n <= self.n {
            if same(self.p + i, needle.p, needle.n) {
                return true;
            }
            i = i + 1;
        }
        false
    }
}

fn valid_key(key: Span) -> bool {
    if key.n == 0 || key.n > 16 {
        return false;
    }
    let mut i = 0u64;
    while i < key.n {
        let c = fold(get(key.p + i));
        if (c < 97 || c > 122) && (i == 0 || (c != 45 && c != 95 && (c < 48 || c > 57))) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn reserved(key: Span) -> bool {
    let mut id = 0u64;
    while id < crate::text::COUNT {
        let p = fly::VERB_ALL.ptr_for(id) as u64;
        let mut n = 0u64;
        while get(p + n) != 0 {
            n = n + 1;
        }
        if n == key.n && same(p, key.p, n) {
            return true;
        }
        id = id + 1;
    }
    false
}
fn fact_key(p: u64) -> Span {
    Span {
        p: p + 16,
        n: val(p),
    }
}
fn fact_value(p: u64) -> Span {
    Span {
        p: p + 32,
        n: val(p + 8),
    }
}
fn project_valid(p: u64) -> bool {
    let id = val(p);
    id != 0
        && id < 256
        && fs::generation(id) == val(p + 8)
        && fs::is_dir(id)
        && fs::parent(id) == 0
        && fs::name(id, TMP, 15) == val(p + 16)
        && same(p + 32, TMP, val(p + 16))
}
fn valid() -> bool {
    if val(PAGE) != MAGIC || val(PRIVATE) > 1 || val(RESUME) > 1 {
        return false;
    }
    let mut i = 0u64;
    while i < 4 {
        let p = PROJECTS + i * 96;
        if val(p) > 255 || val(p + 16) > 15 || (val(p) != 0 && val(p + 16) == 0) {
            return false;
        }
        i = i + 1;
    }
    i = 0;
    while i < 16 {
        let p = FACTS + i * 128;
        if val(p) != 0
            && (!valid_key(fact_key(p))
                || val(p + 8) == 0
                || val(p + 8) > 80
                || !fact_value(p).printable())
        {
            return false;
        }
        i = i + 1;
    }
    learn::valid() && plan::valid()
}

fn restore_page() -> bool {
    if !persistence::load() {
        clear(PAGE, 4096);
        return false;
    }
    if val(PAGE) == 0 {
        let mut i = 0u64;
        while i < 4096 {
            if val(PAGE + i) != 0 {
                clear(PAGE, 4096);
                return false;
            }
            i = i + 8;
        }
        put64(PAGE, MAGIC);
    }
    if !valid() {
        clear(PAGE, 4096);
        return false;
    }
    true
}
pub(super) fn init() {
    script::reset();
    clear(PAGE, 8192);
    if !restore_page() {
        return;
    }
    // Restoring a project must not count as a new user selection or disk write.
    if val(PRIVATE) == 0 && val(RESUME) == 1 && project_valid(PROJECTS) {
        dialog::select(val(PROJECTS));
    }
    put64(READY, 1);
}
pub(super) fn remember_project(id: u64, name: u64, n: u64) {
    if !available() || val(PRIVATE) != 0 || id == 0 || n == 0 || n > 15 || fs::parent(id) != 0 {
        return;
    }
    let mut i = 0u64;
    let mut visits = 1u64;
    while i < 4 {
        let p = PROJECTS + i * 96;
        if val(p) == id && val(p + 8) == fs::generation(id) {
            visits = if val(p + 24) < 999 {
                val(p + 24) + 1
            } else {
                999
            };
            break;
        }
        i = i + 1;
    }
    if i == 4 {
        i = 3;
    }
    while i > 0 {
        copy(PROJECTS + 96 * i, PROJECTS + 96 * (i - 1), 96);
        i = i - 1;
    }
    clear(PROJECTS, 96);
    put64(RESUME, 1);
    put64(PROJECTS, id);
    put64(PROJECTS + 8, fs::generation(id));
    put64(PROJECTS + 16, n);
    put64(PROJECTS + 24, visits);
    copy(PROJECTS + 32, name, n);
    save();
}
pub(super) fn forget_project() {
    if !available() {
        return;
    }
    put64(RESUME, 0);
    clear(PROJECTS, 384);
    save();
}
fn projects(out: &mut Text, arg: Span) {
    if arg.n != 0 {
        let number = arg.number();
        if number == 0 || number > 4 {
            out.msg(fly::NO_MATCH);
            return;
        }
        let p = PROJECTS + (number - 1) * 96;
        if project_valid(p) {
            dialog::select(val(p));
            if !available() {
                out.msg(fly::ERROR);
                return;
            }
            out.msg(fly::CURRENT);
            out.space();
            out.bytes(PROJECTS + 32, val(PROJECTS + 16));
        } else {
            out.msg(fly::NO_MATCH);
        }
        return;
    }
    out.msg(fly::PROJECTS);
    let mut i = 0u64;
    let mut count = 0u64;
    while i < 4 {
        let p = PROJECTS + i * 96;
        if project_valid(p) {
            out.line();
            out.number(i + 1);
            out.space();
            out.bytes(p + 32, val(p + 16));
            count = count + 1;
        }
        i = i + 1;
    }
    out.line();
    out.msg(if count == 0 {
        fly::NOTHING
    } else {
        fly::PROJECT_HINT
    });
}
fn key_match(key: Span, p: u64) -> bool {
    key.n == val(p) && key.n > 0 && same(key.p, p + 16, key.n)
}
fn remember(out: &mut Text, key: Span, value: Span) {
    store_fact(out, key, value, 0);
}
fn store_fact(out: &mut Text, key: Span, value: Span, src: u64) {
    if src != 0 && learn::excluded(learn::tag(key, 0, 0, 0)) {
        out.msg(fly::LEARN_SKIP);
        return;
    }
    if !valid_key(key) || reserved(key) || value.n == 0 || value.n > 80 {
        out.msg(fly::KEY_HINT);
        return;
    }
    let mut slot = 0u64;
    let mut i = 0u64;
    while i < 16 {
        let p = FACTS + i * 128;
        if key_match(key, p) {
            slot = p;
            break;
        }
        if slot == 0 && val(p) == 0 {
            slot = p;
        }
        i = i + 1;
    }
    if slot == 0 {
        out.msg(fly::MEMORY_FULL);
        return;
    }
    let updated = val(slot) != 0;
    if updated && src != 0 {
        if val(slot + learn::SOURCE) == 0 {
            out.msg(fly::LEARN_MANUAL);
            return;
        }
        if fact_value(slot).eq(value) {
            show(out, slot);
            return;
        }
    }
    clear(slot, 128);
    put64(slot, key.n);
    put64(slot + 8, value.n);
    copy(slot + 16, key.p, key.n);
    copy(slot + 32, value.p, value.n);
    put64(slot + learn::SOURCE, src);
    learn::record(div(slot - FACTS, 128) + 1, src);
    if commit(out) {
        if src != 0 {
            out.msg(fly::LEARNED);
            out.line();
            show(out, slot);
            return;
        }
        out.msg(if updated {
            fly::MEMORY_UPDATED
        } else {
            fly::MEMORY_SAVED
        });
    }
}
fn show(out: &mut Text, p: u64) {
    out.bytes(p + 16, val(p));
    add!(out, b" = \0");
    out.bytes(p + 32, val(p + 8));
}
fn forget(out: &mut Text, key: Span) {
    if key.matches(fly::VERB_ALL) {
        clear(PROJECTS, 384);
        put64(RESUME, 0);
        let mut i = 0u64;
        while i < 16 {
            let p = FACTS + i * 128;
            if val(p + learn::SOURCE) != 0 {
                learn::exclude(learn::tag(fact_key(p), 0, 0, 0));
            }
            learn::record(i + 1, 0);
            i = i + 1;
        }
        clear(FACTS, 2048);
        dialog::clear();
        if commit(out) {
            out.msg(fly::MEMORY_CLEARED);
        }
        return;
    }
    let mut i = 0u64;
    while i < 16 {
        let p = FACTS + i * 128;
        if val(p) > 0
            && (key_match(key, p)
                || (key.n >= 2 && get(key.p) == 35 && key.after(1).number() == i + 1))
        {
            let learned = val(p + learn::SOURCE) != 0;
            if learned {
                learn::exclude(learn::tag(fact_key(p), 0, 0, 0));
            }
            learn::record(i + 1, 0);
            clear(p, 128);
            if commit(out) {
                out.msg(if learned {
                    fly::LEARN_REVOKE
                } else {
                    fly::MEMORY_REMOVED
                });
            }
            return;
        }
        i = i + 1;
    }
    out.msg(fly::NO_MATCH);
}
fn recall(out: &mut Text, mut arg: Span, search: bool) {
    let mut page = 1u64;
    if search && arg.n > 1 && get(arg.p) == 35 && arg.word().after(1).number() != 0 {
        page = arg.word().after(1).number();
        arg = arg.rest();
    } else if !search && arg.n != 0 {
        page = arg.number();
    }
    let mut i = 0u64;
    let mut count = 0u64;
    while i < 16 {
        let p = FACTS + 128 * i;
        if val(p) != 0 {
            let hit = if search {
                fact_key(p).contains(arg) || fact_value(p).contains(arg)
            } else if page == 0 {
                key_match(arg, p)
            } else {
                true
            };
            if hit {
                count = count + 1;
                if page == 0 || count > (page - 1) * 2 {
                    if page > 0 && count > page * 2 {
                        out.line();
                        out.msg(fly::MORE);
                        if search {
                            add!(out, b"  fly find #\0");
                            out.number(page + 1);
                            out.space();
                            out.bytes(arg.p, arg.n);
                        } else {
                            add!(out, b"  fly memory \0");
                            out.number(page + 1);
                        }
                        return;
                    }
                    if out.n != 0 {
                        out.line();
                    }
                    show(out, p);
                }
            }
        }
        i = i + 1;
    }
    if out.n == 0 {
        out.msg(if count == 0 && page == 1 {
            fly::NOTHING
        } else {
            fly::NO_MATCH
        });
    }
}
// Rank current facts only. Values never pass through the command parser,
// learner or the cache of public database records.
fn related(out: &mut Text, query: Span) {
    use crate::lumadb::vector;
    if query.n == 0 {
        out.msg(fly::MEMORY_HINT);
        return;
    }
    vector::begin(query.p, query.n);
    let mut slot = 1u64;
    while slot <= 16 {
        let p = FACTS + (slot - 1) * 128;
        if val(p) != 0 {
            let k = fact_key(p);
            let v = fact_value(p);
            vector::consider(slot, k.p, k.n, v.p, v.n);
        }
        slot = slot + 1;
    }
    let mut rank = 0u64;
    while rank < 3 {
        let id = vector::result(rank);
        if id == 0 || id > 16 {
            break;
        }
        let p = FACTS + (id - 1) * 128;
        // Allow one newline, "100% " and " = ". Never cut a result.
        if val(p) == 0 || out.n + 9 + val(p) + val(p + 8) > 256 {
            break;
        }
        if out.n > 0 {
            out.line();
        }
        out.number(vector::score(rank));
        add!(out, b"% \0");
        show(out, p);
        rank = rank + 1;
    }
    vector::clear();
    if out.n == 0 {
        out.msg(fly::NO_MATCH);
    }
}
fn fact_count() -> u64 {
    let mut i = 0u64;
    let mut count = 0u64;
    while i < 16 {
        if val(FACTS + 128 * i) > 0 {
            count = count + 1;
        }
        i = i + 1;
    }
    count
}
fn overview(out: &mut Text) {
    out.msg(fly::INTRO);
    if dialog::current() != 0 {
        out.line();
        out.msg(fly::CURRENT);
        out.space();
        let n = fs::name(dialog::current(), TMP, 15);
        out.bytes(TMP, n);
    }
    out.line();
    out.msg(fly::MEMORIES);
    out.space();
    out.number(fact_count());
    add!(out, b"  /  \0");
    out.msg(fly::AGENDA);
    out.space();
    out.number(plan::count(false));
    add!(out, b"  /  \0");
    out.msg(fly::DUE);
    out.space();
    out.number(due());
    out.line();
    if due() != 0 {
        plan::first(out);
    } else if plan::brief(out, 1) != 0 {
        return;
    } else if val(PROJECTS + 24) >= 2
        && dialog::current() != 0
        && !plan::has_backup(dialog::current())
    {
        out.msg(fly::SUGGEST);
    } else {
        out.msg(fly::CHECK);
    }
}
fn prefixed(frames: &mut Frames, kernel: u64, out: &mut Text, input: Span) {
    let op = input.word();
    let arg = input.rest();
    if input.n == 0 {
        overview(out);
    } else if op.matches(fly::VERB_HELP) {
        out.msg(fly::HELP);
    } else if op.matches(fly::VERB_REMEMBER) {
        if arg.n == 0 {
            out.msg(fly::MEMORY_HINT);
        } else {
            remember(out, arg.word(), arg.rest());
        }
    } else if op.matches(fly::VERB_MEMORY) {
        recall(out, arg, false);
    } else if op.matches(fly::VERB_FIND) {
        recall(out, arg, true);
    } else if op.matches(fly::VERB_RECALL) {
        related(out, arg);
    } else if op.matches(fly::VERB_FORGET) {
        forget(out, arg);
    } else if op.matches(fly::VERB_PROJECT) {
        projects(out, arg);
    } else if op.matches(fly::VERB_LEARN) {
        learn::settings(out, arg);
    } else if op.matches(fly::VERB_REASON) && arg.n == 0 {
        learn::explain(out);
    } else if op.matches(fly::VERB_AUTO) {
        if arg.n == 0 {
            out.msg(if val(PRIVATE) != 0 {
                fly::AUTO_OFF
            } else {
                fly::AUTO_ON
            });
            return;
        }
        let on = arg.matches(fly::VERB_ON);
        if !on && !arg.matches(fly::VERB_OFF) {
            out.msg(fly::AUTO_HINT);
            return;
        }
        put64(PRIVATE, if on { 0 } else { 1 });
        if !on {
            learn::disable();
            put64(RESUME, 0);
            clear(PROJECTS, 384);
        }
        if commit(out) {
            out.msg(if on { fly::AUTO_ON } else { fly::AUTO_OFF });
        }
    } else {
        plan::command(frames, kernel, out, op, arg);
    }
}
fn english_name() -> Span {
    Span {
        p: fly::VERB_NAME.ptr_for(0) as u64,
        n: 4,
    }
}
fn natural(out: &mut Text, input: Span) -> bool {
    if plan::natural(out, input) {
        return true;
    }
    // Whitelist only a direct name introduction. Arbitrary prompts, filenames,
    // secret-looking assignments and text from the model are never mined.
    if input.prefix(fly::VERB_SAVE.addr(), fly::VERB_SAVE.len()) {
        let arg = input.after(fly::VERB_SAVE.len());
        remember(out, arg.word(), arg.rest());
        return true;
    }
    if val(PRIVATE) == 0 && input.prefix(fly::VERB_MY.addr(), fly::VERB_MY.len()) {
        let phrase = input.after(fly::VERB_MY.len());
        let next = phrase.rest();
        if phrase.word().matches(fly::VERB_NAME) && next.word().matches(fly::VERB_IS) {
            let mut name = next.rest();
            if name.n > 0 && get(name.p + name.n - 1) == 46 {
                name.n = name.n - 1;
            }
            if name.n == 0 || name.n > 40 {
                return false;
            }
            let mut i = 0u64;
            while i < name.n {
                let b = fold(get(name.p + i));
                if (b < 97 || b > 122) && b != 32 && b != 45 && b != 39 {
                    return false;
                }
                i = i + 1;
            }
            remember(out, english_name(), name);
            return true;
        }
    }
    let mut q = input;
    if q.n > 0 && get(q.p + q.n - 1) == 63 {
        q.n = q.n - 1;
    }
    if learn::question(out, q) {
        return true;
    }
    if q.matches(fly::VERB_WHO) {
        recall(out, english_name(), false);
        return true;
    }
    if q.prefix(fly::VERB_WHAT.addr(), fly::VERB_WHAT.len()) {
        let key = q.after(fly::VERB_WHAT.len());
        if key.n == 0 || key.n != key.word().n {
            return false;
        }
        if key.matches(fly::VERB_NAME) {
            recall(out, english_name(), false);
        } else {
            recall(out, key, false);
        }
        return true;
    }
    false
}
pub(super) fn command(
    frames: &mut Frames,
    kernel: u64,
    out: &mut Text,
    p: u64,
    n: u64,
    result: &mut Answer,
    gui: bool,
) -> bool {
    let mut input = Span { p, n }.after(0);
    if !input.printable() {
        return false;
    }
    if input.n > 0 && get(input.p) == 47 {
        input = input.after(1);
    }
    while input.n > 0 && get(input.p + input.n - 1) == 32 {
        input.n = input.n - 1;
    }
    let addressed = input.prefix(b"lumafly," as *const _ as u64, 8);
    if addressed {
        input = input.rest();
    }
    let prefixed_name = input.prefix(b"fly" as *const _ as u64, 3)
        || input.prefix(b"lumafly" as *const _ as u64, 7);
    if prefixed_name || addressed {
        let direct = if prefixed_name { input.rest() } else { input };
        if script::command(frames, kernel, out, direct, result, gui) {
            return true;
        }
        if available() && plan::workflow(frames, kernel, out, direct, &mut result.target) {
            return true;
        }
    }
    if prefixed_name {
        if !available() {
            out.msg(if fs::encrypted() {
                fly::MEMORY_UNAVAILABLE
            } else {
                fly::LOCKED
            });
        } else if !plan::natural(out, input.rest()) {
            prefixed(frames, kernel, out, input.rest());
        }
        return true;
    }
    available() && (natural(out, input) || learn::observe(frames, kernel, out, input))
}
pub fn due() -> u64 {
    if available() {
        plan::count(true)
    } else {
        0
    }
}
pub fn view(d: u64) {
    clear(d + 512, 3352);
    if !available() {
        return;
    }
    put64(d + 512, 1);
    put64(d + 520, due());
    put64(d + 528, plan::count(false));
    put64(d + 536, fact_count());
    if dialog::current() != 0 {
        put64(d + 544, fs::name(dialog::current(), d + 552, 15));
    }
    put64(d + 568, 1 - val(PRIVATE));
    plan::view(d);
    copy(d + 1600, FACTS, 2048);
    learn::view(d);
}
pub(super) fn tick(frames: &mut Frames, kernel: u64) -> bool {
    if !available() {
        return false;
    }
    let now = plan::clock();
    if now == 0 || val(LAST) == now {
        return false;
    }
    put64(LAST, now);
    plan::tick(frames, kernel, now)
}
pub(super) fn greet(p: u64) {
    if !available() {
        return;
    }
    let mut out = Text { p, n: 0 };
    if dialog::current() != 0 || plan::count(false) != 0 || fact_count() != 0 {
        overview(&mut out);
    } else {
        out.msg(fly::CHECK);
    }
    let mut i = 0u64;
    while i < out.n {
        let c = get(p + i);
        if c == 10 {
            crate::newline();
        } else {
            unsafe {
                crate::uart_byte(c);
            }
        }
        i = i + 1;
    }
    crate::newline();
    clear(p, 256);
    put64(NOTICE, 0);
}
pub(super) fn notify() {
    if crate::pulse_watch::notice() {
        crate::newline();
        say!(messages::PULSE_NOTICE.ptr());
        crate::newline();
        say!(messages::CONSOLE_PROMPT.ptr());
    }
    if available() && val(NOTICE) != 0 {
        put64(NOTICE, 0);
        crate::newline();
        say!(fly::NOTICE.ptr());
        say!(b"  /  fly agenda\r\n\0");
        say!(messages::CONSOLE_PROMPT.ptr());
    }
}
