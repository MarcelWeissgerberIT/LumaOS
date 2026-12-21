//! Observe, search in a private EL0 process, execute one step, then
//! verify its effect in LumaFS. CPU 0 serializes steps with user input.
use super::*;

// Six monotonic facts per search. A user edit may invalidate a fact
// by the time the next search starts.
const ROOT: u64 = 1;
const MATERIAL: u64 = 2;
const GENERATED: u64 = 4;
const SAVED: u64 = 8;
const STEPS: u64 = 16;
const BACKUP: u64 = 32;
const FULL: u64 = ROOT | MATERIAL | GENERATED | SAVED | STEPS | BACKUP;
const LAST_ACTION: u64 = 9;

const TARGET: u64 = STATE + 2048;
const ANSWER_LEN: u64 = TARGET + 8;
const REPLANS: u64 = TARGET + 16;
const LAST: u64 = TARGET + 24;
const FOLDER_NAME: u64 = TARGET + 32;
const ANSWER_NAME: u64 = TARGET + 40;
const STEP_NAME: u64 = TARGET + 48;
const SECURED: u64 = TARGET + 56;
const REASON: u64 = TARGET + 64;
const STEP_TEXT: u64 = STATE + 2304;
const CHECK: u64 = STATE + 2560;
const MAX_ACTIONS: u64 = 12;
const MAX_CHANGES: u64 = 4;

pub(super) fn recorded() -> bool {
    val(TARGET) != 0
}
fn skip(src: u64, n: u64, mut i: u64) -> u64 {
    while i < n && get(src + i) == 32 {
        i = i + 1;
    }
    i
}

pub(super) fn start(out: &mut Text, src: u64, n: u64) {
    let mut len = 0u64;
    while len < n && get(src + len) != 32 {
        let c = fold(get(src + len));
        if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 45 || c == 95) {
            add!(out, messages::GOAL_NAME_INVALID.ptr());
            return;
        }
        len = len + 1;
    }
    if len == 0 || len > 15 {
        add!(out, messages::GOAL_USAGE.ptr());
        return;
    }
    let mut at = skip(src, n, len);
    let mut target = FULL;
    if at < n && get(src + at) == 43 {
        let first = at;
        while at < n && get(src + at) != 32 {
            at = at + 1;
        }
        let size = at - first;
        target = if size == lexicon::TEXT_OPTION.len()
            && same(src + first, lexicon::TEXT_OPTION.addr(), size)
        {
            ROOT | GENERATED | SAVED
        } else if size == lexicon::STRUCTURE_OPTION.len()
            && same(src + first, lexicon::STRUCTURE_OPTION.addr(), size)
        {
            ROOT | MATERIAL | STEPS
        } else if size == lexicon::COPY_OPTION.len()
            && same(src + first, lexicon::COPY_OPTION.addr(), size)
        {
            ROOT | BACKUP
        } else {
            add!(out, messages::GOAL_OPTIONS.ptr());
            return;
        };
        at = skip(src, n, at);
    }
    let id = find(0, src, len, TMP);
    if id != 0 && !fs::is_dir(id) {
        add!(out, messages::GOAL_NAME_TAKEN.ptr());
        return;
    }
    if target == ROOT | BACKUP {
        if at != n || id == 0 {
            add!(out, messages::GOAL_BACKUP_USAGE.ptr());
            return;
        }
    } else if at == n {
        add!(out, messages::GOAL_MISSING.ptr());
        return;
    }
    if target & BACKUP != 0 && id != 0 && !fs::watchable(id) {
        add!(out, messages::GOAL_BACKUP_LIMIT.ptr());
        return;
    }
    reset();
    save(TARGET, target);
    save(JOB_LANGUAGE, crate::language_id());
    save(ID, id);
    save(LIFE, fs::generation(id));
    save(REV, fs::revision(id));
    save(PATH_LEN, len);
    save(INPUT_LEN, n - at);
    let mut i = 0u64;
    while i < len {
        set(PATH + i, get(src + i));
        i = i + 1;
    }
    i = at;
    while i < n {
        set(INPUT + i - at, get(src + i));
        i = i + 1;
    }
    save(MODE, PLANNING);
    later();
    report(out);
}

fn name(action: u64) -> u64 {
    match action {
        2 => names::MATERIAL as *const _ as u64,
        3 => names::COLLECTION as *const _ as u64,
        5 => names::MODEL as *const _ as u64,
        6 => names::REPLY as *const _ as u64,
        7 => names::STEPS as *const _ as u64,
        8 => names::TASKS as *const _ as u64,
        _ => b"\0" as *const _ as u64,
    }
}
fn chars(action: u64) -> u64 {
    match action {
        2 => names::MATERIAL_LEN,
        3 => names::COLLECTION_LEN,
        5 => names::MODEL_LEN,
        6 => names::REPLY_LEN,
        7 => names::STEPS_LEN,
        8 => names::TASKS_LEN,
        _ => 0,
    }
}
fn effect(action: u64) -> u64 {
    match action {
        1 => ROOT,
        2 | 3 => MATERIAL,
        4 => GENERATED,
        5 | 6 => SAVED,
        7 | 8 => STEPS,
        9 => BACKUP,
        _ => 0,
    }
}
fn needs(action: u64) -> u64 {
    match action {
        1 => 0,
        2 | 3 | 4 => ROOT,
        5 | 6 => ROOT | GENERATED,
        7 | 8 => ROOT | MATERIAL | (val(TARGET) & SAVED),
        9 => val(TARGET) & 31,
        _ => 64,
    }
}

fn steps() -> u64 {
    // Compare files using the original language even if the UI has changed.
    let lang = val(JOB_LANGUAGE);
    let mut text = Text { p: STEP_TEXT, n: 0 };
    text.label(messages::STEPS_GOAL.ptr_for(lang) as u64);
    text.bytes(INPUT, val(INPUT_LEN));
    text.label(messages::STEPS_COLLECT.ptr_for(lang) as u64);
    text.label(name(val(FOLDER_NAME)));
    if val(TARGET) & SAVED != 0 {
        text.label(messages::STEPS_REVIEW_ANSWER.ptr_for(lang) as u64);
        text.label(name(val(ANSWER_NAME)));
    } else {
        text.label(messages::STEPS_REVIEW_RESULTS.ptr_for(lang) as u64);
    }
    text.label(messages::STEPS_OPEN_QUESTIONS.ptr_for(lang) as u64);
    text.n
}

fn matches_file(id: u64, src: u64, n: u64) -> bool {
    if n == 0 || n > 256 || fs::is_dir(id) || fs::size(id) != n || fs::read_at(id, CHECK, n, 0) != n
    {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if get(CHECK + i) != get(src + i) {
            return false;
        }
        i = i + 1;
    }
    true
}

struct Observed {
    facts: u64,
    available: u64,
}
impl Observed {
    // Each goal admits two equivalent names. Reuse matching results and
    // leave files with different contents intact.
    fn inspect(&mut self, root: u64, first: u64, choice: u64, src: u64, len: u64) {
        save(choice, 0);
        let mut a = first;
        while a <= first + 1 {
            let item = if root == 0 {
                0u64
            } else {
                find(root, name(a), chars(a), TMP)
            };
            if item == 0 {
                self.available = self.available | (1 << a);
            } else if (first == 2 && fs::is_dir(item))
                || (first != 2 && matches_file(item, src, len))
            {
                self.facts = self.facts | effect(a);
                save(choice, a);
                return;
            }
            a = a + 1;
        }
    }
    fn allowed(&self, action: u64) -> bool {
        action >= 1
            && action <= LAST_ACTION
            && self.available & (1 << action) != 0
            && val(TARGET) & effect(action) != 0
            && self.facts & effect(action) == 0
    }
}
fn observe(root: u64) -> Observed {
    let mut state = Observed {
        facts: 0,
        available: (1 << 1) | (1 << 4) | (1 << 9),
    };
    if root != 0 {
        state.facts = ROOT;
    }
    if val(ANSWER_LEN) > 0 {
        state.facts = state.facts | GENERATED;
    }
    if val(TARGET) & MATERIAL != 0 {
        state.inspect(root, 2, FOLDER_NAME, 0, 0);
    }
    if val(TARGET) & SAVED != 0 {
        state.inspect(root, 5, ANSWER_NAME, OUTPUT, val(ANSWER_LEN));
    }
    if val(TARGET) & STEPS != 0 {
        let n = if state.facts & needs(7) == needs(7) {
            steps()
        } else {
            0
        };
        state.inspect(root, 7, STEP_NAME, STEP_TEXT, n);
    }
    state
}

// The search process receives facts, target states and allowed edges.
// Its result never specifies a path or memory address.
fn choose(frames: &mut Frames, kernel: u64, state: &Observed) -> u64 {
    let mut proc = Program::create(frames, kernel, PLANNER);
    let d = proc.page(0);
    save(d + EVENT, SEARCH);
    save(d + A, state.facts);
    save(d + B, val(TARGET));
    save(d + COUNT, LAST_ACTION);
    let mut a = 1u64;
    while a <= LAST_ACTION {
        let at = d + 512 + 16 * a;
        save(at, needs(a));
        save(at + 8, if state.allowed(a) { effect(a) } else { 0 });
        a = a + 1;
    }
    let picked = proc.run();
    proc.destroy(frames);
    if state.allowed(picked) && state.facts & needs(picked) == needs(picked) {
        picked
    } else {
        0
    }
}

fn perform(frames: &mut Frames, kernel: u64, action: u64) -> bool {
    let id = val(ID);
    match action {
        1 => {
            let root = fs::create(0, PATH, val(PATH_LEN), true);
            if root == 0 {
                return false;
            }
            save(ID, root);
            save(LIFE, fs::generation(root));
            true
        }
        2 | 3 => fs::create(id, name(action), chars(action), true) != 0,
        4 => {
            let n = language::generate_for(
                frames,
                kernel,
                INPUT,
                val(INPUT_LEN),
                OUTPUT,
                val(JOB_LANGUAGE),
            );
            if n == 0 || n > 256 {
                return false;
            }
            save(ANSWER_LEN, n);
            true
        }
        5 | 6 => fs::import_file(id, name(action), chars(action), OUTPUT, val(ANSWER_LEN)) != 0,
        7 | 8 => fs::import_file(id, name(action), chars(action), STEP_TEXT, steps()) != 0,
        9 => {
            let dest = copy_version(id);
            if dest == 0 || !fs::is_dir(dest) || fs::count(dest) != fs::count(id) {
                return false;
            }
            let copied = observe(dest);
            if copied.facts & needs(9) != needs(9) {
                return false;
            }
            save(SECURED, dest);
            true
        }
        _ => false,
    }
}

fn current() -> bool {
    let id = val(ID);
    fs::encrypted()
        && find(0, PATH, val(PATH_LEN), TMP) == id
        && (id == 0 || (fs::is_dir(id) && fs::generation(id) == val(LIFE)))
}
fn finish(reason: u64) {
    let ok = reason == 0;
    save(REASON, reason);
    save(MODE, if ok { DONE } else { ERROR });
    // Only the status and chosen names remain in volatile state.
    let mut i = 0u64;
    while i < 512 {
        save(INPUT + i, 0);
        save(STEP_TEXT + i, 0);
        i = i + 8;
    }
    save(ANSWER_LEN, 0);
    if ok {
        say!(b"JOB GOAL DONE\r\n\0");
    } else {
        say!(b"JOB GOAL STOP\r\n\0");
    }
}

pub(super) fn step(frames: &mut Frames, kernel: u64) {
    if !current() {
        finish(1);
        return;
    }
    if val(NUM) >= MAX_ACTIONS {
        finish(2);
        return;
    }
    let id = val(ID);
    if id != 0 && fs::revision(id) != val(REV) {
        if val(REPLANS) >= MAX_CHANGES {
            finish(2);
            return;
        }
        save(REPLANS, val(REPLANS) + 1);
        say!(b"JOB GOAL REPLAN\r\n\0");
    }
    let state = observe(id);
    if state.facts & val(TARGET) == val(TARGET) {
        finish(0);
        return;
    }
    let a = choose(frames, kernel, &state);
    if a == 0 {
        finish(3);
        return;
    }
    if !current() {
        finish(1);
        return;
    }
    if !perform(frames, kernel, a) {
        finish(if a == 4 { 5 } else { 4 });
        return;
    }
    if !current() {
        finish(1);
        return;
    }
    let root = val(ID);
    let after = observe(root);
    let facts = after.facts | if val(SECURED) != 0 { BACKUP } else { 0 };
    if facts & effect(a) == 0 || !fs::encrypted() {
        finish(6);
        return;
    }
    save(REV, fs::revision(root));
    save(NUM, val(NUM) + 1);
    save(LAST, a);
    say!(b"JOB GOAL action=\0");
    crate::hex(a);
    crate::newline();
    if facts & val(TARGET) == val(TARGET) {
        finish(0);
    }
}

pub(super) fn report(out: &mut Text) {
    match job() {
        PLANNING => add!(out, messages::GOAL_ACTIVE.ptr()),
        DONE => add!(out, messages::GOAL_DONE.ptr()),
        _ => add!(out, messages::GOAL_PAUSED.ptr()),
    }
    out.bytes(PATH, val(PATH_LEN));
    add!(out, messages::GOAL_STEP_COUNT.ptr());
    out.number(val(NUM));
    add!(out, messages::GOAL_REPLAN_COUNT.ptr());
    out.number(val(REPLANS));
    if val(FOLDER_NAME) > 0 {
        out.push(10);
        out.label(name(val(FOLDER_NAME)));
        out.push(47);
    }
    if val(ANSWER_NAME) > 0 {
        out.push(10);
        out.label(name(val(ANSWER_NAME)));
    }
    if val(STEP_NAME) > 0 {
        out.push(10);
        out.label(name(val(STEP_NAME)));
    }
    if val(SECURED) != 0 {
        add!(out, messages::GOAL_BACKUP_PATH.ptr());
        out.bytes(NAME, 9);
    }
    if job() == PLANNING {
        if val(LAST) == 4 {
            add!(out, messages::GOAL_TEXT_READY.ptr());
        }
        add!(out, messages::CANCEL_HINT.ptr());
    } else if job() == ERROR {
        match val(REASON) {
            1 => add!(out, messages::GOAL_PROJECT_UNAVAILABLE.ptr()),
            2 => add!(out, messages::GOAL_CHANGE_LIMIT.ptr()),
            3 => add!(out, messages::GOAL_NO_PLAN.ptr()),
            4 => add!(out, messages::GOAL_SAVE_FAILED.ptr()),
            5 => add!(out, messages::GOAL_MODEL_EMPTY.ptr()),
            _ => add!(out, messages::GOAL_RESULT_UNCONFIRMED.ptr()),
        }
    }
}
