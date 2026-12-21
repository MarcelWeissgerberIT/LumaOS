//! A workflow is a set of requested results, never a list of shell commands.
//! The existing EL0 planner gets six bits of state and dependency edges only.
//! CPU 0 validates each edge, publishes its output and verifies it before the
//! next search. Only an explicit foreground request can return window targets.
use super::*;
#[path = "fly_report.rs"]
mod report;

const ROOT: u64 = 1;
const MATERIAL: u64 = 2;
const NOTE: u64 = 4;
const HTML: u64 = 8;
const ARCHIVE: u64 = 16;
const FOLLOW: u64 = 32;
// This policy bit is resolved locally, before exposing six facts to EL0.
const IF_OPEN: u64 = 64;
const OPEN_TASKS: u64 = 168; // Only reminders use this word as a timestamp.
const START: u64 = ROOT | MATERIAL | NOTE;
const REVIEW: u64 = ROOT | NOTE;
const HANDOFF: u64 = REVIEW | HTML | ARCHIVE;

// The public label occupies at most 23 bytes. The next byte was always
// zero in older records, whose last successful run produced a text file.
// Never switch filenames just because a file was moved or replaced.
const RESULT_FORMAT: u64 = LABEL + 23;
const LEGACY_NOTE: u64 = 0;
const MARKDOWN: u64 = 1;
const GOAL: u64 = LABEL + 24;
const DELAY: u64 = LABEL + 32;
const NOTE_ID: u64 = LABEL + 40;
const NOTE_LIFE: u64 = LABEL + 48;
const WEB_ID: u64 = LABEL + 56;
const WEB_LIFE: u64 = LABEL + 64;

fn project(s: Span) -> bool {
    if s.n == 0
        || s.n > 15
        || (s.n == names::APPS_DIR_LEN && same(s.p, names::APPS_DIR as *const _ as u64, s.n))
        || (s.n >= 4 && same(s.p, names::FLY_TEMPLATE as *const _ as u64, 4))
        || (s.n >= 6 && same(s.p, names::SNAPSHOT_TEMPLATE as *const _ as u64, 6))
    {
        return false;
    }
    let mut i = 0u64;
    while i < s.n {
        let c = fold(get(s.p + i));
        if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 45 || c == 95) {
            return false;
        }
        i = i + 1;
    }
    true
}

fn full(goal: u64) -> bool {
    goal & HANDOFF == HANDOFF
}
fn preset(goal: u64) -> Span {
    if full(goal) {
        Span {
            p: b"handoff" as *const _ as u64,
            n: 7,
        }
    } else {
        Span {
            p: b"review" as *const _ as u64,
            n: 6,
        }
    }
}

pub(super) fn valid_task(p: u64) -> bool {
    let name = title(p).word();
    let goal = val(p + GOAL);
    let delay = val(p + DELAY);
    let runs = val(p + RUNS);
    val(p + LENGTH) <= 23
        && get(p + RESULT_FORMAT) <= MARKDOWN
        && project(name)
        && title(p).rest().eq(preset(goal))
        && val(p + TARGET) > 0
        && val(p + TARGET) < 256
        && goal < 128
        && (goal & IF_OPEN == 0 || goal & FOLLOW != 0)
        && val(p + OPEN_TASKS) <= report::MAX_TASKS
        && goal & (ROOT | MATERIAL | NOTE) == REVIEW
        && (if goal & FOLLOW != 0 {
            delay >= 5 && delay <= 365 * DAY
        } else {
            delay == 0
        })
        && val(p + learn::JOB_SOURCE) == 0
        && val(p) != DUE
        && runs <= 4
        && val(p + NOTE_ID) < 256
        && val(p + WEB_ID) < 256
        && (runs == 0
            || (val(p + LAST_COPY) > 0
                && val(p + NOTE_ID) != 0
                && (goal & HTML == 0 || val(p + WEB_ID) != 0)))
        && (val(p) == FINISHED || (runs < 4 && (runs == 0 || val(p + INTERVAL) > 0)))
}
fn bound(p: u64) -> bool {
    let s = title(p).word();
    let dir = val(p + TARGET);
    fs::is_dir(dir) && fs::generation(dir) == val(p + LIFE) && find(0, s.p, s.n, TMP) == dir
}
pub(super) fn can_resume(p: u64) -> bool {
    bound(p) && val(p + RUNS) < 4
}
pub(super) fn project_view(p: u64, dst: u64, slot: u64) {
    put64(dst + 3672 + slot * 8, val(p + RUNS));
    put64(
        dst + 3736 + slot * 8,
        if full(val(p + GOAL)) { 3 } else { 2 },
    );
    put64(dst + 3800 + slot * 8, val(p + GOAL) & 120);
}

// File names share one free sequence number across the chosen outputs.
fn path(seq: u64, kind: u64) -> Span {
    if seq == 0 {
        if kind == LEGACY_NOTE {
            return Span {
                p: names::LEGACY_PLAN_RAW as *const _ as u64,
                n: names::LEGACY_PLAN_LEN,
            };
        }
        return Span {
            p: names::PROJECT_PLAN_RAW as *const _ as u64,
            n: names::PROJECT_PLAN_LEN,
        };
    }
    let name = TMP + 32;
    let mut n = copy_name(seq);
    if kind == NOTE {
        copy(name + n, b".md" as *const _ as u64, 3);
        n = n + 3;
    } else if kind == LEGACY_NOTE {
        copy(name + n, b".txt" as *const _ as u64, 4);
        n = n + 4;
    } else if kind == HTML {
        copy(name + n, b".html" as *const _ as u64, 5);
        n = n + 5;
    }
    Span { p: name, n }
}
fn child(dir: u64, s: Span) -> u64 {
    find(dir, s.p, s.n, TMP)
}
fn sequence(root: u64) -> u64 {
    // A report must not appear to belong to an unrelated page or copy
    // with the same number, even when that output wasn't requested.
    let mut seq = 1u64;
    while seq <= 999 {
        if child(root, path(seq, NOTE)) == 0
            && child(root, path(seq, LEGACY_NOTE)) == 0
            && child(root, path(seq, HTML)) == 0
            && child(0, path(seq, ARCHIVE)) == 0
        {
            return seq;
        }
        seq = seq + 1;
    }
    0
}
fn requested(goal: u64, open: u64) -> u64 {
    if goal & IF_OPEN != 0 && open == 0 {
        goal & 31
    } else {
        goal & 63
    }
}
fn follow_up(out: &mut Text, goal: u64, delay: u64) {
    if goal & FOLLOW != 0 {
        out.line();
        out.msg(if goal & IF_OPEN == 0 {
            fly::FLOW_REMINDER
        } else {
            fly::FLOW_IF_OPEN
        });
        out.space();
        if rem(delay, 60) == 0 {
            duration(out, delay);
        } else {
            out.number(delay);
            out.push(115);
        }
    }
}
fn describe(out: &mut Text, goal: u64, seq: u64, delay: u64, open: u64, kind: u64) {
    let s = path(seq, kind);
    out.line();
    out.bytes(s.p, s.n);
    if goal & HTML != 0 {
        add!(out, b" + \0");
        let s = path(seq, HTML);
        out.bytes(s.p, s.n);
    }
    if goal & ARCHIVE != 0 {
        out.line();
        out.msg(fly::BACKUP);
        out.space();
        let s = path(seq, ARCHIVE);
        out.bytes(s.p, s.n);
    }
    if goal & IF_OPEN != 0 {
        out.line();
        out.msg(messages::REPORT_OPEN);
        out.space();
        out.number(open);
    }
    follow_up(out, requested(goal, open), delay);
}
fn previous_kind(p: u64) -> u64 {
    if get(p + RESULT_FORMAT) == MARKDOWN {
        NOTE
    } else {
        LEGACY_NOTE
    }
}
pub(super) fn receipt(out: &mut Text, p: u64) {
    if val(p + RUNS) > 0 {
        describe(
            out,
            val(p + GOAL),
            val(p + LAST_COPY),
            val(p + DELAY),
            val(p + OPEN_TASKS),
            previous_kind(p),
        );
    } else {
        if val(p + GOAL) & HTML != 0 {
            add!(out, b" + Web\0");
        }
        if val(p + GOAL) & ARCHIVE != 0 {
            add!(out, b" + \0");
            out.msg(fly::BACKUP);
        }
        follow_up(out, val(p + GOAL), val(p + DELAY));
    }
}
fn empty_slot() -> u64 {
    let mut i = 0u64;
    while i < 8 {
        if val(task(i)) == 0 {
            return task(i);
        }
        i = i + 1;
    }
    0
}

struct Request {
    name: Span,
    goal: u64,
    delay: u64,
    rule: u64,
    local: u64,
    period: u64,
    when: u64,
}

// LumaScript can schedule these two existing project operations only.
// The project binding is checked when previewed, installed and executed.
pub(super) fn script_project(name: Span) -> u64 {
    if !project(name) {
        return 0;
    }
    let id = child(0, name);
    if id != 0 && fs::is_dir(id) {
        id
    } else {
        0
    }
}

pub(super) fn install(
    out: &mut Text,
    name: Span,
    root: u64,
    handoff: bool,
    rule: u64,
    local: u64,
    period: u64,
    when: u64,
) {
    if root == 0 || script_project(name) != root {
        out.msg(fly::FLOW_PROJECT);
        return;
    }
    let req = Request {
        name,
        goal: if handoff { HANDOFF } else { REVIEW },
        delay: 0,
        rule,
        local,
        period,
        when,
    };
    req.schedule(out, root);
}

impl Request {
    fn parse(&mut self, mut args: Span, now: u64) -> bool {
        while args.n > 0 {
            let word = args.word();
            args = args.rest();
            if word.matches(fly::VERB_WEB) && self.goal & (MATERIAL | HTML) == 0 {
                self.goal = self.goal | HTML;
            } else if word.matches(fly::VERB_BACKUP) && self.goal & (MATERIAL | ARCHIVE) == 0 {
                self.goal = self.goal | ARCHIVE;
            } else if (word.matches(fly::VERB_FOLLOW) || word.matches(fly::VERB_IF_OPEN))
                && self.delay == 0
            {
                if word.matches(fly::VERB_IF_OPEN) {
                    if self.goal & MATERIAL != 0 {
                        return false;
                    }
                    self.goal = self.goal | IF_OPEN;
                }
                self.delay = interval(args.word());
                if self.delay < 5 || self.delay > 365 * DAY || now == 0 {
                    return false;
                }
                self.goal = self.goal | FOLLOW;
                args = args.rest();
            } else {
                if self.goal & MATERIAL != 0 || now == 0 || args.rest().n != 0 {
                    return false;
                }
                if word.matches(fly::VERB_IN) || word.matches(fly::VERB_EVERY) {
                    let delta = interval(args);
                    let repeat = word.matches(fly::VERB_EVERY);
                    if delta < 5 || delta > 365 * DAY || (repeat && delta < 60) {
                        return false;
                    }
                    self.period = if repeat { delta } else { 0 };
                    self.when = now + delta;
                } else {
                    self.rule = if word.matches(fly::VERB_DAILY) {
                        1
                    } else if word.matches(fly::VERB_WEEKDAYS) {
                        2
                    } else {
                        return false;
                    };
                    self.local = if args.n == 0 && learn::enabled() {
                        learn::start()
                    } else {
                        time_of_day(args)
                    };
                    if self.local >= DAY {
                        return false;
                    }
                    self.period = DAY;
                    self.when = calendar(now, self.local, self.rule);
                }
                return true;
            }
        }
        true
    }
    fn schedule(&self, out: &mut Text, root: u64) {
        let p = empty_slot();
        if p == 0 {
            out.msg(fly::TASK_FULL);
            return;
        }
        let mut i = 0u64;
        while i < 8 {
            let other = task(i);
            if val(other) != 0
                && val(other) != FINISHED
                && val(other + KIND) == FLOW
                && val(other + TARGET) == root
                && val(other + LIFE) == fs::generation(root)
                && val(other + GOAL) == self.goal
                && val(other + DELAY) == self.delay
                && val(other + RULE) == self.rule
                && val(other + LOCAL) == self.local
                && val(other + INTERVAL) == self.period
                && (self.period > 0 || val(other + DEADLINE) == self.when)
            {
                out.msg(fly::LEARN_AGAIN);
                return;
            }
            i = i + 1;
        }
        let mode = preset(self.goal);
        clear(p, STRIDE);
        put64(p, SCHEDULED);
        put64(p + KIND, FLOW);
        put64(p + TARGET, root);
        put64(p + LIFE, fs::generation(root));
        put64(p + GOAL, self.goal);
        put64(p + DELAY, self.delay);
        put64(p + INTERVAL, self.period);
        put64(p + DEADLINE, self.when);
        put64(p + RULE, self.rule);
        put64(p + LOCAL, self.local);
        copy(p + LABEL, self.name.p, self.name.n);
        set(p + LABEL + self.name.n, 32);
        copy(p + LABEL + self.name.n + 1, mode.p, mode.n);
        put64(p + LENGTH, self.name.n + mode.n + 1);
        if commit(out) {
            detail(out, div(p - TASKS, STRIDE));
        }
    }
}

// The six effects are also the only edges the kernel can execute.
// Preparing a handoff always snapshots *after* the two documents exist.
fn needs(bit: u64, goal: u64) -> u64 {
    match bit {
        ROOT => 0,
        MATERIAL => ROOT,
        NOTE => ROOT | (goal & MATERIAL),
        HTML => ROOT | NOTE,
        ARCHIVE => goal & 15,
        FOLLOW => goal & 31,
        _ => 64,
    }
}
fn choose(frames: &mut Frames, kernel: u64, facts: u64, goal: u64) -> u64 {
    let mut proc = Program::create(frames, kernel, PLANNER);
    let d = proc.page(0);
    put64(d + EVENT, SEARCH);
    put64(d + A, facts);
    put64(d + B, goal);
    put64(d + COUNT, 6);
    let mut a = 1u64;
    while a <= 6 {
        let bit = 1u64 << (a - 1);
        let edge = d + 512 + 16 * a;
        put64(edge, needs(bit, goal));
        put64(edge + 8, goal & bit);
        a = a + 1;
    }
    let choice = proc.run();
    proc.destroy(frames);
    if choice == 0 || choice > 6 {
        return 0;
    }
    let bit = 1u64 << (choice - 1);
    let required = needs(bit, goal);
    if goal & bit != 0 && facts & bit == 0 && facts & required == required {
        bit
    } else {
        0
    }
}

fn identical(id: u64, src: u64, n: u64, tmp: u64) -> bool {
    if id == 0 || n == 0 || n > 4096 || fs::size(id) != n || fs::read_file(id, tmp, 4096) != n {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if get(src + i) != get(tmp + i) {
            return false;
        }
        i = i + 1;
    }
    true
}

struct Run {
    open: u64,
    root: u64,
    seq: u64,
    note: u64,
    note_kind: u64,
    web: u64,
    plain: u64,
    html: u64,
    tmp: u64,
    n: u64,
    h: u64,
    facts: u64,
    reminder: u64,
}
impl Run {
    fn new(frames: &mut Frames, root: u64) -> Run {
        Run {
            open: 0,
            root,
            seq: 0,
            note: 0,
            note_kind: NOTE,
            web: 0,
            plain: frames.need(SYSTEM),
            html: frames.need(SYSTEM),
            tmp: frames.need(SYSTEM),
            n: 0,
            h: 0,
            facts: if root == 0 { 0 } else { ROOT },
            reminder: 0,
        }
    }
    fn release(&self, frames: &mut Frames) {
        frames.put(SYSTEM, self.tmp);
        frames.put(SYSTEM, self.html);
        frames.put(SYSTEM, self.plain);
    }
    fn windows(&self) -> u64 {
        // Only IDs, never pointers or input from a saved command.
        self.root | (self.note << 8) | (self.web << 16)
    }
    fn prepare(&mut self, req: &Request) -> bool {
        let root = self.root;
        let mut entries = 0u64;
        if req.goal & MATERIAL != 0 {
            if root != 0 {
                let folder = find(
                    root,
                    names::MATERIAL as *const _ as u64,
                    names::MATERIAL_LEN,
                    TMP,
                );
                if folder != 0 {
                    if !fs::is_dir(folder) {
                        return false;
                    }
                    self.facts = self.facts | MATERIAL;
                }
                self.note = child(root, path(0, NOTE));
                if self.note == 0 {
                    self.note = child(root, path(0, LEGACY_NOTE));
                    if self.note != 0 {
                        self.note_kind = LEGACY_NOTE;
                    }
                }
                if self.note != 0 {
                    if fs::is_dir(self.note) || fs::size(self.note) > 4096 {
                        return false;
                    }
                    self.facts = self.facts | NOTE;
                }
            }
            if self.facts & MATERIAL == 0 {
                entries = entries + 1;
            }
            if self.note == 0 {
                let mut text = Text {
                    p: self.plain,
                    n: 0,
                };
                text.msg(messages::PLAN_HEADING);
                text.bytes(req.name.p, req.name.n);
                text.msg(messages::PLAN_TEMPLATE);
                self.n = text.n;
                entries = entries + 1;
            }
        } else {
            if root == 0 {
                return false;
            }
            self.seq = sequence(root);
            if self.seq == 0 {
                return false;
            }
            self.n = report::note(root, self.plain, self.tmp, &mut self.open);
            if self.n == 0 || self.n > 4096 {
                return false;
            }
            entries = 1;
            if req.goal & HTML != 0 {
                self.h = report::web(root, self.plain, self.n, self.html, true);
                if self.h == 0 || self.h > 4096 {
                    return false;
                }
                entries = entries + 1;
            }
        }
        fs::fits_project(root, entries, self.n + self.h, req.goal & ARCHIVE != 0)
    }
    fn publish(&self, kind: u64, data: u64, n: u64) -> u64 {
        let s = path(self.seq, kind);
        let id = fs::import_file(self.root, s.p, s.n, data, n);
        if id != 0 && child(self.root, s) == id && identical(id, data, n, self.tmp) {
            id
        } else {
            0
        }
    }
    fn step(&mut self, bit: u64, req: &Request) -> bool {
        match bit {
            ROOT => {
                self.root = fs::create(0, req.name.p, req.name.n, true);
                self.root != 0 && fs::is_dir(self.root) && child(0, req.name) == self.root
            }
            MATERIAL => {
                let name = names::MATERIAL as *const _ as u64;
                let id = fs::create(self.root, name, names::MATERIAL_LEN, true);
                id != 0 && fs::is_dir(id) && find(self.root, name, names::MATERIAL_LEN, TMP) == id
            }
            NOTE => {
                self.note = self.publish(NOTE, self.plain, self.n);
                self.note != 0
            }
            HTML => {
                self.web = self.publish(HTML, self.html, self.h);
                self.web != 0
            }
            ARCHIVE => {
                let s = path(self.seq, ARCHIVE);
                let dest = fs::copy_to(self.root, 0, s.p, s.n);
                dest != 0
                    && fs::is_dir(dest)
                    && child(0, s) == dest
                    && fs::count(dest) == fs::count(self.root)
                    && identical(
                        child(dest, path(self.seq, NOTE)),
                        self.plain,
                        self.n,
                        self.tmp,
                    )
                    && (self.h == 0
                        || identical(
                            child(dest, path(self.seq, HTML)),
                            self.html,
                            self.h,
                            self.tmp,
                        ))
            }
            FOLLOW => {
                // Commit the reminder and the success receipt in one page write.
                let p = self.reminder;
                let now = clock();
                if p == 0 || val(p) != 0 || now == 0 {
                    return false;
                }
                let s = path(self.seq, self.note_kind);
                clear(p, STRIDE);
                put64(p, SCHEDULED);
                put64(p + KIND, REMINDER);
                put64(p + DEADLINE, now + req.delay);
                copy(p + LABEL, req.name.p, req.name.n);
                set(p + LABEL + req.name.n, 47);
                copy(p + LABEL + req.name.n + 1, s.p, s.n);
                put64(p + LENGTH, req.name.n + 1 + s.n);
                true
            }
            _ => false,
        }
    }
    fn plan(&mut self, frames: &mut Frames, kernel: u64, req: &Request, preview: bool) -> bool {
        if !self.prepare(req) {
            return false;
        }
        let goal = requested(req.goal, self.open);
        if goal & FOLLOW != 0 {
            self.reminder = empty_slot();
            if self.reminder == 0 {
                return false;
            }
        }
        // Each validated transition sets one previously absent goal bit.
        while self.facts != goal {
            let bit = choose(frames, kernel, self.facts, goal);
            if bit == 0 || (!preview && !self.step(bit, req)) {
                return false;
            }
            self.facts = self.facts | bit;
        }
        true
    }
    fn reopen(&mut self, p: u64) -> bool {
        if val(p + RUNS) == 0 || !bound(p) {
            return false;
        }
        self.seq = val(p + LAST_COPY);
        self.note_kind = previous_kind(p);
        self.note = child(self.root, path(self.seq, self.note_kind));
        if self.note == 0
            || self.note != val(p + NOTE_ID)
            || fs::generation(self.note) != val(p + NOTE_LIFE)
            || fs::is_dir(self.note)
        {
            return false;
        }
        if val(p + GOAL) & HTML != 0 {
            self.web = child(self.root, path(self.seq, HTML));
            if self.web == 0
                || self.web != val(p + WEB_ID)
                || fs::generation(self.web) != val(p + WEB_LIFE)
            {
                return false;
            }
            // Never open substituted markup, even if a document was edited
            // in place. Rebuild the passive page from the current note.
            let n = fs::read_file(self.note, self.plain, 4096);
            if n == 0 || n > 4096 {
                return false;
            }
            let h = report::web(self.root, self.plain, n, self.html, self.note_kind == NOTE);
            if !identical(self.web, self.html, h, self.tmp) {
                return false;
            }
        }
        true
    }
}

fn scheduled(frames: &mut Frames, kernel: u64, p: u64, now: u64) -> u64 {
    // File transactions are separate. A reset during a write leaves the
    // workflow stopped until its owner explicitly resumes it.
    put64(p, BLOCKED);
    if !save() || !can_resume(p) {
        return 0;
    }
    let req = Request {
        name: title(p).word(),
        goal: val(p + GOAL),
        delay: val(p + DELAY),
        rule: 0,
        local: 0,
        period: 0,
        when: 0,
    };
    let mut run = Run::new(frames, val(p + TARGET));
    let ok = run.plan(frames, kernel, &req, false);
    run.release(frames);
    if !ok {
        return 0;
    }
    let runs = val(p + RUNS) + 1;
    put64(p + RUNS, runs);
    set(p + RESULT_FORMAT, MARKDOWN);
    put64(p + OPEN_TASKS, run.open);
    put64(p + LAST_COPY, run.seq);
    put64(p + NOTE_ID, run.note);
    put64(p + NOTE_LIFE, fs::generation(run.note));
    put64(p + WEB_ID, run.web);
    put64(p + WEB_LIFE, fs::generation(run.web));
    let when = next(p, now);
    put64(p + DEADLINE, when);
    put64(
        p,
        if when == 0 || runs >= 4 {
            FINISHED
        } else {
            SCHEDULED
        },
    );
    if save() {
        run.windows()
    } else {
        0
    }
}
pub(super) fn background(frames: &mut Frames, kernel: u64, p: u64, now: u64) {
    scheduled(frames, kernel, p, now);
}

fn direct(frames: &mut Frames, kernel: u64, out: &mut Text, req: &Request, preview: bool) -> u64 {
    let root = child(0, req.name);
    if (root == 0 && req.goal & MATERIAL == 0) || !fs::is_dir(root) {
        out.msg(fly::FLOW_PROJECT);
        return 0;
    }
    if req.when != 0 && !preview {
        if req.delay > 0 && count_slots() < 2 {
            out.msg(fly::TASK_FULL);
            return 0;
        }
        req.schedule(out, root);
        return 0;
    }
    if req.delay > 0 && req.goal & IF_OPEN == 0 && empty_slot() == 0 {
        out.msg(fly::TASK_FULL);
        return 0;
    }
    let mut run = Run::new(frames, root);
    let ok = run.plan(frames, kernel, req, preview);
    run.release(frames);
    if !ok {
        out.msg(fly::FLOW_BLOCKED);
        return 0;
    }
    if !preview {
        if run.reminder != 0 && !commit(out) {
            return 0;
        }
        dialog::select(run.root);
        if !available() {
            out.msg(fly::ERROR);
            return 0;
        }
    }
    out.msg(if preview {
        fly::FLOW_PREVIEW
    } else {
        fly::FLOW_READY
    });
    out.space();
    out.bytes(req.name.p, req.name.n);
    if req.goal & MATERIAL != 0 {
        add!(out, b" / \0");
        out.bytes(names::MATERIAL as *const _ as u64, names::MATERIAL_LEN);
    }
    describe(out, req.goal, run.seq, req.delay, run.open, run.note_kind);
    if preview {
        0
    } else {
        run.windows()
    }
}
fn count_slots() -> u64 {
    let mut free = 0u64;
    let mut i = 0u64;
    while i < 8 {
        if val(task(i)) == 0 {
            free = free + 1;
        }
        i = i + 1;
    }
    free
}

pub(in crate::agent::lumafly) fn workflow(
    frames: &mut Frames,
    kernel: u64,
    out: &mut Text,
    input: Span,
    workspace: &mut u64,
) -> bool {
    let op = input.word();
    let args = input.rest();
    let open = op.matches(fly::VERB_OPEN);
    if open || op.matches(fly::VERB_RUN) {
        let num = args.number();
        if num == 0 || num > 8 || val(task(num - 1)) == 0 || val(task(num - 1) + KIND) != FLOW {
            if open {
                out.msg(fly::TASK_MISSING);
            }
            return open;
        }
        let p = task(num - 1);
        if open {
            let mut run = Run::new(frames, val(p + TARGET));
            if run.reopen(p) {
                *workspace = run.windows();
            }
            run.release(frames);
        } else if val(p) != SCHEDULED {
            out.msg(fly::TASK_INVALID);
            return true;
        } else if clock() == 0 {
            out.msg(fly::CLOCK);
            return true;
        } else {
            *workspace = scheduled(frames, kernel, p, clock());
        }
        if *workspace != 0 {
            dialog::select(val(p + TARGET));
        }
        if !available() {
            out.msg(fly::ERROR);
        } else if open && *workspace == 0 {
            out.msg(fly::FLOW_UNAVAILABLE);
        } else if *workspace == 0 {
            out.msg(fly::FLOW_BLOCKED);
        } else {
            detail(out, num - 1);
        }
        return true;
    }
    let preview = op.matches(fly::VERB_PREVIEW);
    let name;
    let goal;
    let options;
    if op.matches(fly::VERB_FLOW) || preview {
        name = args.word();
        let kind = args.rest().word();
        goal = if kind.matches(fly::VERB_START) {
            START
        } else if kind.matches(fly::VERB_REVIEW) {
            REVIEW
        } else if kind.matches(fly::VERB_HANDOFF) {
            HANDOFF
        } else {
            0
        };
        options = args.rest().rest();
    } else {
        let phrase;
        if input.begins(fly::VERB_SETUP_PROJECT) {
            phrase = fly::VERB_SETUP_PROJECT;
            goal = START;
        } else if input.begins(fly::VERB_PROJECT_REVIEW) {
            phrase = fly::VERB_PROJECT_REVIEW;
            goal = REVIEW;
        } else if input.begins(fly::VERB_PROJECT_HANDOFF) {
            phrase = fly::VERB_PROJECT_HANDOFF;
            goal = HANDOFF;
        } else {
            return false;
        }
        name = input.after(phrase.len()).word();
        options = input.after(phrase.len()).rest();
    }
    let mut req = Request {
        name,
        goal,
        delay: 0,
        rule: 0,
        local: 0,
        period: 0,
        when: 0,
    };
    if goal == 0 || !project(name) || !req.parse(options, clock()) || (preview && req.when != 0) {
        out.msg(fly::FLOW_USAGE);
    } else {
        *workspace = direct(frames, kernel, out, &req, preview);
    }
    true
}
