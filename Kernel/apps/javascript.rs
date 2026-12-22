//! Small JavaScript interpreter in the EL0 browser. Its only visible effects
//! are text, CSS classes, click bindings and proposals for the current page.
//! Source stays intact. The interpreter never generates code or calls the host.
use super::*;
#[path = "javascript/dom.rs"]
mod dom;
#[path = "javascript/fetch.rs"]
mod fetch;
#[path = "javascript/json.rs"]
mod json;
#[path = "javascript/parser.rs"]
mod parser;
#[path = "javascript/source.rs"]
mod source;
#[path = "javascript/values.rs"]
mod values;

// Private layout of page 0 starting at byte 512. Offsets are relative to ui.d.
// Bindings contain only source spans for names and typed values.
const STATE: u64 = 512;
const VARS: u64 = 520;
const NODES: u64 = 528;
const SCRIPTS: u64 = 536;
const FUNCTIONS: u64 = 544;
const READY: u64 = 552;
const LIST_SERIAL: u64 = 560;
const ID_ONLY: u64 = 568;
const VAR: u64 = 576; // 24 * 32
const DOM: u64 = 1344; // 16 * 64
const SCRIPT: u64 = 2368; // 16 * 16
const FUNCTION: u64 = 2624; // 16 * 48, source spans and parameters
const INLINE_FUNCTION: u64 = FUNCTION + 16 * 48; // 4 * 48, synchronous array calls
const META: u64 = INLINE_FUNCTION + 4 * 48; // 16 * 16, tag and class
const CLASS_STATE: u64 = META + 16 * 16; // bit 0: refresh styles, bit 1: overrides active
const DATA_KEY: u64 = CLASS_STATE + 8; // 65 bytes, normalized attribute name plus NUL
const LIVE: u64 = 4096 + 1280; // 2816 bytes up to page 2
const TMP: u64 = 20480; // drawing buffer during a KEY/CLICK event
const PACK: u64 = 28672; // 4096 bytes up to the end of the last private page
const LIMIT: u64 = 1024;

const IDLE: u64 = 0;
const ON: u64 = 1;
const ERROR: u64 = 2;
const BUDGET: u64 = 3;
const SPACE: u64 = 4;
const EMPTY: u64 = 5;

// Numbers are integers offset by +10^9. All other types have disjoint
// representations. Scripts have no access to addresses or indices.
const ZERO: u64 = 1000000000;
const FALSE: u64 = 2 * ZERO + 1;
const TRUE: u64 = FALSE + 1;
const NULL: u64 = TRUE + 1;
const UNDEFINED: u64 = NULL + 1;
const JSON: u64 = 1u64 << 55;
const RESPONSE: u64 = 1u64 << 56;
const PROMISED: u64 = 1u64 << 57;
const REJECTED: u64 = PROMISED + 1;
const SUSPENDED: u64 = PROMISED + 2;
const EVENT: u64 = 1u64 << 58; // 16 button indices, then DOMContentLoaded
const FUNC: u64 = 1u64 << 59;
const NODE: u64 = 1u64 << 61;
const DATASET: u64 = NODE + (1u64 << 58);
const CLASS_LIST: u64 = NODE + (1u64 << 59);
const NODE_LIST: u64 = NODE + (1u64 << 60);
const STR: u64 = 1u64 << 62;
const MASK: u64 = 0xffffffff;
const UNSET: u64 = 1u64 << 60;
const MAP: u64 = 1;
const FILTER: u64 = 2;
const FIND: u64 = 3;
const FIND_INDEX: u64 = 4;
const SOME: u64 = 5;
const EVERY: u64 = 6;
const REDUCE: u64 = 7;
const FLAT_MAP: u64 = 8;
const KEYS: u64 = 9;
const VALUES: u64 = 10;
const ENTRIES: u64 = 11;
const FROM_ENTRIES: u64 = 12;
const HAS_OWN: u64 = 13;
const FOR_EACH: u64 = 14;
const CLASS_ADD: u64 = 1;
const CLASS_REMOVE: u64 = 2;
const CLASS_TOGGLE: u64 = 3;
const CLASS_CONTAINS: u64 = 4;
fn dataset(v: u64) -> bool {
    v >= DATASET && v < DATASET + 16
}
fn class_list(v: u64) -> bool {
    v >= CLASS_LIST && v < CLASS_LIST + 16
}
fn node_list(v: u64) -> bool {
    v >= NODE_LIST && v < STR
}
fn text(p: u64, n: u64) -> u64 {
    STR | (n << 32) | p
}
fn size(v: u64) -> u64 {
    (v >> 32) & 65535
}
fn same(a: u64, n: u64, b: u64, m: u64) -> bool {
    if n != m {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        if byte(a + i) != byte(b + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn wipe(mut p: u64, end: u64) {
    while p < end {
        set(p, 0);
        p = p + 8;
    }
}
pub(super) fn on(ui: &App) -> bool {
    get(ui.d + STATE) == ON
}
// Only committed strings can reach CSS. An empty override has a valid
// pointer and zero length. Zero alone means use the original attribute.
pub(super) fn class_override(ui: &App, tag: u64) -> u64 {
    if !on(ui) || get(ui.d + CLASS_STATE) & 2 == 0 {
        return 0;
    }
    let mut i = 0u64;
    while i < get(ui.d + NODES) {
        let meta = ui.d + META + i * 16;
        if get(meta) & MASK == tag {
            let value = get(meta + 8);
            return if value >= STR { value - STR } else { 0 };
        }
        i = i + 1;
    }
    0
}
pub(super) fn classes_changed(ui: &App) -> bool {
    let flags = get(ui.d + CLASS_STATE);
    set(ui.d + CLASS_STATE, flags & 2);
    flags & 1 != 0
}
pub(super) fn pending(ui: &App) -> bool {
    fetch::pending(ui)
}
pub(super) fn credential(ui: &App, dst: u64) -> u64 {
    fetch::credential(ui, dst)
}
pub(super) fn target(ui: &App, dst: u64) -> u64 {
    fetch::target(ui, dst)
}
pub(super) fn post(ui: &App, dst: u64) -> u64 {
    fetch::post(ui, dst)
}
pub(super) fn respond(ui: &App, status: u64, src: u64, n: u64) {
    fetch::respond(ui, status, src, n)
}
pub(super) fn discard(base: u64) {
    fetch::discard(base)
}
pub(super) fn reset(ui: &App) {
    let refresh = get(ui.d + CLASS_STATE) != 0;
    wipe(ui.d + STATE, ui.d + 4096);
    if refresh {
        set(ui.d + CLASS_STATE, 1);
    }
    wipe(ui.d + LIVE, ui.d + FIELD);
    fetch::reset(ui);
    let values = assets::js_values(ui);
    wipe(values, values + 4096);
    set(values, 8);
}
fn allowed(ui: &App) -> bool {
    let code = get(ui.s + STATUS_CODE);
    if get(ui.s + SIZE) == 0 {
        return false;
    }
    if code == LOCAL_FILE {
        return true;
    }
    if code != 200 {
        return false;
    }
    // Connection status applies to the loaded address. A typed or
    // pending address cannot grant access.
    let site = ui.d + FIELD + URL_LIMIT;
    let n = get(ui.s + CURRENT);
    (n > 7 && eq(site, 7, ptr!(b"http://\0")) && get(ui.d + TLS_OK) == 0)
        || (n > 8 && eq(site, 8, ptr!(b"https://\0")) && get(ui.d + TLS_OK) == 1)
}
pub(super) fn badge(ui: &App) {
    if !allowed(ui) {
        return;
    }
    let state = get(ui.d + STATE);
    let label = if assets::js_failed(ui) {
        web::JS_REMOTE_FAILED.addr()
    } else {
        match state {
            IDLE => web::JS_DISABLED.addr(),
            ON => web::JS_ENABLED.addr(),
            BUDGET => web::JS_TIME_LIMIT.addr(),
            SPACE => web::JS_MEMORY_LIMIT.addr(),
            EMPTY => web::NO_INLINE_JS.addr(),
            _ => web::JS_BLOCKED.addr(),
        }
    };
    let width = if ui.w < 700 { 149u64 } else { 205u64 };
    let x = ui.w - width - 211;
    ui.panel(x, ui.h - 45, width, 32, 12, INK);
    ui.panel(
        x + 11,
        ui.h - 33,
        8,
        8,
        4,
        if state == ON {
            MINT
        } else if state == IDLE {
            LINE
        } else {
            0xc8612e
        },
    );
    if ui.w < 700 {
        ui.small(x + 26, ui.h - 35, WHITE, label);
    } else {
        ui.label(x + 26, ui.h - 36, WHITE, label);
    }
}

// Only the matching closing tag ends raw text. In particular, a comparison
// containing '<' cannot open a different tag or extend the script.
pub(super) fn close(mut p: u64, end: u64, name: u64, n: u64) -> u64 {
    while p + 2 + n < end {
        if byte(p) == 60 && byte(p + 1) == 47 && eq(p + 2, n, name) {
            let mut j = p + 2 + n;
            while j < end && space(byte(j)) {
                j = j + 1;
            }
            if j < end && byte(j) == 62 {
                return p;
            }
        }
        p = p + 1;
    }
    end
}
pub(super) fn external(ui: &App, attrs: u64, stop: u64) -> u64 {
    source::external(ui, attrs, stop)
}
pub(super) fn script(ui: &App, attrs: u64, stop: u64, start: u64, end: u64) {
    source::register(ui, attrs, stop, start, end);
}

// The layout pass excludes hidden content, form controls and active links.
// Bind only known text leaves. Never expose a general attribute reader.
pub(super) fn element(ui: &App, tag: u64, n: u64, attrs: u64, stop: u64, start: u64, end: u64) {
    let button = eq(tag, n, ptr!(b"button\0"));
    if !(button
        || eq(tag, n, ptr!(b"p\0"))
        || eq(tag, n, ptr!(b"span\0"))
        || eq(tag, n, ptr!(b"div\0"))
        || eq(tag, n, ptr!(b"output\0"))
        || eq(tag, n, ptr!(b"strong\0"))
        || (n == 2 && (byte(tag) | 32) == 104 && byte(tag + 1) >= 49 && byte(tag + 1) <= 54))
    {
        return;
    }
    let id = attr(ui.d + BODY, attrs, stop, ptr!(b"id\0"));
    if id >> 20 > 64 || (id == 0 && get(ui.d + ID_ONLY) != 0) {
        return;
    }
    let mut last = start;
    while last < end && byte(last) != 60 {
        last = last + 1;
    }
    if last + 2 + n >= end || byte(last + 1) != 47 || byte(last + 2 + n) != 62 {
        return;
    }
    let mut k = 0u64;
    while k < n {
        if byte(tag + k) | 32 != byte(last + 2 + k) | 32 {
            return;
        }
        k = k + 1;
    }
    let mut i = get(ui.d + NODES);
    if i == 16 && get(ui.d + ID_ONLY) == 0 {
        i = dom::retain_ids(ui.d);
    }
    if id == 0 && get(ui.d + ID_ONLY) != 0 {
        return;
    }
    if i >= 16 {
        set(ui.d + STATE, SPACE);
        return;
    }
    let node = ui.d + DOM + i * 64;
    set(node, id);
    set(node + 8, start);
    set(node + 16, last);
    set(node + 24, UNSET);
    set(node + 32, if button { 1 } else { 0 });
    let meta = ui.d + META + i * 16;
    set(meta, text(tag, n));
    set(meta + 8, attr(ui.d + BODY, attrs, stop, ptr!(b"class\0")));
    set(ui.d + NODES, i + 1);
}

// Pass only data to line wrapping. New '<' and '&' characters never
// reach the HTML parser. A binding is a small index, never a URL.
pub(super) fn paint(ui: &App, line: &mut Layout, p: u64, tag: u64, attrs: u64, stop: u64) -> u64 {
    if !on(ui) {
        return p;
    }
    let mut i = 0u64;
    while i < get(ui.d + NODES) {
        let node = ui.d + DOM + i * 64;
        if get(node + 8) == p {
            let value = get(node + 24);
            let button = get(node + 40) != 0;
            let styled = line.style & css::BG != 0;
            if button {
                // Script controls share line layout and hit testing with
                // links. Keep the bracket affordance for unstyled controls.
                line.split(ui);
                if forms::attribute(attrs, stop, ptr!(b"disabled\0")) == 0 {
                    line.link = i + 1;
                }
                line.edges = if layout::direct_item(line, tag) {
                    inline::CARD_LINK
                } else {
                    inline::edges()
                };
                if !styled {
                    line.push(ui, 91);
                    line.push(ui, 32);
                }
            }
            if value != UNSET {
                let mut j = 0u64;
                while j < size(value) {
                    let ch = utf8::decode((value & MASK) + j, size(value) - j);
                    line.push(ui, ch.code);
                    j = j + ch.len;
                }
            } else if button {
                let mut j = p;
                let end = get(node + 16);
                while j < end {
                    let ch = next_text(j, end);
                    line.push(ui, ch.code);
                    j = j + ch.len;
                }
            }
            if button {
                if !styled {
                    line.push(ui, 32);
                    line.push(ui, 93);
                }
                line.split(ui);
                line.link = 0;
                line.edges = 0;
            }
            if value != UNSET || button {
                return get(node + 16);
            }
            return p;
        }
        i = i + 1;
    }
    p
}

struct Engine {
    d: u64,
    html_end: u64,
    scripts: u64,
    scripts_end: u64,
    p: u64,
    start: u64,
    end: u64,
    tok: u64,
    fuel: u64,
    mem: u64,
    err: u64,
    level: u64,
    globals: u64,
    floor: u64,
    scope: u64,
    iterating: bool,
    parsing_body: bool,
    returned: bool,
    result: u64,
    fetch: u64,
    values: u64,
    pairs: u64,
    parsing_chain: bool,
    settling: bool,
    awaiting: bool,
    resume: u64,
    paused: bool,
    credential_result: u64,
    resolved: u64,
    reason: u64,
}
impl Engine {
    fn fail(&mut self, code: u64) -> u64 {
        if self.err == 0 {
            self.err = code;
        }
        self.tok = 0;
        ZERO
    }
    fn tick(&mut self, n: u64) -> bool {
        if self.fuel < n {
            self.fail(BUDGET);
            return false;
        }
        self.fuel = self.fuel - n;
        self.err == 0
    }
    // Inline source always lives in the active HTML slot. External source
    // moves when closing a lower numbered tab, so retain relative offsets.
    fn keep(&self, p: u64) -> u64 {
        if self.scripts != 0 && p >= self.scripts && p <= self.scripts_end {
            (1u64 << 32) | (p - self.scripts)
        } else {
            p
        }
    }
    fn restore(&self, reference: u64) -> u64 {
        if reference > MASK {
            self.scripts + (reference & MASK)
        } else {
            reference
        }
    }
    fn valid_span(&self, start: u64, end: u64) -> bool {
        let inline = start >= self.d + BODY && end <= self.html_end;
        let external = self.scripts != 0 && start >= self.scripts && end <= self.scripts_end;
        start <= end && (inline || external)
    }
    fn range(&mut self, start: u64, end: u64) {
        if !self.valid_span(start, end) {
            self.fail(ERROR);
            return;
        }
        self.end = end;
        // A UTF-8 BOM is valid at the start of a classic script.
        if end - start >= 3
            && byte(start) == 0xef
            && byte(start + 1) == 0xbb
            && byte(start + 2) == 0xbf
        {
            self.seek(start + 3);
        } else {
            self.seek(start);
        }
        while self.err == 0 && self.tok != 0 {
            self.statement(0, true);
        }
    }
    fn commit(&mut self) {
        // Keep previous strings valid until all live values are in the scratch
        // buffer, then swap atomically for each event.
        let mut used = 0u64;
        let vars = get(self.d + VARS);
        let mut i = 0u64;
        let nodes = get(self.d + NODES);
        while i < vars + 2 * nodes {
            let loc = if i < vars {
                self.d + VAR + i * 32 + 16
            } else if i < vars + nodes {
                self.d + DOM + (i - vars) * 64 + 24
            } else {
                self.d + META + (i - vars - nodes) * 16 + 8
            };
            let v = get(loc);
            if v >= STR {
                let n = size(v);
                if n > LIMIT || used + n > FIELD - LIVE {
                    self.fail(SPACE);
                    return;
                }
                copy(self.d + PACK + used, v & MASK, n);
                set(loc, text(self.d + LIVE + used, n));
                used = used + n;
            }
            i = i + 1;
        }
        wipe(self.d + LIVE, self.d + FIELD);
        copy(self.d + LIVE, self.d + PACK, used);
    }
}
fn engine(ui: &App) -> Engine {
    let d = ui.d;
    Engine {
        d,
        html_end: d + BODY + min(get(ui.s + SIZE), DOCUMENT_LIMIT),
        scripts: assets::script_base(ui),
        scripts_end: assets::script_end(ui),
        p: 0,
        start: 0,
        end: 0,
        tok: 0,
        fuel: 65536,
        mem: 0,
        err: 0,
        level: 0,
        globals: 0,
        floor: 0,
        scope: 0,
        iterating: false,
        parsing_body: false,
        returned: false,
        result: UNDEFINED,
        fetch: assets::fetch_base(ui),
        values: assets::js_values(ui),
        pairs: 0,
        parsing_chain: false,
        settling: false,
        awaiting: false,
        resume: 0,
        paused: false,
        credential_result: 0,
        resolved: UNDEFINED,
        reason: UNDEFINED,
    }
}
pub(super) fn run(ui: &App, button: u64) {
    if !allowed(ui) || get(ui.s + EDIT) != 0 {
        return;
    }
    let d = ui.d;
    let mut js = engine(ui);
    if button == 0 {
        let was = get(d + STATE);
        reset(ui);
        if was == ON {
            return;
        }
        layout(ui, 0, 0, 1);
        if get(d + STATE) != 0 {
            js.fail(get(d + STATE));
        }
        js.execute();
        if js.err == 0 && get(d + READY) != 0 {
            js.dispatch(get(d + READY), EVENT + 16);
        }
    } else {
        if get(d + STATE) != ON || button > get(d + NODES) || pending(ui) {
            return;
        }
        let node = d + DOM + (button - 1) * 64;
        if get(node + 40) == 0 {
            return;
        }
        // A new listener added during this dispatch starts on the next click.
        let two = get(node + 48) != 0;
        js.dispatch(get(node + 40), EVENT + button - 1);
        if js.err == 0 && two {
            js.dispatch(get(node + 48), EVENT + button - 1);
        }
        // A click may shorten the page. Clamp the scroll position to the new
        // line count before the next draw.
        set(ui.s + 128, 0);
    }
    finish(ui, &mut js);
}
fn finish(ui: &App, js: &mut Engine) {
    let d = ui.d;
    if js.err == 0 {
        let vars = get(d + VARS);
        js.restore_locals();
        if js.err == 0 {
            js.compact_values();
            if js.new_request() {
                js.preserve_json();
            }
            js.commit();
            js.save_locals(vars);
        }
        set(d + VARS, vars);
    }
    if js.err != 0 {
        reset(ui);
        set(d + STATE, js.err);
    } else {
        set(d + STATE, ON);
    }
    wipe(d + TMP, d + 32768);
}

const IDENT: u64 = 256;
const NUMBER_TOKEN: u64 = 257;
const STRING_TOKEN: u64 = 258;
const EQ: u64 = 259;
const NE: u64 = 260;
const STRICT_EQ: u64 = 261;
const STRICT_NE: u64 = 262;
const LE: u64 = 263;
const GE: u64 = 264;
const AND: u64 = 265;
const OR: u64 = 266;
const ADD: u64 = 267;
const SUB: u64 = 268;
const INC: u64 = 269;
const DEC: u64 = 270;
const ARROW: u64 = 271;
const OPTIONAL: u64 = 272;
const COALESCE: u64 = 273;
const SPREAD: u64 = 274;
const COALESCE_ASSIGN: u64 = 275;
