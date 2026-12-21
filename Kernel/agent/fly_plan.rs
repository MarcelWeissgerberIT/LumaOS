//! Only typed schedules run. A repeated reminder can be classified as data
//! by a local model. Its text never enters the command parser or shell.
//! Backups are bound to their original node lifetime.
use super::*;
#[path = "fly_flow.rs"]
mod flow;
pub(super) use self::flow::workflow;

const STATE: u64 = 0;
const KIND: u64 = 8;
const INTERVAL: u64 = 16;
const DEADLINE: u64 = 24;
const LENGTH: u64 = 32;
const TARGET: u64 = 40;
const LIFE: u64 = 48;
const RUNS: u64 = 56;
const RULE: u64 = 64;
const LOCAL: u64 = 72;
const LABEL: u64 = 80;
const LAST_COPY: u64 = 152;
const STRIDE: u64 = 176;
const SCHEDULED: u64 = 1;
const DUE: u64 = 2;
const PAUSED: u64 = 3;
const FINISHED: u64 = 4;
const BLOCKED: u64 = 5;
const REMINDER: u64 = 1;
const BACKUP: u64 = 2;
const FLOW: u64 = 3;
pub(super) const DAY: u64 = 86400;
const MAX_DEADLINE: u64 = 253402300800 + 365 * DAY;
const EPOCH: u64 = 0xc300d058;
const ZONE: u64 = 0xc300d060;
const BIAS: u64 = 50400;

pub(super) fn clock() -> u64 {
    let epoch = val(EPOCH);
    if epoch < 946684800 || epoch >= 253402300800 || val(ZONE) > BIAS * 2 {
        return 0;
    }
    let ticks: u64;
    let hz: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0",out(reg)ticks,options(nostack));
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    if hz == 0 {
        0
    } else {
        epoch + div(ticks, hz)
    }
}
// Use the same boot-time offset as daily LumaFLY schedules. Day zero
// is reserved for the absence of a usable clock.
pub(super) fn local_day() -> u64 {
    let now = clock();
    if now == 0 {
        0
    } else {
        div(now + val(ZONE) - BIAS, DAY)
    }
}
fn rem(n: u64, d: u64) -> u64 {
    n - div(n, d) * d
}
fn task(i: u64) -> u64 {
    TASKS + i * STRIDE
}
fn calendar(now: u64, local: u64, rule: u64) -> u64 {
    let here = now + val(ZONE) - BIAS;
    let mut day = div(here, DAY);
    if rem(here, DAY) >= local {
        day = day + 1;
    }
    // 1970-01-01 was Thursday. Monday is zero.
    if rule == 2 {
        let weekday = rem(day + 3, 7);
        if weekday >= 5 {
            day = day + 7 - weekday;
        }
    }
    day * DAY + local + BIAS - val(ZONE)
}
fn next(p: u64, now: u64) -> u64 {
    let rule = val(p + RULE);
    if rule != 0 {
        return calendar(now, val(p + LOCAL), rule);
    }
    let period = val(p + INTERVAL);
    if period == 0 {
        return 0;
    }
    let when = val(p + DEADLINE);
    if when > now {
        return when;
    }
    // Coalesce a long offline period in constant time, preserving cadence.
    when + (div(now - when, period) + 1) * period
}
pub(super) fn valid() -> bool {
    let mut i = 0u64;
    while i < 8 {
        let p = task(i);
        if val(p) != 0 {
            let period = val(p + INTERVAL);
            if val(p) > BLOCKED
                || val(p + KIND) < 1
                || val(p + KIND) > FLOW
                || val(p + LENGTH) == 0
                || val(p + LENGTH) > 72
                || val(p + DEADLINE) > MAX_DEADLINE
                || val(p + RULE) > 2
                || val(p + LOCAL) >= DAY
                || val(p + LAST_COPY) > 999
                || period > 365 * DAY
                || (period != 0 && period < 60)
                || (val(p + RULE) != 0 && period != DAY)
                || (val(p + KIND) == BACKUP
                    && (val(p + TARGET) == 0
                        || val(p + TARGET) > 255
                        || period == 0
                        || val(p + RUNS) > 4))
            {
                return false;
            }
            let label = Span {
                p: p + LABEL,
                n: val(p + LENGTH),
            };
            if !label.printable() || (val(p + KIND) == FLOW && !flow::valid_task(p)) {
                return false;
            }
        }
        i = i + 1;
    }
    true
}
pub(super) fn count(only_due: bool) -> u64 {
    let mut i = 0u64;
    let mut n = 0u64;
    while i < 8 {
        let state = val(task(i) + STATE);
        if state == DUE || state == BLOCKED || (!only_due && state != 0 && state != FINISHED) {
            n = n + 1;
        }
        i = i + 1;
    }
    n
}
pub(super) fn has_backup(id: u64) -> bool {
    let mut i = 0u64;
    while i < 8 {
        let p = task(i);
        if val(p) != 0
            && val(p) != FINISHED
            && val(p + KIND) == BACKUP
            && val(p + TARGET) == id
            && val(p + LIFE) == fs::generation(id)
        {
            return true;
        }
        i = i + 1;
    }
    false
}
fn remaining(p: u64, now: u64) -> u64 {
    if now != 0 && val(p + DEADLINE) > now {
        val(p + DEADLINE) - now
    } else {
        0
    }
}
pub(super) fn view(dst: u64) {
    let now = clock();
    let mut i = 0u64;
    while i < 8 {
        let p = task(i);
        let b = dst + 576 + i * 128;
        if val(p) != 0 {
            put64(b, val(p));
            put64(b + 8, remaining(p, now));
            put64(b + 16, val(p + INTERVAL));
            put64(b + 24, val(p + KIND));
            put64(b + 32, val(p + LENGTH));
            copy(b + 40, p + LABEL, val(p + LENGTH));
            put64(b + 112, val(p + RULE));
            put64(b + 120, val(p + LOCAL));
            if val(p + KIND) == FLOW {
                flow::project_view(p, dst, i);
            }
        }
        i = i + 1;
    }
}
pub(super) fn digits(out: &mut Text, n: u64) {
    if n < 10 {
        out.push(48);
    }
    out.number(n);
}
pub(super) fn duration(out: &mut Text, n: u64) {
    if n >= DAY && rem(n, DAY) == 0 {
        out.number(div(n, DAY));
        out.push(100);
    } else if n >= 3600 && rem(n, 3600) == 0 {
        out.number(div(n, 3600));
        out.push(104);
    } else if n >= 60 {
        out.number(div(n + 59, 60));
        out.push(109);
    } else {
        out.number(n);
        out.push(115);
    }
}
fn state_label(state: u64) -> Entry {
    match state {
        DUE => fly::DUE,
        PAUSED => fly::PAUSED,
        FINISHED => fly::DONE,
        BLOCKED => fly::BLOCKED,
        _ => fly::LATER,
    }
}
pub(super) fn summary(out: &mut Text, i: u64) {
    let p = task(i);
    out.number(i + 1);
    out.space();
    if val(p + KIND) == FLOW && val(p) == BLOCKED {
        out.msg(fly::FLOW_BLOCKED);
    } else {
        out.msg(state_label(val(p)));
    }
    out.space();
    if val(p + KIND) == BACKUP {
        out.msg(fly::BACKUP);
        out.space();
    }
    out.bytes(p + LABEL, val(p + LENGTH));
}
pub(super) fn first(out: &mut Text) {
    let mut i = 0u64;
    while i < 8 {
        if val(task(i)) == DUE || val(task(i)) == BLOCKED {
            summary(out, i);
            return;
        }
        i = i + 1;
    }
}
fn detail(out: &mut Text, i: u64) {
    let p = task(i);
    summary(out, i);
    if val(p) == SCHEDULED {
        out.line();
        if clock() == 0 {
            out.msg(fly::CLOCK);
        } else {
            out.msg(fly::NEXT);
            out.space();
            duration(out, remaining(p, clock()));
        }
    }
    if val(p + RULE) != 0 {
        out.line();
        out.msg(if val(p + RULE) == 1 {
            fly::DAILY
        } else {
            fly::WEEKDAYS
        });
        out.space();
        digits(out, div(val(p + LOCAL), 3600));
        out.push(58);
        digits(out, rem(div(val(p + LOCAL), 60), 60));
    } else if val(p + INTERVAL) != 0 {
        out.line();
        out.msg(fly::REPEAT);
        out.space();
        duration(out, val(p + INTERVAL));
    }
    out.line();
    out.msg(fly::RUNS);
    out.space();
    out.number(val(p + RUNS));
    if val(p + KIND) == FLOW {
        flow::receipt(out, p);
    }
    if val(p + KIND) == BACKUP && val(p + LAST_COPY) != 0 {
        out.line();
        out.msg(fly::SNAPSHOT);
        out.space();
        out.bytes(TMP + 32, copy_name(val(p + LAST_COPY)));
    }
}
fn agenda(out: &mut Text) {
    let mut i = 0u64;
    while i < 8 {
        let p = task(i);
        if val(p) != 0 {
            if out.n != 0 {
                out.line();
            }
            out.number(i + 1);
            out.space();
            out.push(match val(p) {
                DUE => 42,
                PAUSED => 45,
                FINISHED => 120,
                BLOCKED => 33,
                _ => 43,
            });
            out.space();
            let n = val(p + LENGTH);
            out.bytes(p + LABEL, if n > 19 { 19 } else { n });
            if n > 19 {
                add!(out, b"...\0");
            }
        }
        i = i + 1;
    }
    if out.n == 0 {
        out.msg(fly::NO_TASKS);
    } else {
        add!(out, b"\nfly agenda N\0");
    }
}
// Show overdue items before today's remaining work. Eight rows at most,
// with a stable task number and bounded ASCII labels in the 256-byte answer.
fn today(out: &mut Text) {
    if clock() == 0 {
        out.msg(fly::CLOCK);
    } else if brief(out, 8) == 0 {
        out.msg(fly::TODAY_EMPTY);
    }
}
pub(super) fn brief(out: &mut Text, limit: u64) -> u64 {
    let now = clock();
    if now == 0 {
        return 0;
    }
    let end = now + DAY - rem(now + val(ZONE) - BIAS, DAY);
    let mut seen = 0u64;
    let mut rows = 0u64;
    while rows < limit && rows < 8 {
        let mut i = 0u64;
        let mut best = 8u64;
        let mut first = 0u64;
        while i < 8 {
            let p = task(i);
            let state = val(p);
            let when = val(p + DEADLINE);
            if seen & (1u64 << i) == 0
                && (state == DUE || state == BLOCKED || (state == SCHEDULED && when < end))
            {
                let rank = if state == SCHEDULED {
                    when + MAX_DEADLINE + 1
                } else {
                    when
                };
                if best == 8 || rank < first {
                    best = i;
                    first = rank;
                }
            }
            i = i + 1;
        }
        if best == 8 {
            break;
        }
        seen = seen | (1u64 << best);
        let p = task(best);
        if rows > 0 {
            out.line();
        }
        out.number(best + 1);
        out.space();
        if val(p) == SCHEDULED {
            let local = rem(val(p + DEADLINE) + val(ZONE) - BIAS, DAY);
            digits(out, div(local, 3600));
            out.push(58);
            digits(out, rem(div(local, 60), 60));
        } else {
            out.push(if val(p) == BLOCKED { 33 } else { 42 });
        }
        out.space();
        let n = val(p + LENGTH);
        out.bytes(p + LABEL, if n > 20 { 17 } else { n });
        if n > 20 {
            add!(out, b"...\0");
        }
        rows = rows + 1;
    }
    rows
}

fn spoken(out: &mut Text, input: Span, phrase: Entry, op: Entry) -> bool {
    if !input.begins(phrase) {
        return false;
    }
    schedule(
        out,
        Span {
            p: op.addr(),
            n: op.len(),
        },
        input.after(phrase.len()),
        true,
    );
    true
}
pub(super) fn natural(out: &mut Text, input: Span) -> bool {
    let mut q = input;
    if q.n > 0 && get(q.p + q.n - 1) == 63 {
        q.n = q.n - 1;
    }
    if q.matches(fly::VERB_BRIEF) {
        today(out);
        return true;
    }
    // More specific patterns first for locales that share a verb.
    spoken(out, input, fly::VERB_REMIND_WEEKDAYS, fly::VERB_WEEKDAYS)
        || spoken(out, input, fly::VERB_REMIND_DAILY, fly::VERB_DAILY)
        || spoken(out, input, fly::VERB_REMIND_IN, fly::VERB_IN)
}
fn interval(s: Span) -> u64 {
    if s.n < 2 {
        return 0;
    }
    let digits = Span { p: s.p, n: s.n - 1 };
    let unit = match fold(get(s.p + s.n - 1)) {
        115 => 1u64,
        109 => 60,
        104 => 3600,
        100 => DAY,
        119 => 7 * DAY,
        _ => 0,
    };
    digits.number() * unit
}
pub(super) fn time_of_day(s: Span) -> u64 {
    if s.n != 5 || get(s.p + 2) != 58 {
        return DAY;
    }
    let mut i = 0u64;
    while i < 5 {
        let c = get(s.p + i);
        if i != 2 && (c < 48 || c > 57) {
            return DAY;
        }
        i = i + 1;
    }
    let h = (get(s.p) - 48) * 10 + get(s.p + 1) - 48;
    let m = (get(s.p + 3) - 48) * 10 + get(s.p + 4) - 48;
    if h >= 24 || m >= 60 {
        DAY
    } else {
        h * 3600 + m * 60
    }
}
fn target(label: Span) -> u64 {
    let root = label.word();
    let mut n = 0u64;
    while n < root.n && get(root.p + n) != 47 {
        n = n + 1;
    }
    if n == names::APPS_DIR_LEN && same(root.p, names::APPS_DIR as *const _ as u64, n) {
        return 0;
    }
    let path = resolve(label.p, label.n, TMP);
    if path.id == 0 || !fs::watchable(path.id) {
        0
    } else {
        path.id
    }
}
pub(super) fn script_project(name: Span) -> u64 {
    flow::script_project(name)
}

// Store a normal typed task. Future runs never load or evaluate the script.
pub(super) fn install(
    out: &mut Text,
    kind: u64,
    seconds: u64,
    action: u64,
    label: Span,
    root: u64,
) {
    use crate::script_abi as ls;
    let now = clock();
    if now == 0 {
        out.msg(fly::CLOCK);
        return;
    }
    let rule = if kind == ls::DAILY {
        1u64
    } else if kind == ls::WEEKDAYS {
        2
    } else {
        0
    };
    let local = if rule == 0 { 0 } else { seconds };
    let period = if rule != 0 {
        DAY
    } else if kind == ls::EVERY {
        seconds
    } else {
        0
    };
    let when = if rule == 0 {
        now + seconds
    } else {
        calendar(now, local, rule)
    };
    if action == ls::REMIND {
        let mut i = 0u64;
        while i < 8 {
            let other = task(i);
            if val(other) != 0
                && val(other) != FINISHED
                && val(other + KIND) == REMINDER
                && val(other + INTERVAL) == period
                && val(other + RULE) == rule
                && val(other + LOCAL) == local
                && title(other).eq(label)
                && (period != 0 || val(other + DEADLINE) == when)
            {
                out.msg(fly::LEARN_AGAIN);
                return;
            }
            i = i + 1;
        }
        register(out, false, rule, local, label, period, when, 0);
    } else if action == ls::REVIEW || action == ls::HANDOFF {
        flow::install(
            out,
            label,
            root,
            action == ls::HANDOFF,
            rule,
            local,
            period,
            when,
        );
    }
}

fn schedule(out: &mut Text, op: Span, arg: Span, spoken: bool) {
    let now = clock();
    if now == 0 {
        out.msg(fly::CLOCK);
        return;
    }
    let backup = op.matches(fly::VERB_BACKUP);
    let once = op.matches(fly::VERB_IN);
    let rule = if op.matches(fly::VERB_DAILY) {
        1u64
    } else if op.matches(fly::VERB_WEEKDAYS) {
        2u64
    } else {
        0
    };
    let mut label = arg.rest();
    if backup && label.n == 0 && dialog::current() != 0 {
        label = Span {
            p: TMP + 64,
            n: fs::name(dialog::current(), TMP + 64, 15),
        };
    }
    let mut delta = interval(arg.word());
    if spoken && once && arg.word().number() != 0 {
        let amount = arg.word().number();
        let minutes = if amount == 1 {
            fly::VERB_MINUTE
        } else {
            fly::VERB_MINUTES
        };
        let hours = if amount == 1 {
            fly::VERB_HOUR
        } else {
            fly::VERB_HOURS
        };
        if label.begins(minutes) {
            label = label.after(minutes.len());
            delta = amount * 60;
        } else if label.begins(hours) {
            label = label.after(hours.len());
            delta = amount * 3600;
        }
    }
    if label.n == 0 || label.n > 72 {
        out.msg(if backup {
            fly::BACKUP_HINT
        } else {
            fly::TIME_HINT
        });
        return;
    }
    let mut local = 0u64;
    let mut period = 0u64;
    let when = if rule == 0 {
        if delta < 5 || (!once && delta < 60) || delta > 365 * DAY {
            out.msg(fly::TIME_HINT);
            return;
        }
        if !once {
            period = delta;
        }
        now + delta
    } else {
        local = time_of_day(arg.word());
        if local >= DAY {
            out.msg(fly::TIME_HINT);
            return;
        }
        period = DAY;
        calendar(now, local, rule)
    };
    register(out, backup, rule, local, label, period, when, 0);
}

fn title(p: u64) -> Span {
    Span {
        p: p + LABEL,
        n: val(p + LENGTH),
    }
}
fn duplicate(label: Span, kind: u64, rule: u64, local: u64) -> bool {
    let mut i = 0u64;
    while i < 8 {
        let p = task(i);
        if val(p) != 0
            && val(p + KIND) == kind
            && title(p).eq(label)
            && (kind == BACKUP || (val(p + RULE) == rule && val(p + LOCAL) == local))
        {
            return true;
        }
        i = i + 1;
    }
    false
}
pub(super) fn freeze() {
    let mut i = 0u64;
    while i < 8 {
        let p = task(i);
        if val(p + learn::JOB_SOURCE) != 0 && (val(p) == SCHEDULED || val(p) == DUE) {
            put64(p, PAUSED);
        }
        // Never learn across a disabled interval.
        if val(p + KIND) == REMINDER {
            put64(p + learn::STAMP, 0);
        }
        i = i + 1;
    }
}
pub(super) fn learned(
    out: &mut Text,
    backup: bool,
    rule: u64,
    local: u64,
    label: Span,
    source: u64,
) {
    let kind = if backup { BACKUP } else { REMINDER };
    if learn::excluded(learn::tag(label, kind, rule, local)) {
        out.msg(fly::LEARN_SKIP);
        return;
    }
    if duplicate(label, kind, rule, local) {
        out.msg(fly::LEARN_AGAIN);
        return;
    }
    let now = clock();
    if now == 0 {
        out.msg(fly::CLOCK);
        return;
    }
    register(
        out,
        backup,
        rule,
        local,
        label,
        DAY,
        calendar(now, local, rule),
        source,
    );
}

// Keep only the local minute in an already completed one-shot reminder.
// Two matching earlier slots plus today's actual confirmation are required.
fn infer(frames: &mut Frames, kernel: u64, p: u64, now: u64) -> bool {
    let due = val(p + DEADLINE);
    if !learn::enabled()
        || val(p) != DUE
        || val(p + INTERVAL) != 0
        || now < due
        || now - due >= 3600
    {
        return false;
    }
    let zone = val(ZONE);
    let stamp = div(due + zone - BIAS, 60);
    if div(stamp, 1440) != div(now + zone - BIAS, DAY) {
        return false;
    }
    put64(p + learn::STAMP, stamp);
    let local = rem(stamp, 1440) * 60;
    let label = title(p);
    if duplicate(label, REMINDER, 1, local)
        || learn::excluded(learn::tag(label, REMINDER, 1, local))
    {
        return false;
    }
    let mut yesterday = false;
    let mut before = false;
    let mut i = 0u64;
    while i < 8 {
        let earlier = task(i);
        if val(earlier) == FINISHED
            && val(earlier + KIND) == REMINDER
            && val(earlier + INTERVAL) == 0
            && title(earlier).eq(label)
        {
            let time = val(earlier + learn::STAMP);
            if time + 1440 == stamp {
                yesterday = true;
            }
            if time + 2880 == stamp {
                before = true;
            }
        }
        i = i + 1;
    }
    if !yesterday || !before {
        return false;
    }
    let src = learn::repeat(frames, kernel, label);
    if src == 0 {
        return false;
    }
    put64(p + learn::JOB_SOURCE, src);
    put64(p + learn::STAMP, 0);
    put64(p + RULE, 1);
    put64(p + LOCAL, local);
    put64(p + INTERVAL, DAY);
    put64(p + DEADLINE, calendar(now, local, 1));
    put64(p + RUNS, 1);
    put64(p, SCHEDULED);
    learn::record(17 + div(p - TASKS, STRIDE), src);
    true
}

fn register(
    out: &mut Text,
    backup: bool,
    rule: u64,
    local: u64,
    label: Span,
    period: u64,
    when: u64,
    src: u64,
) {
    let id = if backup { target(label) } else { 0u64 };
    if backup && (id == 0 || has_backup(id)) {
        out.msg(fly::BACKUP_HINT);
        return;
    }
    let mut i = 0u64;
    while i < 8 && val(task(i)) != 0 {
        i = i + 1;
    }
    if i == 8 {
        out.msg(fly::TASK_FULL);
        return;
    }
    let p = task(i);
    clear(p, STRIDE);
    put64(p, SCHEDULED);
    put64(p + KIND, if backup { BACKUP } else { REMINDER });
    put64(p + INTERVAL, period);
    put64(p + DEADLINE, when);
    put64(p + LENGTH, label.n);
    put64(p + TARGET, id);
    put64(p + LIFE, fs::generation(id));
    put64(p + RULE, rule);
    put64(p + LOCAL, local);
    copy(p + LABEL, label.p, label.n);
    put64(p + learn::JOB_SOURCE, src);
    learn::record(i + 17, src);
    if commit(out) {
        if src != 0 {
            out.msg(fly::LEARN_TASK);
            out.line();
            if src & learn::INFERRED != 0 {
                out.msg(fly::LEARN_START);
                out.line();
            }
        }
        detail(out, i);
    }
}
fn copy_name(seq: u64) -> u64 {
    let name = TMP + 32;
    let n = names::FLY_TEMPLATE_LEN;
    copy(name, names::FLY_TEMPLATE as *const _ as u64, n);
    set(name + n - 3, 48 + div(seq, 100));
    set(name + n - 2, 48 + rem(div(seq, 10), 10));
    set(name + n - 1, 48 + rem(seq, 10));
    n
}
fn verified(p: u64) -> bool {
    let id = val(p + TARGET);
    id > 0
        && id < 256
        && fs::generation(id) == val(p + LIFE)
        && target(Span {
            p: p + LABEL,
            n: val(p + LENGTH),
        }) == id
}
fn execute(p: u64, now: u64) -> bool {
    if val(p + KIND) == REMINDER {
        put64(p, DUE);
        return save();
    }
    // A copy has its own file transaction. Persist a stopped state first.
    // After an interruption never repeat an uncertain write automatically.
    put64(p, BLOCKED);
    if !save() {
        return false;
    }
    if !verified(p) || val(p + RUNS) >= 4 {
        return true;
    }
    let mut seq = 1u64;
    while seq <= 999 {
        let n = copy_name(seq);
        if find(0, TMP + 32, n, TMP) == 0 {
            let id = fs::copy_to(val(p + TARGET), 0, TMP + 32, n);
            if id == 0 || find(0, TMP + 32, n, TMP) != id {
                return true;
            }
            put64(p + RUNS, val(p + RUNS) + 1);
            put64(p + LAST_COPY, seq);
            put64(p + DEADLINE, next(p, now));
            put64(
                p,
                if val(p + RUNS) >= 4 {
                    FINISHED
                } else {
                    SCHEDULED
                },
            );
            return save();
        }
        seq = seq + 1;
    }
    true
}
pub(super) fn tick(frames: &mut Frames, kernel: u64, now: u64) -> bool {
    // All simultaneous reminders share one commit. Bound the more expensive
    // file work to one backup or workflow per second.
    let mut i = 0u64;
    let mut work = 0u64;
    let mut changed = false;
    while i < 8 {
        let p = task(i);
        if val(p) == SCHEDULED && val(p + DEADLINE) <= now {
            if val(p + KIND) == REMINDER {
                put64(p, DUE);
                changed = true;
            } else if work == 0 {
                work = p;
            }
        }
        i = i + 1;
    }
    if changed {
        if !save() {
            return true;
        }
        put64(NOTICE, 1);
    }
    if work != 0 {
        if val(work + KIND) == FLOW {
            flow::background(frames, kernel, work, now);
        } else {
            execute(work, now);
        }
        if available() && val(work) == BLOCKED {
            put64(NOTICE, 1);
        }
        changed = true;
    }
    changed
}
pub(super) fn command(frames: &mut Frames, kernel: u64, out: &mut Text, op: Span, arg: Span) {
    if op.matches(fly::VERB_IN)
        || op.matches(fly::VERB_EVERY)
        || op.matches(fly::VERB_DAILY)
        || op.matches(fly::VERB_WEEKDAYS)
        || op.matches(fly::VERB_BACKUP)
    {
        schedule(out, op, arg, false);
        return;
    }
    if op.matches(fly::VERB_TODAY) && arg.n == 0 {
        today(out);
        return;
    }
    let list = op.matches(fly::VERB_AGENDA);
    if list && arg.n == 0 {
        agenda(out);
        return;
    }
    let num = arg.number();
    if num == 0 || num > 8 || val(task(num - 1)) == 0 {
        out.msg(if arg.n == 0 {
            fly::TASK_HINT
        } else {
            fly::TASK_MISSING
        });
        return;
    }
    let p = task(num - 1);
    let state = val(p);
    if list {
        detail(out, num - 1);
        return;
    }
    let now = clock();
    if op.matches(fly::VERB_CANCEL) {
        let learned = val(p + learn::JOB_SOURCE) != 0;
        if learned {
            learn::exclude(learn::tag(
                title(p),
                val(p + KIND),
                val(p + RULE),
                val(p + LOCAL),
            ));
        }
        learn::record(17 + num - 1, 0);
        clear(p, STRIDE);
        if commit(out) {
            out.msg(if learned {
                fly::LEARN_REVOKE
            } else {
                fly::TASK_CANCELLED
            });
        }
        return;
    }
    if op.matches(fly::VERB_PAUSE) && (state == SCHEDULED || state == DUE) {
        put64(p, PAUSED);
    } else if now == 0 {
        out.msg(fly::CLOCK);
        return;
    } else if op.matches(fly::VERB_RESUME) && (state == PAUSED || state == BLOCKED) {
        if val(p + KIND) == FLOW && !flow::can_resume(p) {
            out.msg(fly::FLOW_BLOCKED);
            return;
        }
        if val(p + KIND) == BACKUP && (!verified(p) || val(p + RUNS) >= 4) {
            out.msg(fly::BLOCKED);
            return;
        }
        if val(p + DEADLINE) <= now && val(p + INTERVAL) != 0 {
            put64(p + DEADLINE, next(p, now));
        }
        put64(p, SCHEDULED);
    } else if op.matches(fly::VERB_DONE)
        && (state == DUE || state == SCHEDULED)
        && val(p + KIND) == REMINDER
    {
        if infer(frames, kernel, p, now) {
            if commit(out) {
                out.msg(fly::LEARN_PATTERN);
                out.line();
                out.msg(fly::LEARN_TASK);
                out.line();
                detail(out, num - 1);
            }
            return;
        }
        put64(p + RUNS, val(p + RUNS) + 1);
        let mut when = next(p, now);
        if state == SCHEDULED && val(p + DEADLINE) > now && when > 0 {
            when = next(p, when);
        }
        put64(p + DEADLINE, when);
        put64(p, if when == 0 { FINISHED } else { SCHEDULED });
    } else if op.matches(fly::VERB_RUN) && state == SCHEDULED && val(p + KIND) != FLOW {
        if execute(p, now) {
            detail(out, num - 1);
        } else {
            out.msg(fly::ERROR);
        }
        return;
    } else {
        out.msg(fly::TASK_INVALID);
        return;
    }
    if commit(out) {
        detail(out, num - 1);
    }
}
