//! Only typed controls can be appended. The original source stays intact.
use super::*;

// Personal scripts can already use any of our suggested names or labels.
// Select a free suffix independently for names, captions and buttons.
const NAME: u64 = 1;
const CAPTION: u64 = 2;
const KEY: u64 = 3;
fn unique(t: &mut Text, from: u64, group: u64, start: u64) {
    if start == 0 {
        return;
    }
    let app = val(DESC + ls::KIND) == ls::APP;
    let count = if group == KEY {
        val(DESC + ls::COUNT)
    } else {
        start
    };
    let base = t.n;
    let mut suffix = 2u64;
    loop {
        let candidate = Span {
            p: t.p + from,
            n: t.n - from,
        };
        let mut i = 0u64;
        while i < count {
            let at = if group == KEY {
                if app {
                    DESC + ls::BUTTONS + i * ls::STRIDE
                } else {
                    DESC + ls::KEYS + i * ls::KEY_SIZE + ls::KEY_LABEL
                }
            } else if app {
                DESC + if group == NAME { ls::NAME } else { ls::LABEL }
            } else {
                variable(DESC, i)
                    + if group == NAME {
                        ls::VAR_NAME
                    } else {
                        ls::VAR_LABEL
                    }
            };
            if candidate.eq(string(at, if group == NAME { 12 } else { 32 })) {
                break;
            }
            i = i + 1;
        }
        if i == count || suffix > count + 1 {
            return;
        }
        t.n = base;
        if group != NAME {
            t.space();
        }
        t.number(suffix);
        suffix = suffix + 1;
    }
}

fn caption(t: &mut Text, word: Entry, group: u64, start: u64) {
    let from = t.n;
    t.msg(word);
    unique(t, from, group, start);
}

pub(super) fn controls(t: &mut Text, kind: u64, start: u64) {
    add!(t, b"state \0");
    let from = t.n;
    if kind == COUNTER {
        add!(t, b"count\0");
        unique(t, from, NAME, start);
        let len = t.n - from;
        add!(t, b": Int = 0\nshow \"\0");
        caption(t, fly::LS_COUNT, CAPTION, start);
        add!(t, b"\" \0");
        t.bytes(t.p + from, len);
        add!(t, b"\nbutton \"\0");
        let button = t.n;
        add!(t, b"+1 \0");
        t.msg(fly::LS_COUNT);
        unique(t, button, KEY, start);
        add!(t, b"\" add \0");
        t.bytes(t.p + from, len);
        add!(t, b" 1\0");
        return;
    }
    if kind == FORM {
        add!(t, b"person\0");
        unique(t, from, NAME, start);
        let len = t.n - from;
        add!(t, b": Text = \"\"\nfield \"\0");
        caption(t, fly::LS_PERSON, CAPTION, start);
        add!(t, b"\" \0");
        t.bytes(t.p + from, len);
        add!(t, b"\nstate \0");
    }
    let entry = t.n;
    add!(t, b"entry\0");
    unique(t, entry, NAME, start);
    let len = t.n - entry;
    add!(t, b": Text = \"\"\nfield \"\0");
    caption(
        t,
        if kind == LIST {
            fly::LS_ENTRY
        } else {
            fly::LS_NOTE
        },
        CAPTION,
        start,
    );
    add!(t, b"\" \0");
    t.bytes(t.p + entry, len);
    if kind == LIST {
        add!(t, b"\nstate \0");
        let list = t.n;
        add!(t, b"items\0");
        unique(t, list, NAME, start);
        let size = t.n - list;
        add!(t, b": List = []\nlist \"\0");
        caption(t, fly::LS_ITEMS, CAPTION, start);
        add!(t, b"\" \0");
        t.bytes(t.p + list, size);
        add!(t, b"\nbutton \"\0");
        caption(t, fly::LS_ADD, KEY, start);
        add!(t, b"\" append \0");
        t.bytes(t.p + list, size);
        t.space();
        t.bytes(t.p + entry, len);
    }
}

const ORIGINAL: u64 = PREVIEW + 512;
const GENERATION: u64 = ORIGINAL + 8;
const REVISION: u64 = ORIGINAL + 16;
const LENGTH: u64 = ORIGINAL + 24;
const ADDED: u64 = ORIGINAL + 32;
const FRAGMENT: u64 = PREVIEW + 1024;

fn new_name(name: Span) -> bool {
    let mut i = 2u64;
    while i < 258 {
        let room = if i < 10 {
            10u64
        } else if i < 100 {
            9u64
        } else {
            8u64
        };
        let mut t = Text {
            p: PREVIEW + ls::TARGET,
            n: 0,
        };
        clear(t.p, 16);
        t.bytes(name.p, if name.n > room { room } else { name.n });
        t.push(45);
        t.number(i);
        if lookup(Span { p: t.p, n: t.n }) == 0 {
            return true;
        }
        i = i + 1;
    }
    false
}

fn slots() -> u64 {
    if val(DESC + ls::KIND) == ls::APP {
        1
    } else {
        val(DESC + ls::VAR_COUNT)
    }
}

// Replace only the header keyword, preserve the surrounding Markdown,
// example fences, comments, condition and every existing binding.
fn draft(out: &mut Text, id: u64, kind: u64) -> bool {
    let n = fs::size(id);
    let at = val(DESC + ls::START_OFFSET);
    let end = val(DESC + ls::END_OFFSET);
    let width = if val(DESC + ls::KIND) == ls::APP {
        3u64
    } else {
        6u64
    };
    let added = if kind == LIST || kind == FORM {
        2u64
    } else {
        1u64
    };
    if at > n
        || at + width > end
        || end >= n
        || get(DOC + end - 1) != 10
        || slots() + added > 4
        || ((kind == COUNTER || kind == LIST) && val(DESC + ls::COUNT) == 4)
    {
        out.msg(fly::LS_LIMIT);
        return false;
    }
    let mut t = Text { p: FRAGMENT, n: 0 };
    controls(&mut t, kind, slots());
    t.line();
    let delta = 6 - width;
    if t.n >= 256 || n + delta + t.n > 4096 {
        diagnostic(out, ls::E_SIZE, 0, 0);
        return false;
    }
    copy(CANDIDATE, DOC, at);
    copy(CANDIDATE + at, b"window" as *const _ as u64, 6);
    copy(CANDIDATE + at + 6, DOC + at + width, end - at - width);
    copy(CANDIDATE + end + delta, t.p, t.n);
    copy(CANDIDATE + end + delta + t.n, DOC + end, n - end);
    put64(ADDED, added);
    put64(LENGTH, n + delta + t.n);
    true
}

fn compatible(b: u64) -> bool {
    let count = slots();
    if val(b + ls::KIND) != ls::RICH
        || val(b + ls::VAR_COUNT) != count + val(ADDED)
        || val(b + ls::ROLLOVER) != val(DESC + ls::ROLLOVER)
        || val(b + ls::DATABASE) != val(DESC + ls::DATABASE)
    {
        return false;
    }
    if val(DESC + ls::KIND) == ls::APP {
        return val(variable(b, 0) + ls::VAR_TYPE) == val(DESC + ls::TYPE);
    }
    let mut i = 0u64;
    while i < count {
        let a = variable(DESC, i);
        let v = variable(b, i);
        if val(a + ls::VAR_TYPE) != val(v + ls::VAR_TYPE)
            || val(a + ls::VAR_VIEW) != val(v + ls::VAR_VIEW)
            || !string(a + ls::VAR_NAME, 12).eq(string(v + ls::VAR_NAME, 12))
        {
            return false;
        }
        i = i + 1;
    }
    true
}

fn verify(frames: &mut Frames, kernel: u64, out: &mut Text) -> bool {
    let mut proc = Program::create(frames, kernel, PLANNER);
    let d = proc.page(0);
    let b = proc.page(1);
    copy(proc.page(2), CANDIDATE, val(LENGTH));
    put64(d + EVENT, ls::EVALUATE);
    put64(d + LEN, val(LENGTH));
    // Migrate only the pre-existing slots. A legacy Text selection is
    // stored as its actual display value, never as the old button index.
    put64(d + ls::HAS_STATE, 1 + slots());
    if val(DESC + ls::KIND) == ls::RICH {
        copy(d + ls::SAVED, DESC + ls::VALUES, ls::STATE_BYTES);
    } else if val(DESC + ls::TYPE) == ls::TEXT {
        copy(d + ls::SAVED, DESC + ls::DISPLAY, ls::SLOT);
    } else {
        put64(d + ls::SAVED, val(DESC + ls::VALUE));
    }
    let status = proc.run();
    let ok = status == ls::OK && valid(b) && compatible(b);
    if ok {
        copy(DESC, b, ls::WINDOW_BYTES);
    } else if status == ls::E_TYPE
        || status == ls::E_SIZE
        || status == ls::E_BUTTON
        || status == ls::E_NAME
    {
        out.msg(fly::LS_LIMIT);
    } else {
        diagnostic(out, status, val(d + ls::LINE), val(d + ls::COLUMN));
    }
    proc.destroy(frames);
    ok
}

pub(super) fn request(
    frames: &mut Frames,
    kernel: u64,
    out: &mut Text,
    name: Span,
    id: u64,
    args: Span,
    apply: bool,
) -> u64 {
    if apply {
        if id != val(ORIGINAL)
            || args.number() == 0
            || args.number() != val(PREVIEW + ls::PREVIEW_ID)
            || val(GENERATION) != fs::generation(id)
            || val(REVISION) != fs::revision(id)
            || !name.eq(string(PREVIEW + ls::NAME, 12))
        {
            out.msg(fly::LS_CONFIRM);
            return 0;
        }
        // Single-use approval, including after a failed commit. Re-evaluate
        // the original so edits to data after preview are not lost.
        put64(ORIGINAL, 0);
        let target = string(PREVIEW + ls::TARGET, 12);
        if lookup(target) != 0 {
            out.msg(messages::NAME_TAKEN);
            return 0;
        }
        if !evaluate(frames, kernel, id, &READ_ONLY, out) || !verify(frames, kernel, out) {
            return 0;
        }
        let file = state::publish(PATH, target.n + 3, CANDIDATE, val(LENGTH), DESC);
        if file == 0 {
            out.msg(messages::CREATE_FAILED);
            return 0;
        }
        out.bytes(PATH, target.n + 3);
        out.line();
        return launch(out, file, target);
    }
    clear(PREVIEW, 8192);
    let kind = design::extension(frames, kernel, args);
    if kind == 0 {
        out.msg(fly::LS_EXTEND);
        return 0;
    }
    if !evaluate(frames, kernel, id, &READ_ONLY, out)
        || !draft(out, id, kind)
        || !verify(frames, kernel, out)
    {
        return 0;
    }
    if !new_name(name) {
        out.msg(messages::CREATE_FAILED);
        return 0;
    }
    if val(SEQUENCE) >= 999999 {
        out.msg(fly::LS_STOPPED);
        return 0;
    }
    put64(SEQUENCE, val(SEQUENCE) + 1);
    put64(PREVIEW + ls::PREVIEW_ID, val(SEQUENCE));
    copy(PREVIEW + ls::NAME, name.p, name.n);
    put64(ORIGINAL, id);
    put64(GENERATION, fs::generation(id));
    put64(REVISION, fs::revision(id));
    out.msg(fly::LS_COPY);
    add!(out, b" -> \0");
    out.label(PREVIEW + ls::TARGET);
    add!(out, b".md\n\0");
    out.msg(match kind {
        LIST => fly::LS_ADD_LIST,
        COUNTER => fly::LS_ADD_COUNTER,
        FORM => fly::LS_ADD_FORM,
        _ => fly::LS_ADD_FIELD,
    });
    add!(out, b"\nfly script apply \0");
    out.bytes(name.p, name.n);
    out.space();
    out.number(val(SEQUENCE));
    ls::PREVIEW
}
