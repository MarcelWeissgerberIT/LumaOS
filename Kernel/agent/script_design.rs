//! From a natural-language request to a bounded, typed Markdown document.
//! The decoder proposes the program structure. Only explicit user data
//! can supply numbers, state labels, reminder text or a project identity.
use super::*;
use crate::text::wire;

const PROMPT: u64 = SESSION + 2304;
const REPLY: u64 = PROMPT + 256;
const CAPTION: u64 = REPLY + 256;
const UP: u64 = 1;
const DOWN: u64 = 2;
const SWITCH: u64 = 3;
const ALERT: u64 = 4;
const REPORT: u64 = 5;
const SHARE: u64 = 6;
const EXTRA_COUNTER: u64 = 11;
const EMPTY: Span = Span { p: 0, n: 0 };

fn proposal(frames: &mut Frames, kernel: u64, input: Span, external: bool) -> u64 {
    let mut prompt = Text { p: PROMPT, n: 0 };
    prompt.bytes(input.p, input.n);
    if external {
        add!(prompt, wire::SCRIPT_SUFFIX);
    }
    let n = language::script(frames, kernel, PROMPT, prompt.n, REPLY, external);
    let response = Span { p: REPLY, n };
    let kind = if external {
        if n == 1 && get(REPLY) >= 49 && get(REPLY) <= 54 {
            get(REPLY) - 48
        } else {
            0
        }
    } else if word!(response, b"app int add\0") {
        UP
    } else if word!(response, b"app int sub\0") {
        DOWN
    } else if word!(response, b"app text set\0") {
        SWITCH
    } else if word!(response, b"automation remind\0") {
        ALERT
    } else if word!(response, b"automation review\0") {
        REPORT
    } else if word!(response, b"automation handoff\0") {
        SHARE
    } else if word!(response, b"window list\0") {
        LIST
    } else if word!(response, b"window form\0") {
        FORM
    } else if word!(response, b"window field\0") {
        FIELD
    } else if word!(response, b"window counter\0") {
        EXTRA_COUNTER
    } else {
        0
    };
    clear(PROMPT, 512);
    kind
}

fn one_of(s: Span, p: u64) -> bool {
    if s.n == 0 {
        return false;
    }
    let mut i = 0u64;
    loop {
        let start = i;
        while get(p + i) != 0 && get(p + i) != 124 {
            i = i + 1;
        }
        if i - start == s.n && same(s.p, p + start, s.n) {
            return true;
        }
        if get(p + i) == 0 {
            return false;
        }
        i = i + 1;
    }
}
macro_rules! in_set {
    ($s:expr, $set:expr) => {
        one_of($s, $set as *const _ as u64)
    };
}
fn digit(c: u64) -> bool {
    c >= 48 && c <= 57
}
fn separator(c: u64) -> bool {
    c == 32 || c == 44 || c == 46 || c == 33 || c == 63
}
fn next(s: &mut Span) -> Span {
    while s.n > 0 && separator(get(s.p)) {
        *s = s.after(1);
    }
    let mut n = 0u64;
    while n < s.n && !separator(get(s.p + n)) {
        n = n + 1;
    }
    let token = Span { p: s.p, n };
    *s = s.after(n);
    token
}
fn clean(mut input: Span) -> bool {
    let mut letters = 0u64;
    let mut quotes = 0u64;
    let mut i = 0u64;
    while i < input.n {
        let c = fold(get(input.p + i));
        if c >= 97 && c <= 122 {
            letters = letters + 1;
        } else if c == 34 {
            quotes = quotes + 1;
        } else if !digit(c) && !separator(c) && c != 45 && c != 95 && c != 58 && c != 43 && c != 39
        {
            return false;
        }
        if (c == 44 || c == 46)
            && i > 0
            && i + 1 < input.n
            && digit(get(input.p + i - 1))
            && digit(get(input.p + i + 1))
        {
            return false;
        }
        i = i + 1;
    }
    if letters < 3 || quotes > 4 || quotes & 1 != 0 {
        return false;
    }
    while input.n != 0 {
        let w = next(&mut input);
        if in_set!(w, wire::SCRIPT_REFUSE) || word!(w, b"don't\0") {
            return false;
        }
    }
    true
}

fn quote(s: &mut Span) -> Span {
    let mut i = 0u64;
    while i < s.n && get(s.p + i) != 34 {
        i = i + 1;
    }
    if i == s.n {
        return EMPTY;
    }
    *s = s.after(i + 1);
    let mut n = 0u64;
    while n < s.n && get(s.p + n) != 34 {
        n = n + 1;
    }
    let value = Span { p: s.p, n };
    *s = s.after(n + 1);
    value
}
fn literal(t: &mut Text, s: Span) {
    t.push(34);
    t.bytes(s.p, s.n);
    t.push(34);
}
fn header(t: &mut Text, name: Span, app: bool) {
    add!(t, b"# \0");
    t.bytes(name.p, name.n);
    add!(t, b"\n\n\x60\x60\x60lumascript\n\0");
    if app {
        add!(t, b"app \0");
    } else {
        add!(t, b"automation \0");
    }
    literal(t, name);
    t.line();
}

// Resolve numeric literals independently of the model vocabulary. A second
// unqualified number is ambiguous, not an implicit change of step or goal.
fn counter(t: &mut Text, mut s: Span, down: bool) -> bool {
    let mut goal = 0u64;
    let mut step = 0u64;
    let mut label = EMPTY;
    let mut prev = EMPTY;
    let mut before = EMPTY;
    let mut daily = false;
    while s.n > 0 {
        let w = next(&mut s);
        if w.n == 0 {
            break;
        }
        if in_set!(w, wire::SCRIPT_ROLLOVER)
            || (in_set!(w, wire::SCRIPT_EACH_DAY)
                && (in_set!(prev, wire::SCRIPT_PER) || in_set!(prev, wire::SCRIPT_REPEAT)))
        {
            daily = true;
        }
        let first = get(w.p);
        if digit(first) || first == 43 || first == 45 {
            let value = if first == 43 {
                w.after(1).number()
            } else {
                w.number()
            };
            if value == 0 {
                return false;
            }
            let mut tail = s;
            let unit = next(&mut tail);
            let per = next(&mut tail);
            let by = in_set!(prev, wire::SCRIPT_STEP)
                || (in_set!(prev, wire::SCRIPT_OF) && in_set!(before, wire::SCRIPT_STEP));
            if first == 43
                || by
                || (in_set!(unit, wire::SCRIPT_PER) && !in_set!(per, wire::SCRIPT_DAILY))
                || (in_set!(per, wire::SCRIPT_PER) && !in_set!(next(&mut tail), wire::SCRIPT_DAILY))
            {
                if step != 0 {
                    return false;
                }
                step = value;
            } else {
                if goal != 0 {
                    return false;
                }
                goal = value;
                if unit.n > 0
                    && unit.n <= 20
                    && identifier(unit, 20)
                    && !in_set!(unit, wire::SCRIPT_STOP)
                {
                    label = unit;
                }
            }
        }
        before = prev;
        prev = w;
    }
    if step == 0 {
        step = 1;
    }
    if down && (goal == 0 || div(goal, step) * step != goal) {
        return false;
    }
    let initial = if down { goal } else { 0 };
    add!(t, b"state n: Int = \0");
    t.number(initial);
    if daily {
        add!(t, b"\nreset daily\0");
    }
    add!(t, b"\nshow \"\0");
    if down {
        t.msg(fly::LS_LEFT);
    } else if label.n != 0 {
        t.bytes(label.p, label.n);
    } else {
        t.msg(fly::LS_COUNT);
    }
    if goal > 0 && !down {
        add!(t, b" / \0");
        t.number(goal);
    }
    add!(t, b"\" n\n\0");
    if goal > 0 {
        if down {
            add!(t, b"when n <= 0\0");
        } else {
            add!(t, b"when n >= \0");
            t.number(goal);
        }
        add!(t, b" \"\0");
        t.msg(fly::LS_REACHED);
        add!(t, b"\"\n\0");
    }
    let mut i = 0u64;
    while i < 2 {
        let minus = if down { i == 0 } else { i == 1 };
        add!(t, b"button \"\0");
        t.push(if minus { 45 } else { 43 });
        t.number(step);
        if minus {
            add!(t, b"\" sub n \0");
        } else {
            add!(t, b"\" add n \0");
        }
        t.number(step);
        t.line();
        i = i + 1;
    }
    true
}

fn status(t: &mut Text, input: Span) -> bool {
    let mut s = input;
    let mut a = quote(&mut s);
    let mut b = quote(&mut s);
    if a.n == 0
        && !input.contains(Span {
            p: b"\"" as *const _ as u64,
            n: 1,
        })
    {
        s = input;
        while s.n > 0 && !in_set!(next(&mut s), wire::SCRIPT_BETWEEN) {}
        if s.n == 0 {
            a = Span {
                p: fly::LS_FREE.addr(),
                n: fly::LS_FREE.len(),
            };
            b = Span {
                p: fly::LS_BUSY.addr(),
                n: fly::LS_BUSY.len(),
            };
        } else {
            a = next(&mut s);
            if !in_set!(next(&mut s), wire::SCRIPT_AND) {
                return false;
            }
            b = next(&mut s);
        }
    }
    if a.n == 0 || b.n == 0 || a.n > 24 || b.n > 24 || a.eq(b) {
        return false;
    }
    // Keep even two 24-byte labels and the longest filename within the
    // 256-byte generator buffer, including the repeated button values.
    add!(t, b"state s: Text = \0");
    literal(t, a);
    add!(t, b"\nshow \"\0");
    t.msg(fly::LS_STATUS);
    add!(t, b"\" s\0");
    let mut i = 0u64;
    while i < 2 {
        let v = if i == 0 { b } else { a };
        add!(t, b"\nbutton \0");
        literal(t, v);
        add!(t, b" set s \0");
        literal(t, v);
        i = i + 1;
    }
    true
}

fn scale(token: Span) -> u64 {
    if in_set!(token, wire::SCRIPT_SECONDS) {
        115
    } else if in_set!(token, wire::SCRIPT_MINUTES) {
        109
    } else if in_set!(token, wire::SCRIPT_HOURS) {
        104
    } else if in_set!(token, wire::SCRIPT_DAYS) {
        100
    } else if in_set!(token, wire::SCRIPT_WEEKS) {
        119
    } else {
        0
    }
}
fn timer(t: &mut Text, mut s: Span) -> bool {
    let mut day = 0u64;
    let mut clock = EMPTY;
    let mut amount = 0u64;
    let mut unit = 0u64;
    let mut repeat = false;
    let mut once = false;
    while s.n != 0 {
        // A quoted caption is literal data. It cannot provide the timer.
        if get(s.p) == 34 {
            if quote(&mut s).n == 0 {
                return false;
            }
            continue;
        }
        let w = next(&mut s);
        if w.n == 0 {
            break;
        }
        if in_set!(w, wire::SCRIPT_WEEK) {
            if day == ls::DAILY {
                return false;
            }
            day = ls::WEEKDAYS;
        } else if in_set!(w, wire::SCRIPT_ROLLOVER) || (repeat && in_set!(w, wire::SCRIPT_EACH_DAY))
        {
            if day == ls::WEEKDAYS {
                return false;
            }
            day = ls::DAILY;
        } else if in_set!(w, wire::SCRIPT_REPEAT) {
            repeat = true;
        } else if in_set!(w, wire::SCRIPT_IN) {
            once = true;
        } else if digit(get(w.p)) {
            if amount != 0 || clock.n != 0 {
                return false;
            }
            if w.n == 5 && get(w.p + 2) == 58 {
                clock = w;
            } else {
                let mut i = 0u64;
                while i < w.n && digit(get(w.p + i)) {
                    i = i + 1;
                }
                amount = Span { p: w.p, n: i }.number();
                unit = scale(if i < w.n { w.after(i) } else { next(&mut s) });
                if amount == 0 || unit == 0 {
                    return false;
                }
            }
        }
    }
    if clock.n > 0 && day != 0 && !once {
        if day == ls::DAILY {
            add!(t, b"daily \0");
        } else {
            add!(t, b"weekdays \0");
        }
        t.bytes(clock.p, clock.n);
    } else if amount > 0 && day == 0 && (once && !repeat || !once && repeat) {
        if repeat {
            add!(t, b"every \0");
        } else {
            add!(t, b"in \0");
        }
        t.number(amount);
        t.push(unit);
    } else {
        return false;
    }
    t.line();
    true
}

fn reminder(t: &mut Text, mut s: Span) -> bool {
    let quoted = quote(&mut s);
    let mut label = Text { p: CAPTION, n: 0 };
    if quoted.n > 0 {
        if quote(&mut s).n > 0 {
            return false;
        }
        label.bytes(quoted.p, quoted.n);
    } else {
        while s.n > 0 {
            let w = next(&mut s);
            if w.n == 0 {
                break;
            }
            let mut tail = s;
            let following = next(&mut tail);
            if digit(get(w.p))
                || scale(w) != 0
                || (in_set!(w, wire::SCRIPT_IGNORE) && following.n > 0 && digit(get(following.p)))
                || (label.n == 0 && in_set!(w, wire::SCRIPT_IGNORE))
                || in_set!(w, wire::SCRIPT_WEEK)
                || in_set!(w, wire::SCRIPT_DAILY)
                || in_set!(w, wire::SCRIPT_IN)
                || in_set!(w, wire::SCRIPT_REPEAT)
            {
                continue;
            }
            if label.n > 0 {
                label.space();
            }
            label.bytes(w.p, w.n);
        }
    }
    if label.n == 0 || label.n > 48 {
        return false;
    }
    add!(t, b"remind \0");
    literal(
        t,
        Span {
            p: label.p,
            n: label.n,
        },
    );
    true
}

fn project(t: &mut Text, mut s: Span, handoff: bool) -> bool {
    let mut name = EMPTY;
    while s.n > 0 {
        if get(s.p) == 34 {
            return false;
        }
        let token = next(&mut s);
        if in_set!(token, wire::SCRIPT_PROJECT) {
            let candidate = next(&mut s);
            if name.n != 0 || !identifier(candidate, 15) {
                return false;
            }
            name = candidate;
        } else if in_set!(token, wire::SCRIPT_FOR) {
            let mut rest = s;
            let candidate = next(&mut rest);
            if !in_set!(candidate, wire::SCRIPT_PROJECT)
                && identifier(candidate, 15)
                && plan::script_project(candidate) != 0
            {
                if name.n != 0 {
                    return false;
                }
                name = candidate;
            }
        }
    }
    if name.n == 0 {
        return false;
    }
    if handoff {
        add!(t, b"handoff \0");
    } else {
        add!(t, b"review \0");
    }
    t.bytes(name.p, name.n);
    true
}

pub(super) fn extension(frames: &mut Frames, kernel: u64, input: Span) -> u64 {
    if !clean(input) {
        return 0;
    }
    match proposal(frames, kernel, input, false) {
        LIST => LIST,
        FORM => FORM,
        FIELD => FIELD,
        EXTRA_COUNTER | UP => COUNTER,
        _ => 0,
    }
}
pub(super) fn create(
    req: &Request,
    frames: &mut Frames,
    kernel: u64,
    t: &mut Text,
    out: &mut Text,
) -> bool {
    let external = req.template == EXTERNAL;
    if external && program::gguf() == 0 {
        out.msg(fly::LS_NO_GGUF);
        return false;
    }
    let s = req.arg;
    if !clean(s) {
        out.msg(fly::LS_UNCLEAR);
        return false;
    }
    let plan = proposal(frames, kernel, s, external);
    let kind = if plan == EXTRA_COUNTER { UP } else { plan };
    // A schedule must never silently become a counter on a bad prediction.
    // The branch itself is always selected by inference.
    if (kind >= UP && kind <= SWITCH) || (kind >= LIST && kind <= FIELD) {
        let mut probe = Text { p: CAPTION, n: 0 };
        let timed = timer(&mut probe, s);
        clear(CAPTION, 256);
        if timed {
            out.msg(fly::LS_UNCLEAR);
            return false;
        }
    }
    if kind == LIST || kind == FORM || kind == FIELD {
        if !generate(t, req.name, kind, EMPTY) {
            out.msg(fly::LS_SIZE);
            return false;
        }
        return true;
    }
    header(t, req.name, kind <= SWITCH);
    if kind == UP || kind == DOWN {
        if !counter(t, s, kind == DOWN) {
            out.msg(fly::LS_AI_VALUE);
            return false;
        }
    } else if kind == SWITCH {
        if !status(t, s) {
            out.msg(fly::LS_AI_STATUS);
            return false;
        }
    } else if kind >= ALERT && kind <= SHARE {
        if !timer(t, s) {
            out.msg(fly::LS_AI_TIME);
            return false;
        }
        if kind == ALERT {
            let ok = reminder(t, s);
            clear(CAPTION, 256);
            if !ok {
                out.msg(fly::LS_LABEL);
                return false;
            }
        } else if !project(t, s, kind == SHARE) {
            out.msg(fly::LS_AI_PROJECT);
            return false;
        }
    } else {
        out.msg(fly::LS_UNCLEAR);
        return false;
    }
    add!(t, b"\n\x60\x60\x60\n\0");
    if t.n >= 256 {
        out.msg(fly::LS_SIZE);
        return false;
    }
    true
}
