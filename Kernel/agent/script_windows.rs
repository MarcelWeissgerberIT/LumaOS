//! CPU 0 owns the descriptors, the staged source and the extension preview.
//! Controls refer to slots. No EL0 address, filename or script from a
//! window request is used to select the file or the destination.
use super::*;
#[path = "script_extend.rs"]
mod extend;
pub(super) fn controls(text: &mut Text, kind: u64, start: u64) {
    extend::controls(text, kind, start);
}

// One synchronous launch projection, distinct from the Studio session.
const VIEW: u64 = SESSION + 4096;
const ID: u64 = VIEW + 2048;
const DOC: u64 = VIEW + 4096;
const DESC: u64 = DOC + 4096;
const INPUT_PAGE: u64 = DESC + 2048;
const PREVIEW: u64 = DESC + 4096;
const CANDIDATE: u64 = PREVIEW + 4096;
const SEQUENCE: u64 = CANDIDATE + 4096;

pub(super) fn reset() {
    clear(VIEW, SEQUENCE - VIEW);
}
pub fn script_file() -> u64 {
    val(ID)
}
pub(super) fn stage(id: u64, b: u64) {
    put64(ID, id);
    copy(VIEW, b, ls::WINDOW_BYTES);
}
pub(super) fn present(dst: u64, mode: u64) {
    if mode == ls::WINDOW {
        copy(dst, VIEW, ls::WINDOW_BYTES);
    } else {
        copy(dst + ls::NAME, PREVIEW + ls::NAME, 16);
        copy(dst + ls::TARGET, PREVIEW + ls::TARGET, 16);
        put64(dst + ls::PREVIEW_ID, val(PREVIEW + ls::PREVIEW_ID));
    }
}

fn variable(b: u64, i: u64) -> u64 {
    b + ls::VARS + i * ls::VAR_SIZE
}
fn slot(b: u64, i: u64) -> u64 {
    b + ls::VALUES + i * ls::SLOT
}
fn text(p: u64, empty: bool) -> bool {
    string(p, 24).n <= 24 && label(p, empty)
}
pub(super) fn valid_panel(b: u64) -> bool {
    let count = val(b + ls::VAR_COUNT);
    let buttons = val(b + ls::COUNT);
    if count == 0
        || count > 4
        || buttons > 4
        || val(b + ls::DATABASE) > 1
        || val(b + ls::ROLLOVER) > 1
        || !label(b + ls::MESSAGE, true)
    {
        return false;
    }
    let mut list = false;
    let mut interactive = buttons != 0;
    let mut i = 0u64;
    while i < count {
        let v = variable(b, i);
        let x = slot(b, i);
        let view = val(v + ls::VAR_VIEW);
        let kind = val(v + ls::VAR_TYPE);
        if !identifier(string(v + ls::VAR_NAME, 12), 12) || !label(v + ls::VAR_LABEL, false) {
            return false;
        }
        if kind == ls::LIST {
            if list || view != ls::ROWS || val(x) > ls::MAX_ROWS {
                return false;
            }
            list = true;
            let mut j = 0u64;
            while j < val(x) {
                if !text(b + ls::ENTRIES + j * ls::SLOT, false) {
                    return false;
                }
                j = j + 1;
            }
        } else if (view != ls::SHOW && view != ls::FIELD)
            || (kind != ls::INT && kind != ls::TEXT)
            || (kind == ls::INT && val(x) > 999999)
            || (kind == ls::TEXT && !text(x, true))
        {
            return false;
        }
        interactive = interactive || view != ls::SHOW;
        i = i + 1;
    }
    i = 0;
    while i < buttons {
        let k = b + ls::KEYS + i * ls::KEY_SIZE;
        let op = val(k + ls::KEY_OP);
        let target = val(k + ls::KEY_VAR);
        if target == 0 || target > count || !label(k + ls::KEY_LABEL, false) {
            return false;
        }
        let kind = val(variable(b, target - 1) + ls::VAR_TYPE);
        if (kind == ls::LIST && op != ls::APPEND)
            || (kind == ls::TEXT && op != ls::SET)
            || (kind == ls::INT && (op < ls::ADD || op > ls::SET))
        {
            return false;
        }
        i = i + 1;
    }
    interactive
}

fn rows(out: &mut Text, b: u64, start: u64) {
    let mut i = 0u64;
    while i < val(b + ls::VAR_COUNT) {
        if val(variable(b, i) + ls::VAR_TYPE) == ls::LIST {
            let count = val(slot(b, i));
            if start > count && start > 1 {
                out.msg(fly::LS_ROW);
                return;
            }
            let mut j = start - 1;
            while j < count && out.n < 227 {
                if out.n != 0 {
                    out.line();
                }
                out.number(j + 1);
                out.space();
                out.label(b + ls::ENTRIES + j * ls::SLOT);
                j = j + 1;
            }
            if out.n == 0 {
                out.number(0);
            }
            return;
        }
        i = i + 1;
    }
    if out.n == 0 {
        out.msg(fly::LS_ROW);
    }
}
pub(super) fn describe_panel(out: &mut Text, b: u64) {
    let mut i = 0u64;
    while i < val(b + ls::VAR_COUNT) {
        let v = variable(b, i);
        let x = slot(b, i);
        if i != 0 {
            out.line();
        }
        out.number(i + 1);
        out.space();
        out.label(v + ls::VAR_LABEL);
        out.space();
        if val(v + ls::VAR_TYPE) == ls::TEXT {
            out.label(x);
        } else {
            out.number(val(x));
        }
        i = i + 1;
    }
    if get(b + ls::MESSAGE) != 0 {
        out.line();
        out.label(b + ls::MESSAGE);
    }
    i = 0;
    while i < val(b + ls::COUNT) {
        out.line();
        out.push(91);
        out.number(i + 1);
        out.push(93);
        out.space();
        out.label(b + ls::KEYS + i * ls::KEY_SIZE + ls::KEY_LABEL);
        i = i + 1;
    }
    rows(out, b, 1);
}

// Always reparse in a fresh planner. A window is a view, never the source
// of truth for counters, hidden slots, list rows or their bindings.
struct Event {
    op: u64,
    arg: u64,
    src: u64,
    len: u64,
}
const READ_ONLY: Event = Event {
    op: 0,
    arg: 0,
    src: 0,
    len: 0,
};
fn evaluate(frames: &mut Frames, kernel: u64, id: u64, event: &Event, out: &mut Text) -> bool {
    if !fs::encrypted() || id == 0 || fs::is_dir(id) {
        out.msg(fly::LS_WINDOW_STALE);
        return false;
    }
    let n = fs::size(id);
    if n == 0 || n > 4096 || fs::read_file(id, DOC, 4096) != n {
        out.msg(messages::READ_ERROR);
        return false;
    }
    let mut proc = Program::create(frames, kernel, PLANNER);
    let d = proc.page(0);
    let b = proc.page(1);
    copy(proc.page(2), DOC, n);
    put64(d + EVENT, ls::EVALUATE);
    put64(d + LEN, n);
    let op = event.op;
    let scalar = op == ls::ACT_BUTTON && event.len == 0;
    if scalar {
        put64(d + ls::PRESS, event.arg);
        put64(d + ls::CURRENT, val(DESC + ls::VALUE));
    } else {
        put64(d + ls::EVENT_OP, op);
        put64(d + ls::EVENT_ARG, event.arg);
        if event.len != 0 {
            copy(d + ls::INPUTS, event.src, event.len);
        }
    }
    let readable = state::prepare(id, DOC, n, d, !scalar && op != ls::ACT_RESET);
    let status = proc.run();
    let mut ok = false;
    let kind = val(b + ls::KIND);
    if status != ls::OK {
        diagnostic(out, status, val(d + ls::LINE), val(d + ls::COLUMN));
    } else if !valid(b) || (kind != ls::APP && kind != ls::RICH) {
        out.msg(fly::LS_LIMIT);
    } else if !readable && state::database(b) {
        out.msg(messages::DB_DAMAGED);
    } else if (scalar && kind != ls::APP)
        || (op != 0 && op != ls::ACT_RESET && !scalar && kind != ls::RICH)
    {
        out.msg(fly::LS_WINDOW_STALE);
    } else if op != 0 && !state::commit(id, b, op == ls::ACT_RESET) {
        state::save_error(out, b);
    } else {
        copy(DESC, b, ls::WINDOW_BYTES);
        put64(DESC + ls::START_OFFSET, val(d + ls::START_OFFSET));
        put64(DESC + ls::END_OFFSET, val(d + ls::END_OFFSET));
        ok = true;
    }
    proc.destroy(frames);
    ok
}

fn title(b: u64, name: Span) {
    clear(b + ls::NAME, 16);
    copy(b + ls::NAME, name.p, name.n);
}
// A stopped window retains no app data. Restore it from the bound
// document in a clean planner without pressing a button or saving.
pub fn script_reload(frames: &mut Frames, kernel: u64, id: u64, dst: u64, err: u64) -> bool {
    let mut out = Text { p: err, n: 0 };
    if !evaluate(frames, kernel, id, &READ_ONLY, &mut out) {
        return false;
    }
    let len = fs::name(id, PATH, 15);
    if len <= 3 || len > 15 {
        return false;
    }
    title(
        DESC,
        Span {
            p: PATH,
            n: len - 3,
        },
    );
    copy(dst, DESC, ls::WINDOW_BYTES);
    true
}

pub fn script_action(
    frames: &mut Frames,
    kernel: u64,
    id: u64,
    op: u64,
    arg: u64,
    src: u64,
    n: u64,
    dst: u64,
    err: u64,
) -> u64 {
    let mut out = Text { p: err, n: 0 };
    clear(err, 256);
    let scalar = op == ls::ACT_BUTTON && n == 0 && arg > 0 && arg <= 3;
    let accepted = scalar
        || (op == ls::ACT_BUTTON && arg > 0 && arg <= 4 && n == ls::INPUT_BYTES)
        || (op == ls::ACT_SAVE && arg <= 4 && n == ls::INPUT_BYTES)
        || (op == ls::ACT_REMOVE && arg > 0 && arg <= ls::MAX_ROWS && n == 0)
        || (op == ls::ACT_RESET && arg == 0 && n == 0);
    let before = frames.free;
    if !accepted {
        out.msg(fly::LS_FORM);
    } else if !scalar || evaluate(frames, kernel, id, &READ_ONLY, &mut out) {
        if evaluate(
            frames,
            kernel,
            id,
            &Event {
                op,
                arg,
                src,
                len: n,
            },
            &mut out,
        ) {
            let len = fs::name(id, PATH, 15);
            if len > 3 && len <= 15 {
                title(
                    DESC,
                    Span {
                        p: PATH,
                        n: len - 3,
                    },
                );
            }
            copy(dst, DESC, ls::WINDOW_BYTES);
            if current(id, ls::APP) {
                copy(SESSION, DESC, ls::BYTES);
            }
        }
    }
    crate::ensure(before == frames.free, 0xc06);
    if out.n >= 256 {
        set(err + 255, 0);
        return 255;
    }
    out.n
}

// For terminal edits, reconstruct the other fields from their last saved
// values. A button or form submit persists the complete change atomically.
fn inputs(index: u64, replacement: Span) {
    clear(INPUT_PAGE, ls::INPUT_BYTES);
    let mut i = 0u64;
    while i < val(DESC + ls::VAR_COUNT) {
        let v = variable(DESC, i);
        if val(v + ls::VAR_VIEW) == ls::FIELD {
            let x = slot(DESC, i);
            let dst = INPUT_PAGE + i * ls::SLOT;
            let mut t = Text { p: dst + 8, n: 0 };
            if i + 1 == index {
                copy(t.p, replacement.p, replacement.n);
                t.n = replacement.n;
            } else if val(v + ls::VAR_TYPE) == ls::INT {
                t.number(val(x));
            } else {
                t.label(x);
            }
            put64(dst, t.n);
        }
        i = i + 1;
    }
}

fn lookup(name: Span) -> u64 {
    copy(PATH, name.p, name.n);
    copy(PATH + name.n, b".md" as *const _ as u64, 3);
    find(0, PATH, name.n + 3, SCRATCH)
}
pub(super) fn launch(out: &mut Text, id: u64, name: Span) -> u64 {
    title(DESC, name);
    stage(id, DESC);
    copy(SESSION, DESC, ls::BYTES);
    put64(FILE, id);
    put64(LIFE, fs::generation(id));
    put64(REV, fs::revision(id));
    describe(out, DESC);
    ls::WINDOW
}
pub(super) fn command(
    frames: &mut Frames,
    kernel: u64,
    out: &mut Text,
    name: Span,
    op: u64,
    args: Span,
) -> u64 {
    let id = lookup(name);
    if id == 0 {
        out.msg(messages::ENTRY_MISSING);
        return 0;
    }
    if op == EXTEND || op == APPLY {
        return extend::request(frames, kernel, out, name, id, args, op == APPLY);
    }
    if !current(id, ls::RICH) {
        out.msg(fly::LS_REOPEN);
        return 0;
    }
    if !evaluate(frames, kernel, id, &READ_ONLY, out) {
        return 0;
    }
    let arg = args.word().number();
    if op == ROWS {
        if args.n == 0 {
            rows(out, DESC, 1);
        } else if arg > 0 && arg <= ls::MAX_ROWS && args.n == 1 {
            rows(out, DESC, arg);
        } else {
            out.msg(fly::LS_ROW);
        }
        return 0;
    }
    let mut event = Event {
        op: ls::ACT_BUTTON,
        arg,
        src: INPUT_PAGE,
        len: ls::INPUT_BYTES,
    };
    if op == INPUT {
        let replacement = args.rest();
        if args.word().n != 1 || arg == 0 || arg > 4 || replacement.n > 24 {
            diagnostic(out, ls::E_FORM, 0, 0);
            return 0;
        }
        inputs(arg, replacement);
        event.op = ls::ACT_SAVE;
    } else if op == REMOVE {
        if args.n != 1 || arg == 0 || arg > ls::MAX_ROWS {
            diagnostic(out, ls::E_ROW, 0, 0);
            return 0;
        }
        event.op = ls::ACT_REMOVE;
        event.len = 0;
    } else {
        if args.n != 1 || arg == 0 || arg > 4 {
            out.msg(fly::LS_BUTTON);
            return 0;
        }
        inputs(0, args);
    }
    if !evaluate(frames, kernel, id, &event, out) {
        return 0;
    }
    launch(out, id, name)
}
