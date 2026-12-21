//! Bridge between explicit user requests, an isolated EL0 interpreter and
//! the existing LumaFLY scheduler. Neither source nor labels enter a shell.
use super::*;
use crate::script_abi as ls;
#[path = "script_state.rs"]
mod state;

// One foreground session, never serialized. Bind the visible result to the
// source lifetime and revision, and project automations to a directory lifetime.
const SESSION: u64 = 0xce00_6000;
const FILE: u64 = SESSION + 512;
const LIFE: u64 = SESSION + 520;
const REV: u64 = SESSION + 528;
const ROOT: u64 = SESSION + 536;
const ROOT_LIFE: u64 = SESSION + 544;
const PATH: u64 = SESSION + 640;
const SCRATCH: u64 = SESSION + 704;
const GENERATED: u64 = SESSION + 768;
const LIBRARY: u64 = SESSION + 1024;

pub(in crate::agent) fn reset() {
    clear(SESSION, 4096);
    windows::reset();
}
pub fn present(dst: u64, mode: u64) {
    clear(dst, 4096);
    if mode == ls::WINDOW || mode == ls::PREVIEW {
        windows::present(dst, mode);
    } else if mode == ls::LIBRARY {
        copy(dst, LIBRARY, ls::ITEMS + ls::MAX_ITEMS * ls::ITEM_SIZE);
    } else {
        copy(dst, SESSION, ls::BYTES);
    }
}

macro_rules! word {
    ($s:expr, $text:expr) => {{
        let ptr = $text as *const _ as u64;
        let mut size = 0u64;
        while get(ptr + size) != 0 {
            size = size + 1;
        }
        $s.eq(Span { p: ptr, n: size })
    }};
}
fn identifier(s: Span, limit: u64) -> bool {
    if s.n == 0 || s.n > limit {
        return false;
    }
    let mut i = 0u64;
    while i < s.n {
        let c = fold(get(s.p + i));
        if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95 || c == 45) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn string(p: u64, max: u64) -> Span {
    let mut n = 0u64;
    while n <= max && get(p + n) != 0 {
        n = n + 1;
    }
    Span { p, n }
}
fn label(p: u64, optional: bool) -> bool {
    let s = string(p, 32);
    if s.n > 32 || (s.n == 0 && !optional) {
        return false;
    }
    let mut i = 0u64;
    while i < s.n {
        let ch = crate::utf8::decode(p + i, s.n - i);
        if !crate::utf8::printable(ch.code) || (ch.len == 1 && get(p + i) >= 128) {
            return false;
        }
        i = i + ch.len;
    }
    true
}
fn valid(b: u64) -> bool {
    if !label(b + ls::TITLE, false) {
        return false;
    }
    if val(b + ls::KIND) == ls::RICH {
        return windows::valid_panel(b);
    }
    if val(b + ls::KIND) == ls::APP {
        let count = val(b + ls::COUNT);
        let text = val(b + ls::TYPE) == ls::TEXT;
        if count == 0
            || count > 3
            || val(b + ls::ROLLOVER) > 1
            || val(b + ls::VALUE) > 999999
            || (!text && val(b + ls::TYPE) != ls::INT)
            || (text
                && (val(b + ls::VALUE) > count
                    || string(b + ls::DISPLAY, 24).n > 24
                    || !label(b + ls::DISPLAY, false)))
            || !label(b + ls::LABEL, false)
            || !label(b + ls::MESSAGE, true)
        {
            return false;
        }
        let mut i = 0u64;
        while i < count {
            let op = val(b + ls::BUTTON_OP + i * 8);
            if !label(b + ls::BUTTONS + i * ls::STRIDE, false)
                || op < ls::ADD
                || op > ls::SET
                || (text && op != ls::SET)
                || val(b + ls::OPERAND + i * 8) > 999999
            {
                return false;
            }
            i = i + 1;
        }
        return true;
    }
    if val(b + ls::KIND) != ls::AUTOMATION || val(b + ls::ROLLOVER) != 0 {
        return false;
    }
    let t = val(b + ls::TIME);
    let time_ok = match val(b + ls::TIMER) {
        ls::ONCE => t >= 5 && t <= 365 * plan::DAY,
        ls::EVERY => t >= 60 && t <= 365 * plan::DAY,
        ls::DAILY | ls::WEEKDAYS => t < plan::DAY && div(t, 60) * 60 == t,
        _ => false,
    };
    let target = string(b + ls::TARGET, 48);
    time_ok
        && match val(b + ls::ACTION) {
            ls::REMIND => target.n > 0 && target.n <= 48 && target.printable(),
            ls::REVIEW | ls::HANDOFF => identifier(target, 15),
            _ => false,
        }
}
fn diagnostic(out: &mut Text, code: u64, line: u64, column: u64) {
    let help = match code {
        ls::E_BLOCK => fly::LS_BLOCK,
        ls::E_SYNTAX => fly::LS_SYNTAX,
        ls::E_TYPE => fly::LS_TYPE,
        ls::E_NAME => fly::LS_IDENT,
        ls::E_VALUE => fly::LS_VALUE,
        ls::E_REF => fly::LS_REF,
        ls::E_BUTTON => fly::LS_BUTTON,
        ls::E_TIME => fly::LS_TIME,
        ls::E_ACTION => fly::LS_ACTION,
        ls::E_RANGE => fly::LS_RANGE,
        ls::E_ORDER => fly::LS_ORDER,
        ls::E_LABEL => fly::LS_LABEL,
        ls::E_SIZE => fly::LS_SIZE,
        ls::E_FORM => fly::LS_FORM,
        ls::E_FULL => fly::LS_FULL,
        ls::E_ROW => fly::LS_ROW,
        _ => {
            out.msg(fly::LS_STOPPED);
            return;
        }
    };
    out.push(76);
    plan::digits(out, code);
    if line > 0 && line <= 4097 && column <= 4097 {
        out.space();
        out.msg(fly::LS_LINE);
        out.space();
        out.number(line);
        if column > 0 {
            out.push(58);
            out.number(column);
        }
    }
    out.line();
    out.msg(help);
}

#[path = "script_design.rs"]
mod design;
#[path = "script_windows.rs"]
mod windows;
pub use self::windows::{script_action, script_file, script_reload};

const COUNTER: u64 = 1;
const REMINDER: u64 = 2;
const REVIEW: u64 = 3;
const HANDOFF: u64 = 4;
const STATUS_APP: u64 = 5;
const DESIGN: u64 = 6;
const EXTERNAL: u64 = 7;
const LIST: u64 = 8;
const FORM: u64 = 9;
const FIELD: u64 = 10;
const DETACH: u64 = 11;
fn template(kind: Span) -> u64 {
    if word!(kind, b"counter\0") {
        COUNTER
    } else if word!(kind, b"reminder\0") {
        REMINDER
    } else if word!(kind, b"review\0") {
        REVIEW
    } else if word!(kind, b"handoff\0") {
        HANDOFF
    } else if word!(kind, b"status\0") {
        STATUS_APP
    } else if word!(kind, b"list\0") {
        LIST
    } else if word!(kind, b"form\0") {
        FORM
    } else {
        0
    }
}

// Template parameters are data, restricted to identifiers, integers and
// the optional database selection for window templates.
// Validate the actual generated source in EL0 before publishing any file.
fn generate(text: &mut Text, name: Span, kind: u64, arg: Span) -> bool {
    add!(text, b"# \0");
    text.bytes(name.p, name.n);
    add!(text, b"\n\n\x60\x60\x60lumascript\n\0");
    if kind == LIST || kind == FORM || kind == FIELD {
        let db = word!(arg, b"db\0");
        if arg.n != 0 && !db {
            return false;
        }
        add!(text, b"window \"\0");
        text.bytes(name.p, name.n);
        add!(text, b"\"\n\0");
        if db {
            add!(text, b"database local\n\0");
        }
        windows::controls(text, kind, 0);
    } else if kind == STATUS_APP {
        if arg.n != 0 {
            return false;
        }
        add!(text, b"app \"\0");
        text.bytes(name.p, name.n);
        add!(text, b"\"\nstate mode: Text = \"\0");
        text.msg(fly::LS_FREE);
        add!(text, b"\"\nshow \"\0");
        text.msg(fly::LS_STATUS);
        add!(text, b"\" mode\nwhen mode == \"\0");
        text.msg(fly::LS_BUSY);
        add!(text, b"\" \"\0");
        text.msg(fly::LS_FOCUS);
        add!(text, b"\"\nbutton \"\0");
        text.msg(fly::LS_BUSY);
        add!(text, b"\" set mode \"\0");
        text.msg(fly::LS_BUSY);
        add!(text, b"\"\nbutton \"\0");
        text.msg(fly::LS_FREE);
        add!(text, b"\" set mode \"\0");
        text.msg(fly::LS_FREE);
        text.push(34);
    } else if kind == COUNTER {
        let step = if arg.n == 0 { 1u64 } else { arg.number() };
        if step == 0 || step > 999 {
            return false;
        }
        add!(text, b"app \"\0");
        text.bytes(name.p, name.n);
        add!(text, b"\"\nstate n: Int = 0\nshow \"\0");
        text.msg(fly::LS_COUNT);
        add!(text, b"\" n\nwhen n >= \0");
        text.number(10 * step);
        add!(text, b" \"\0");
        text.msg(fly::LS_REACHED);
        add!(text, b"\"\nbutton \"+\0");
        text.number(step);
        add!(text, b"\" add n \0");
        text.number(step);
        add!(text, b"\nbutton \"-\0");
        text.number(step);
        add!(text, b"\" sub n \0");
        text.number(step);
        add!(text, b"\nbutton \"\0");
        text.msg(fly::LS_RESET);
        add!(text, b"\" set n 0\0");
    } else {
        add!(text, b"automation \"\0");
        text.bytes(name.p, name.n);
        add!(text, b"\"\n\0");
        if kind == REMINDER {
            let mins = if arg.n == 0 { 25u64 } else { arg.number() };
            if mins == 0 || mins > 1440 {
                return false;
            }
            add!(text, b"every \0");
            text.number(mins);
            add!(text, b"m\nremind \"\0");
            text.bytes(name.p, name.n);
            text.push(34);
        } else {
            if !identifier(arg, 15) {
                return false;
            }
            if kind == REVIEW {
                add!(text, b"weekdays 09:00\nreview \0");
            } else if kind == HANDOFF {
                add!(text, b"weekdays 16:00\nhandoff \0");
            } else {
                return false;
            }
            text.bytes(arg.p, arg.n);
        }
    }
    add!(text, b"\n\x60\x60\x60\n\0");
    text.n < 256
}

fn describe(out: &mut Text, b: u64) {
    out.label(b + ls::TITLE);
    if state::database(b) {
        add!(out, b"  [LumaDB]\0");
    }
    out.line();
    if val(b + ls::KIND) == ls::RICH {
        windows::describe_panel(out, b);
        return;
    }
    if val(b + ls::KIND) == ls::APP {
        out.label(b + ls::LABEL);
        out.space();
        out.space();
        if val(b + ls::TYPE) == ls::TEXT {
            out.label(b + ls::DISPLAY);
        } else {
            out.number(val(b + ls::VALUE));
        }
        if get(b + ls::MESSAGE) != 0 {
            out.line();
            out.label(b + ls::MESSAGE);
        }
        let mut i = 0u64;
        while i < val(b + ls::COUNT) {
            out.line();
            out.number(i + 1);
            out.space();
            out.label(b + ls::BUTTONS + i * ls::STRIDE);
            i = i + 1;
        }
        if out.n < 219 {
            add!(out, b"\nfly script press \0");
            out.label(b + ls::NAME);
            add!(out, b" 1\0");
        }
        return;
    }
    out.msg(fly::FLOW_PREVIEW);
    out.line();
    let time = val(b + ls::TIME);
    let timer = val(b + ls::TIMER);
    if timer == ls::ONCE || timer == ls::EVERY {
        out.msg(if timer == ls::ONCE {
            fly::VERB_IN
        } else {
            fly::REPEAT
        });
        out.space();
        if time >= 60 && div(time, 60) * 60 != time {
            out.number(time);
            out.push(115);
        } else {
            plan::duration(out, time);
        }
    } else {
        out.msg(if timer == ls::DAILY {
            fly::DAILY
        } else {
            fly::WEEKDAYS
        });
        out.space();
        let hours = div(time, 3600);
        plan::digits(out, hours);
        out.push(58);
        plan::digits(out, div(time - hours * 3600, 60));
    }
    out.line();
    out.msg(match val(b + ls::ACTION) {
        ls::REVIEW => fly::LS_REVIEW,
        ls::HANDOFF => fly::LS_HANDOFF,
        _ => fly::LS_REMIND,
    });
    out.space();
    out.label(b + ls::TARGET);
    add!(out, b"\nfly script start \0");
    out.label(b + ls::NAME);
}

fn current(id: u64, kind: u64) -> bool {
    id != 0
        && val(FILE) == id
        && val(SESSION + ls::KIND) == kind
        && val(LIFE) == fs::generation(id)
        && val(REV) == fs::revision(id)
}
fn same_preview(b: u64, root: u64) -> bool {
    if val(ROOT) != root || (root != 0 && val(ROOT_LIFE) != fs::generation(root)) {
        return false;
    }
    let mut i = 0u64;
    while i < ls::BYTES {
        if get(b + i) != get(SESSION + i) {
            return false;
        }
        i = i + 1;
    }
    true
}

const NEW: u64 = 1;
const RUN: u64 = 2;
const CHECK: u64 = 3;
const EDIT: u64 = 4;
const PRESS: u64 = 5;
const START: u64 = 6;
const RESET: u64 = 7;
const INPUT: u64 = 8;
const REMOVE: u64 = 9;
const EXTEND: u64 = 10;
const APPLY: u64 = 11;
const ROWS: u64 = 12;
struct Request {
    op: u64,
    name: Span,
    template: u64,
    arg: Span,
    press: u64,
    gui: bool,
}
impl Request {
    fn execute(&self, out: &mut Text, proc: &mut Program, frames: &mut Frames, kernel: u64) -> u64 {
        let d = proc.page(0);
        let b = proc.page(1);
        let source = proc.page(2);
        let name = self.name;
        let size = name.n + 3;
        copy(PATH, name.p, name.n);
        copy(PATH + name.n, b".md" as *const _ as u64, 3);
        let mut id = find(0, PATH, size, SCRATCH);
        let op = self.op;
        let n: u64;
        if op == NEW {
            if id != 0 {
                out.msg(messages::NAME_TAKEN);
                return 0;
            }
            let mut text = Text { p: GENERATED, n: 0 };
            if self.template == DESIGN || self.template == EXTERNAL {
                if !design::create(self, frames, kernel, &mut text, out) {
                    return 0;
                }
            } else if !generate(&mut text, name, self.template, self.arg) {
                out.msg(fly::LS_HELP);
                return 0;
            }
            n = text.n;
            copy(source, GENERATED, n);
        } else {
            if id == 0 || fs::is_dir(id) {
                out.msg(messages::ENTRY_MISSING);
                return 0;
            }
            if fs::name(id, PATH, 15) != size {
                out.msg(messages::READ_ERROR);
                return 0;
            }
            if fs::size(id) > 4096 {
                diagnostic(out, ls::E_SIZE, 0, 0);
                return 0;
            }
            if op == EDIT {
                if !self.gui {
                    out.msg(messages::DESKTOP_REQUIRED);
                    return 0;
                }
                reset();
                out.bytes(name.p, name.n);
                add!(out, b".md\0");
                return ls::EDIT + id;
            }
            if (op == PRESS && !current(id, ls::APP))
                || (op == START && !current(id, ls::AUTOMATION))
            {
                out.msg(fly::LS_REOPEN);
                return 0;
            }
            n = fs::read_file(id, source, 4096);
            if n > 4096 || n != fs::size(id) {
                out.msg(messages::READ_ERROR);
                return 0;
            }
        }
        put64(d + EVENT, ls::EVALUATE);
        put64(d + LEN, n);
        put64(d + ls::PRESS, self.press);
        if self.press != 0 {
            put64(d + ls::CURRENT, val(SESSION + ls::VALUE));
        }
        let readable = if op == RUN || op == PRESS || op == RESET {
            state::prepare(id, source, n, d, op == RUN)
        } else {
            true
        };
        let status = proc.run();
        if status != ls::OK {
            diagnostic(out, status, val(d + ls::LINE), val(d + ls::COLUMN));
            return if op == PRESS && status == ls::E_RANGE {
                ls::RETRY
            } else {
                0
            };
        }
        if !valid(b) {
            out.msg(fly::LS_STOPPED);
            return 0;
        }
        if op != CHECK && state::database(b) && (!readable || !state::online()) {
            out.msg(messages::DB_DAMAGED);
            return 0;
        }
        if self.template == DETACH && val(b + ls::KIND) == ls::AUTOMATION {
            out.msg(fly::LS_LIMIT);
            return 0;
        }
        if (op == PRESS || op == RESET) && !state::commit(id, b, op == RESET) {
            state::save_error(out, b);
            return 0;
        }
        if op == CHECK {
            out.msg(fly::LS_VALID);
            out.space();
            out.bytes(PATH, size);
            return 0;
        }
        clear(b + ls::NAME, 16);
        copy(b + ls::NAME, PATH, name.n);
        let mut root = 0u64;
        let target = string(b + ls::TARGET, 48);
        if val(b + ls::KIND) == ls::AUTOMATION && val(b + ls::ACTION) != ls::REMIND {
            root = plan::script_project(target);
            if root == 0 {
                out.msg(fly::FLOW_PROJECT);
                return 0;
            }
        }
        if op == START {
            // Compare the entire presentation and require a fresh preview for
            // every installation. No source interpreter runs on the timer.
            if !same_preview(b, root) {
                out.msg(fly::LS_REOPEN);
                return 0;
            }
            reset();
            plan::install(
                out,
                val(b + ls::TIMER),
                val(b + ls::TIME),
                val(b + ls::ACTION),
                target,
                root,
            );
            return 0;
        }
        if op == NEW {
            id = fs::import_file(0, PATH, size, GENERATED, n);
            if id == 0 {
                out.msg(messages::CREATE_FAILED);
                return 0;
            }
            out.bytes(PATH, size);
            if self.template == EXTERNAL {
                add!(out, b"  GGUF\0");
            } else if self.template == DESIGN {
                add!(out, b"  LumaFLY LM\0");
            }
            out.line();
        }
        copy(SESSION, b, ls::BYTES);
        put64(FILE, id);
        put64(LIFE, fs::generation(id));
        put64(REV, fs::revision(id));
        put64(ROOT, root);
        put64(ROOT_LIFE, if root == 0 { 0 } else { fs::generation(root) });
        describe(out, b);
        if val(b + ls::KIND) == ls::RICH || self.template == DETACH {
            windows::stage(id, b);
            return ls::WINDOW;
        }
        ls::PRESENT
    }
}
// Discovery is explicit. Check each eligible document in a clean EL0
// process, retaining only names and kinds. Never change the current app,
// approve effects, or treat an ordinary Markdown read as a launch.
fn discover(frames: &mut Frames, kernel: u64, id: u64) -> u64 {
    let mut proc = Program::create(frames, kernel, PLANNER);
    let n = fs::read_file(id, proc.page(2), 4096);
    let mut kind = 0u64;
    if n > 0 && n <= 4096 && n == fs::size(id) {
        let d = proc.page(0);
        put64(d + EVENT, ls::EVALUATE);
        put64(d + LEN, n);
        if proc.run() == ls::OK && valid(proc.page(1)) {
            kind = val(proc.page(1) + ls::KIND);
        }
    }
    proc.destroy(frames);
    kind
}
fn list(frames: &mut Frames, kernel: u64, out: &mut Text, page: u64) {
    clear(LIBRARY, ls::ITEMS + ls::MAX_ITEMS * ls::ITEM_SIZE);
    let before = frames.free;
    let entries = fs::count(0);
    let mut i = 0u64;
    let mut count = 0u64;
    while i < entries && count < ls::MAX_ITEMS {
        let id = fs::item(0, i);
        i = i + 1;
        if fs::is_dir(id) || fs::size(id) > 4096 {
            continue;
        }
        let n = fs::name(id, PATH, 15);
        if n <= 3
            || !same(PATH + n - 3, b".md" as *const _ as u64, 3)
            || !identifier(Span { p: PATH, n: n - 3 }, 12)
        {
            continue;
        }
        let kind = discover(frames, kernel, id);
        if kind == 0 {
            continue;
        }
        let p = LIBRARY + ls::ITEMS + count * ls::ITEM_SIZE;
        copy(p, PATH, n - 3);
        put64(p + 16, kind);
        count = count + 1;
    }
    crate::ensure(before == frames.free, 0xc04);
    put64(LIBRARY + ls::COUNT, count);
    add!(out, b"LumaScript  \0");
    out.number(count);
    let pages = div(count + 5, 6);
    let visible = if page > 0 && page <= pages { page } else { 1 };
    let mut j = (visible - 1) * 6;
    while j < count && j < visible * 6 {
        let p = LIBRARY + ls::ITEMS + j * ls::ITEM_SIZE;
        out.line();
        if val(p + 16) != ls::AUTOMATION {
            add!(out, b"app  \0");
        } else {
            add!(out, b"automation  \0");
        }
        out.label(p);
        add!(out, b".md\0");
        j = j + 1;
    }
    if visible < pages {
        add!(out, b"\nfly script list \0");
        out.number(visible + 1);
    } else if count == 0 {
        add!(out, b"\nfly script new Demo counter\0");
    }
}

pub(super) fn command(
    frames: &mut Frames,
    kernel: u64,
    out: &mut Text,
    input: Span,
    result: &mut Answer,
    gui: bool,
) -> bool {
    let mut args: Span;
    let mut template_id = 0u64;
    let mut op = NEW;
    if word!(input.word(), b"script\0") {
        args = input.rest();
        let cmd = args.word();
        op = if word!(cmd, b"new\0") {
            NEW
        } else if word!(cmd, b"make\0") || word!(cmd, b"gguf\0") {
            template_id = if word!(cmd, b"make\0") {
                DESIGN
            } else {
                EXTERNAL
            };
            NEW
        } else if word!(cmd, b"reset\0") {
            RESET
        } else if word!(cmd, b"run\0") {
            RUN
        } else if word!(cmd, b"open\0") {
            template_id = DETACH;
            RUN
        } else if word!(cmd, b"input\0") {
            INPUT
        } else if word!(cmd, b"remove\0") {
            REMOVE
        } else if word!(cmd, b"rows\0") {
            ROWS
        } else if word!(cmd, b"extend\0") {
            EXTEND
        } else if word!(cmd, b"apply\0") {
            APPLY
        } else if word!(cmd, b"check\0") {
            CHECK
        } else if word!(cmd, b"edit\0") {
            EDIT
        } else if word!(cmd, b"press\0") {
            PRESS
        } else if word!(cmd, b"start\0") {
            START
        } else {
            0
        };
        args = args.rest();
    } else if input.begins(fly::VERB_BUILD_SCRIPT) {
        template_id = DESIGN;
        args = input.after(fly::VERB_BUILD_SCRIPT.len());
    } else if input.begins(fly::VERB_STATUS_APP) {
        template_id = STATUS_APP;
        args = input.after(fly::VERB_STATUS_APP.len());
    } else if input.begins(fly::VERB_COUNTER_APP) {
        template_id = COUNTER;
        args = input.after(fly::VERB_COUNTER_APP.len());
    } else if input.begins(fly::VERB_TIMER_APP) {
        template_id = REMINDER;
        args = input.after(fly::VERB_TIMER_APP.len());
    } else {
        return false;
    }
    result.kind = ls::RESULT;
    // Files and source validation use LumaFS. Only the scheduler
    // needs the assistant page. App state checks its own backend.
    if !fs::encrypted() {
        out.msg(fly::LOCKED);
        return true;
    }
    if op == START && !available() {
        out.msg(fly::MEMORY_UNAVAILABLE);
        return true;
    }
    if op == 0 {
        if word!(input.rest().word(), b"list\0") && (args.n == 0 || args.number() > 0) {
            list(frames, kernel, out, args.number());
            result.target = ls::LIBRARY;
            return true;
        }
        out.msg(fly::LS_HELP);
        if input.rest().n == 0 && gui {
            result.target = ls::STUDIO;
        }
        return true;
    }
    let mut name = args.word();
    if name.n > 3 && same(name.p + name.n - 3, b".md" as *const _ as u64, 3) {
        name.n = name.n - 3;
    }
    if !identifier(name, 12) {
        out.msg(fly::LS_NAME);
        return true;
    }
    args = args.rest();
    if op == NEW && template_id == 0 {
        template_id = template(args.word());
        args = args.rest();
    }
    let before = frames.free;
    if op >= INPUT || (op == PRESS && val(SESSION + ls::KIND) == ls::RICH) {
        result.target = windows::command(frames, kernel, out, name, op, args);
        crate::ensure(before == frames.free, 0xc05);
        return true;
    }
    let mut press = 0u64;
    if op == PRESS {
        press = args.number();
        if args.n != 1 || press < 1 || press > 3 {
            out.msg(fly::LS_BUTTON);
            return true;
        }
    } else if op != NEW && args.n != 0 {
        out.msg(fly::LS_HELP);
        return true;
    }
    let req = Request {
        op,
        name,
        template: template_id,
        arg: args,
        press,
        gui,
    };
    let mut proc = Program::create(frames, kernel, PLANNER);
    result.target = req.execute(out, &mut proc, frames, kernel);
    proc.destroy(frames);
    clear(GENERATED, 256);
    crate::ensure(before == frames.free, 0xc03);
    true
}
