//! Local preference and habit recognition. Model output selects a narrow
//! class only. Every persisted byte of a value, task label or path comes
//! from direct user input, never a completion or an opened file.
use super::*;

const DISABLED: u64 = PAGE + 24;
const ONLY_SMALL: u64 = PAGE + 40;
const RECENT: u64 = PAGE + 32; // 1..16 facts, 17..24 tasks
const EXCEPTIONS: u64 = PAGE + 3968; // Eight matching tags, newest first
const OBS: u64 = READY + 512;
const RESULT: u64 = OBS + 256;
const VOTE: u64 = OBS + 512;
const LABEL: u64 = OBS + 768;
const EDITOR: u64 = 1;
const LANG: u64 = 2;
const DRINK: u64 = 3;
const START: u64 = 4;
const DAILY: u64 = 5;
const WEEKDAY: u64 = 6;
const BACKUP: u64 = 7;
pub(super) const LOCAL: u64 = 1;
pub(super) const GGUF: u64 = 2;
pub(super) const INFERRED: u64 = 4;
pub(super) const PATTERN: u64 = 8;
pub(super) const SOURCE: u64 = 112;
pub(super) const JOB_SOURCE: u64 = 160;
pub(super) const STAMP: u64 = 168;

pub(super) fn enabled() -> bool {
    val(PRIVATE) == 0 && val(DISABLED) == 0
}
pub(super) fn valid() -> bool {
    val(DISABLED) <= 1 && val(RECENT) <= 24 && val(ONLY_SMALL) <= 1
}
pub(super) fn disable() {
    put64(DISABLED, 1);
    plan::freeze();
}
fn source(slot: u64) -> u64 {
    if slot <= 16 {
        val(FACTS + (slot - 1) * 128 + SOURCE)
    } else {
        val(TASKS + (slot - 17) * 176 + JOB_SOURCE)
    }
}
pub(super) fn view(d: u64) {
    put64(d + 3648, if enabled() { 1 } else { 0 });
    let mut mask = 0u64;
    let mut i = 0u64;
    while i < 24 {
        if source(i + 1) != 0 {
            mask = mask | (1u64 << i);
        }
        i = i + 1;
    }
    put64(d + 3656, mask & 65535);
    put64(d + 3664, mask >> 16);
}
pub(super) fn record(slot: u64, src: u64) {
    if src != 0 {
        put64(RECENT, slot);
    } else if val(RECENT) == slot {
        put64(RECENT, 0);
    }
}
// Equality hints only, never used to authorize an action. A collision can
// only suppress a suggestion. The original values are never logged here.
pub(super) fn tag(label: Span, kind: u64, rule: u64, local: u64) -> u64 {
    let mut h = kind * 864000 + rule * 86400 + local + 1;
    let mut i = 0u64;
    while i < label.n {
        h = h * 1099511628211 + fold(get(label.p + i));
        i = i + 1;
    }
    h | 1
}
pub(super) fn excluded(id: u64) -> bool {
    let mut i = 0u64;
    while i < 8 {
        if val(EXCEPTIONS + 8 * i) == id {
            return true;
        }
        i = i + 1;
    }
    false
}
pub(super) fn exclude(id: u64) {
    if excluded(id) {
        return;
    }
    let mut i = 7u64;
    while i > 0 {
        put64(EXCEPTIONS + 8 * i, val(EXCEPTIONS + 8 * (i - 1)));
        i = i - 1;
    }
    put64(EXCEPTIONS, id);
}
pub(super) fn explain(out: &mut Text) {
    let slot = val(RECENT);
    if slot == 0 || slot > 24 || source(slot) == 0 {
        out.msg(fly::LEARN_EMPTY);
        return;
    }
    let flags = source(slot);
    add!(out, b"LumaFLY LM\0");
    if flags & GGUF != 0 {
        add!(out, b" + GGUF\0");
    }
    out.line();
    if slot <= 16 {
        show(out, FACTS + (slot - 1) * 128);
    } else {
        plan::summary(out, slot - 17);
    }
    out.line();
    out.msg(if flags & PATTERN != 0 {
        fly::LEARN_PATTERN
    } else {
        fly::LEARN_REASON
    });
    if flags & INFERRED != 0 {
        out.line();
        out.msg(fly::LEARN_START);
    }
}
pub(super) fn settings(out: &mut Text, arg: Span) {
    if arg.n == 0 {
        out.msg(if enabled() {
            fly::LEARN_ON
        } else {
            fly::LEARN_OFF
        });
        out.line();
        if val(ONLY_SMALL) == 1 {
            add!(out, b"LumaFLY LM\0");
        } else if program::gguf() != 0 {
            add!(out, b"LumaFLY LM + GGUF\0");
        }
        if val(ONLY_SMALL) == 1 || program::gguf() != 0 {
            out.line();
        }
        out.msg(fly::LEARN_HINT);
    } else if arg.matches(fly::VERB_ON) {
        put64(PRIVATE, 0);
        put64(DISABLED, 0);
        if commit(out) {
            out.msg(fly::LEARN_ON);
        }
    } else if arg.matches(fly::VERB_OFF) {
        disable();
        if commit(out) {
            out.msg(fly::LEARN_OFF);
        }
    } else if arg.eq(Span {
        p: b"local" as *const _ as u64,
        n: 5,
    }) || arg.eq(Span {
        p: b"gguf" as *const _ as u64,
        n: 4,
    }) {
        put64(ONLY_SMALL, if arg.n == 5 { 1 } else { 0 });
        if commit(out) {
            out.msg(if val(ONLY_SMALL) == 1 {
                fly::LEARN_LOCAL
            } else {
                fly::LEARN_GGUF
            });
        }
    } else if arg.matches(fly::VERB_RESET) {
        clear(EXCEPTIONS, 64);
        if commit(out) {
            out.msg(fly::LEARN_RESET);
        }
    } else {
        out.msg(fly::LEARN_HINT);
    }
}

impl Span {
    fn before(self, mut n: u64) -> Span {
        while n > 0 && get(self.p + n - 1) == 32 {
            n = n - 1;
        }
        Span { p: self.p, n }
    }
    pub(super) fn eq(self, other: Span) -> bool {
        self.n == other.n && same(self.p, other.p, self.n)
    }
    // Longest whole phrase at the start of this span, bounded by the
    // translation entry's terminating NUL. No path or label is translated.
    fn options(self, p: u64) -> u64 {
        let mut i = 0u64;
        let mut best = 0u64;
        while i < 256 && get(p + i) != 0 {
            let at = i;
            while i < 256 && get(p + i) != 0 && get(p + i) != 124 {
                i = i + 1;
            }
            if i - at > best && self.prefix(p + at, i - at) {
                best = i - at;
            }
            if get(p + i) == 0 {
                break;
            }
            i = i + 1;
        }
        best
    }
    fn starts(self, e: Entry) -> u64 {
        self.options(e.addr())
    }
    fn blocked(self) -> bool {
        let mut part = self;
        while part.n != 0 {
            if part.starts(fly::OBS_EXCLUDE) != 0
                || part.options(fly::OBS_EXCLUDE.ptr_for(0) as u64) != 0
            {
                return true;
            }
            part = part.rest();
        }
        false
    }
    fn clean(self) -> bool {
        // No commands, quotations, links, addresses or multi-sentence input.
        let mut i = 0u64;
        let mut length = 0u64;
        while i < self.n {
            let c = fold(get(self.p + i));
            if c == 32 {
                length = 0;
            } else {
                if (c < 97 || c > 122) && (c < 48 || c > 57) && c != 45 && c != 58 && c != 43 {
                    return false;
                }
                length = length + 1;
                if length > 24 {
                    return false;
                }
            }
            i = i + 1;
        }
        !self.blocked()
    }
}
fn class(result: Span) -> u64 {
    if result.eq(key(EDITOR)) {
        EDITOR
    } else if result.eq(key(LANG)) {
        LANG
    } else if result.eq(key(DRINK)) {
        DRINK
    } else if result.eq(key(START)) {
        START
    } else if result.eq(Span {
        p: b"daily" as *const _ as u64,
        n: 5,
    }) {
        DAILY
    } else if result.eq(Span {
        p: b"weekday" as *const _ as u64,
        n: 7,
    }) {
        WEEKDAY
    } else if result.eq(Span {
        p: b"backup" as *const _ as u64,
        n: 6,
    }) {
        BACKUP
    } else {
        0
    }
}
fn key(id: u64) -> Span {
    match id {
        EDITOR => Span {
            p: b"editor" as *const _ as u64,
            n: 6,
        },
        LANG => Span {
            p: b"language" as *const _ as u64,
            n: 8,
        },
        DRINK => Span {
            p: b"drink" as *const _ as u64,
            n: 5,
        },
        _ => Span {
            p: b"start" as *const _ as u64,
            n: 5,
        },
    }
}
pub(super) fn question(out: &mut Text, q: Span) -> bool {
    if q.n == 0 {
        return false;
    }
    let id = if q.starts(fly::OBS_QUERY_EDITOR) == q.n {
        EDITOR
    } else if q.starts(fly::OBS_QUERY_LANGUAGE) == q.n {
        LANG
    } else if q.starts(fly::OBS_QUERY_DRINK) == q.n {
        DRINK
    } else if q.starts(fly::OBS_QUERY_START) == q.n {
        START
    } else {
        return false;
    };
    recall(out, key(id), false);
    true
}
fn prefix(s: Span, id: u64) -> u64 {
    match id {
        EDITOR => s.starts(fly::OBS_EDITOR),
        LANG => s.starts(fly::OBS_LANGUAGE),
        DRINK => s.starts(fly::OBS_DRINK),
        START => s.starts(fly::OBS_START),
        _ => 0,
    }
}
fn classify(frames: &mut Frames, kernel: u64, input: Span) -> u64 {
    let n = language::classify(frames, kernel, input.p, input.n, RESULT);
    let id = class(Span { p: RESULT, n });
    if id == 0 {
        return 0;
    }
    if flags() & GGUF != 0 {
        let mut prompt = Text { p: OBS, n: 0 };
        prompt.bytes(input.p, input.n);
        add!(prompt, crate::text::wire::FLY_QUESTION);
        if prompt.n > 128 || !language::relevant(frames, kernel, prompt.p, prompt.n, VOTE) {
            return 0;
        }
    }
    id
}
fn flags() -> u64 {
    if val(ONLY_SMALL) == 0 && program::gguf() != 0 {
        LOCAL | GGUF
    } else {
        LOCAL
    }
}
pub(super) fn start() -> u64 {
    let mut i = 0u64;
    while i < 16 {
        let p = FACTS + i * 128;
        if key_match(key(START), p) {
            return plan::time_of_day(fact_value(p));
        }
        i = i + 1;
    }
    plan::DAY
}

fn cadence(s: Span) -> u64 {
    if s.starts(fly::OBS_WEEKDAY) > 0 || s.starts(fly::OBS_WEEK) > 0 {
        2
    } else if s.starts(fly::OBS_DAILY) > 0 || s.starts(fly::OBS_DEFAULT) > 0 {
        1
    } else {
        0
    }
}
fn find_rule(mut part: Span) -> Span {
    while part.n != 0 && cadence(part) == 0 {
        part = part.rest();
    }
    part
}
fn routine(out: &mut Text, input: Span, at: Span, id: u64) {
    let rule = cadence(at);
    let action = input.starts(fly::OBS_BACKUP);
    if rule == 0 || (action > 0 && id != BACKUP) || (action == 0 && id != rule + 4) {
        out.msg(fly::LEARN_REJECT);
        return;
    }
    let mut src = flags();
    let mut n = at.starts(if rule == 2 {
        fly::OBS_WEEKDAY
    } else {
        fly::OBS_DAILY
    });
    let local;
    let tail;
    if n == 0 {
        n = at.starts(if rule == 2 {
            fly::OBS_WEEK
        } else {
            fly::OBS_DEFAULT
        });
        tail = at.after(n);
        local = start();
        src = src | INFERRED;
    } else {
        let after = at.after(n);
        local = plan::time_of_day(after.word());
        tail = after.rest();
    }
    let head = input.before(at.p - input.p);
    let left = if action != 0 {
        head.after(action)
    } else {
        head
    };
    let mut title = Text { p: LABEL, n: 0 };
    title.bytes(left.p, left.n);
    if tail.n != 0 {
        if title.n != 0 {
            title.space();
        }
        title.bytes(tail.p, tail.n);
    }
    let label = Span {
        p: LABEL,
        n: title.n,
    };
    if local >= plan::DAY
        || label.n == 0
        || label.n > 72
        || label.contains(Span {
            p: b":" as *const _ as u64,
            n: 1,
        })
        || find_rule(label).n != 0
        || (action == 0 && label.n <= label.starts(fly::OBS_SELF))
    {
        out.msg(fly::LEARN_REVIEW);
        return;
    }
    // A write requires a literal backup verb, a single root-level name,
    // a checked identity and a time. Never use an implicit current folder.
    if action != 0
        && (label.n > 15
            || label.word().n != label.n
            || (label.n >= 4 && same(label.p, b"Fly-" as *const _ as u64, 4)))
    {
        out.msg(fly::BACKUP_HINT);
        return;
    }
    plan::learned(out, action != 0, rule, local, label, src);
}
fn inspect(frames: &mut Frames, kernel: u64, out: &mut Text, input: Span) -> bool {
    let at = find_rule(input);
    let mut candidate = at.n != 0 && input.starts(fly::OBS_SELF) != 0;
    let mut k = 1u64;
    while k <= 4 {
        if prefix(input, k) > 0 {
            candidate = true;
        }
        k = k + 1;
    }
    if !candidate {
        return false;
    }
    if input.n > 72 || !input.clean() {
        out.msg(fly::LEARN_REJECT);
        return true;
    }
    let id = classify(frames, kernel, input);
    let n = prefix(input, id);
    if id >= DAILY {
        routine(out, input, at, id);
        return true;
    }
    if n == 0 || at.n != 0 {
        out.msg(fly::LEARN_REJECT);
        return true;
    }
    let value = input.after(n);
    if value.n == 0 {
        out.msg(fly::LEARN_REJECT);
        return true;
    }
    let initial = fold(get(value.p));
    if (id == START && plan::time_of_day(value) >= plan::DAY)
        || (id != START
            && (initial < 97
                || initial > 122
                || value.rest().rest().n != 0
                || value.contains(Span {
                    p: b":" as *const _ as u64,
                    n: 1,
                })))
    {
        out.msg(fly::LEARN_REJECT);
        return true;
    }
    store_fact(out, key(id), value, flags());
    true
}
pub(super) fn observe(frames: &mut Frames, kernel: u64, out: &mut Text, mut input: Span) -> bool {
    if !enabled() || input.n == 0 {
        return false;
    }
    if get(input.p + input.n - 1) == 46 {
        input = input.before(input.n - 1);
    }
    let handled = inspect(frames, kernel, out, input);
    clear(OBS, 1024);
    handled
}

// A label can only become another reminder. This evidence is assembled
// after three separate on-time completions, not from arbitrary history.
pub(super) fn repeat(frames: &mut Frames, kernel: u64, label: Span) -> u64 {
    if !enabled() || label.n > 55 || !label.clean() {
        return 0;
    }
    let mut observation = Text { p: LABEL, n: 0 };
    add!(observation, b"I \0");
    observation.bytes(label.p, label.n);
    add!(observation, crate::text::wire::FLY_PATTERN);
    let id = classify(
        frames,
        kernel,
        Span {
            p: LABEL,
            n: observation.n,
        },
    );
    clear(OBS, 1024);
    if id == DAILY {
        flags() | PATTERN
    } else {
        0
    }
}
