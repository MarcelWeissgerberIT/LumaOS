//! Terminal and desktop share an agent. The planner receives direct user
//! input only. Model output and file contents never become commands.
use crate::app_abi::*;
use crate::paint::div;
use crate::text::storage as names;
use crate::text::{agent as messages, phrases as lexicon};
use crate::{
    language, lumafs as fs,
    memory::{byte, put, read, write, Frames, SYSTEM},
    program::{self, Program},
};

fn get(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn set(p: u64, v: u64) {
    unsafe {
        put(p, v);
    }
}
fn fold(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn same(a: u64, b: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if fold(get(a + i)) != fold(get(b + i)) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn find(parent: u64, p: u64, n: u64, tmp: u64) -> u64 {
    let count = fs::count(parent);
    let mut i = 0u64;
    while i < count {
        let id = fs::item(parent, i);
        if fs::name(id, tmp, 15) == n && same(tmp, p, n) {
            return id;
        }
        i = i + 1;
    }
    0
}
// Only the last component may be new. Resolve parents from the root
// without allowing relative jumps.
pub struct Path {
    pub folder: u64,
    pub name: u64,
    pub len: u64,
    pub id: u64,
}
pub fn resolve(src: u64, n: u64, tmp: u64) -> Path {
    let bad = Path {
        folder: 0,
        name: 0,
        len: 0,
        id: 0,
    };
    let mut parent = 0u64;
    let mut i = 0u64;
    while i < n {
        let a = i;
        while i < n && get(src + i) != 47 {
            i = i + 1;
        }
        let len = i - a;
        if len == 0 || len > 15 {
            return bad;
        }
        let id = find(parent, src + a, len, tmp);
        if i == n {
            return Path {
                folder: parent,
                name: src + a,
                len,
                id,
            };
        }
        if id == 0 || !fs::is_dir(id) {
            return bad;
        }
        parent = id;
        i = i + 1;
    }
    bad
}
struct Text {
    p: u64,
    n: u64,
}
impl Text {
    fn push(&mut self, c: u64) {
        if self.n < 256 {
            set(
                self.p + self.n,
                if c == 10 || (c >= 32 && c < 127) {
                    c
                } else {
                    46
                },
            );
            self.n = self.n + 1;
        }
    }
    fn bytes(&mut self, p: u64, n: u64) {
        let mut i = 0u64;
        while i < n && self.n < 256 {
            let ch = crate::utf8::decode(p + i, n - i);
            if ch.len == 1 || !crate::utf8::printable(ch.code) {
                self.push(ch.code);
            } else {
                if self.n + ch.len > 256 {
                    break;
                }
                let mut j = 0u64;
                while j < ch.len {
                    set(self.p + self.n, get(p + i + j));
                    self.n = self.n + 1;
                    j = j + 1;
                }
            }
            i = i + ch.len;
        }
    }
    fn label(&mut self, p: u64) {
        let mut n = 0u64;
        while n < 256 && get(p + n) != 0 {
            n = n + 1;
        }
        self.bytes(p, n);
    }
    fn number(&mut self, x: u64) {
        let q = div(x, 10);
        if q > 0 {
            self.number(q);
        }
        self.push(48 + x - q * 10);
    }
}
macro_rules! add {
    ($out:expr,$text:expr) => {{
        $out.label($text as *const _ as u64);
    }};
}
fn token_byte(p: u64) -> u64 {
    get(p)
}
mod database;
mod dialog;
mod jobs;
mod lumafly;
pub(crate) use self::lumafly::pulse::supervised;
#[path = "markdown_name.rs"]
mod markdown_name;
pub use self::lumafly::script::{present as script_view, script_action, script_file, script_reload};
pub use self::lumafly::{due as fly_due, view as fly_view};
mod phrases;
pub use self::jobs::{job, progress, stop};
// Drop the foreground conversation and Studio session with their renderer.
// Persistent memories, scheduled work and detached windows are independent.
pub fn end_desktop_session() {
    dialog::clear();
    lumafly::script::reset();
}
pub fn start_fly(frames: &mut Frames, kernel: u64) {
    lumafly::init();
    lumafly::tick(frames, kernel);
}
pub fn tick(frames: &mut Frames, kernel: u64) -> bool {
    crate::pulse_cpu::poll(frames);
    let a = jobs::tick(frames, kernel);
    let b = lumafly::tick(frames, kernel);
    a || b
}
pub struct Answer {
    pub n: u64,
    pub kind: u64,
    pub target: u64,
}
fn storage(out: &mut Text, action: u64, p: u64, n: u64, tmp: u64) {
    if !fs::persistent() {
        add!(out, messages::FS_LOCKED.ptr());
        return;
    }
    let mut a = 0u64;
    while a < n && (action != NEW_TEXT || get(p + a) != 32) {
        a = a + 1;
    }
    let path = resolve(p, a, tmp);
    if action == LIST && (n == 0 || (path.id != 0 && fs::is_dir(path.id))) {
        let count = fs::count(path.id);
        out.number(count);
        if count == 1 {
            add!(out, messages::ENTRY_ONE.ptr());
        } else {
            add!(out, messages::ENTRY_COUNT.ptr());
        }
        let mut i = 0u64;
        while i < count {
            if out.n > 230 {
                add!(out, messages::LIST_TRUNCATED.ptr());
                break;
            }
            let id = fs::item(path.id, i);
            let len = fs::name(id, tmp, 15);
            if i != 0 {
                add!(out, messages::ITEM_SEPARATOR.ptr());
            }
            out.bytes(tmp, len);
            if fs::is_dir(id) {
                out.push(47);
            }
            i = i + 1;
        }
        return;
    }
    if action == INSPECT && path.id != 0 && !fs::is_dir(path.id) {
        let size = fs::size(path.id);
        let len = if size > 163 { 163u64 } else { size };
        let got = if fs::encrypted() {
            fs::read_at(path.id, tmp, len, 0)
        } else {
            fs::read_file(path.id, tmp, 4096)
        };
        if (fs::encrypted() && got != len) || (!fs::encrypted() && got != size) {
            add!(out, messages::READ_ERROR.ptr());
            return;
        }
        out.bytes(path.name, path.len);
        add!(out, messages::FIELD_SEPARATOR.ptr());
        out.number(size);
        add!(out, messages::FILE_SIZE_BYTES.ptr());
        let shown = crate::utf8::prefix(tmp, len, 160);
        out.bytes(tmp, shown);
        if shown < size {
            add!(out, messages::ELLIPSIS.ptr());
        }
        return;
    }
    if action == NEW_DIR || action == NEW_TEXT {
        if path.len == 0 {
            add!(out, messages::MISSING_NAME_OR_FOLDER.ptr());
            return;
        }
        if path.id != 0 {
            add!(out, messages::NAME_TAKEN.ptr());
            return;
        }
        if action == NEW_DIR {
            if fs::create(path.folder, path.name, path.len, true) != 0 {
                add!(out, messages::FOLDER_CREATED.ptr());
                out.bytes(p, a);
                return;
            }
        } else if a + 1 < n {
            // Write the original input verbatim and only to a new file.
            if fs::encrypted()
                && fs::import_file(path.folder, path.name, path.len, p + a + 1, n - a - 1) != 0
            {
                add!(out, messages::NOTE_SAVED.ptr());
                out.bytes(p, a);
                return;
            }
        } else {
            add!(out, messages::NOTE_USAGE.ptr());
            return;
        }
        add!(out, messages::CREATE_FAILED.ptr());
        return;
    }
    add!(out, messages::ENTRY_MISSING.ptr());
}
// An explicit request creates a fresh project folder and an initial plan.
fn project(out: &mut Text, p: u64, n: u64, tmp: u64) -> u64 {
    let path = resolve(p, n, tmp);
    if !fs::encrypted() || path.len == 0 || path.id != 0 {
        add!(out, messages::PROJECT_CHECK_NAME.ptr());
        return 0;
    }
    let id = fs::create(path.folder, path.name, path.len, true);
    if id == 0 {
        add!(out, messages::PROJECT_CREATE_FAILED.ptr());
        return 0;
    }
    let mut text = Text { p: tmp, n: 0 };
    add!(text, messages::PLAN_HEADING.ptr());
    text.bytes(path.name, path.len);
    add!(text, messages::PLAN_TEMPLATE.ptr());
    if fs::import_file(
        id,
        names::PROJECT_PLAN_RAW as *const _ as u64,
        names::PROJECT_PLAN_LEN,
        tmp,
        text.n,
    ) == 0
    {
        add!(out, messages::PLAN_MISSING.ptr());
        return 0;
    }
    add!(out, messages::PROJECT_CREATED.ptr());
    out.bytes(p, n);
    add!(out, messages::PROJECT_READY.ptr());
    id
}
// Rewrite only the last path component. The body (including whitespace)
// remains verbatim, and all name and collision checks use the final path.
fn markdown_input(out: &mut Text, p: u64, n: u64, dst: u64, draft: bool) -> u64 {
    let mut start = 0u64;
    let mut end = 0u64;
    while end < n && get(p + end) != 32 {
        if get(p + end) == 47 {
            start = end + 1;
        }
        end = end + 1;
    }
    if start == end {
        add!(out, messages::MISSING_NAME_OR_FOLDER.ptr());
        return 0;
    }
    let name = dst + start;
    let len = markdown_name::proposed_name(p + start, end - start, name);
    let used = start + len + (n - end);
    if len > 15 || used > 128 {
        add!(out, messages::NOTE_NAME_LIMIT.ptr());
        return 0;
    }
    if len <= 3 || !same(name + len - 3, b".md" as *const _ as u64, 3) {
        if draft && jobs::markup(name, len) {
            add!(out, messages::DRAFT_HTML_BLOCKED.ptr());
        } else {
            add!(out, messages::PROJECT_NOTE_EXTENSION.ptr());
        }
        return 0;
    }
    crate::vault::copy(dst, p, start);
    crate::vault::copy(name + len, p + end, n - end);
    used
}

// Check the verb and argument offset against the original input before
// authorizing a goal or a literal file name returned by the EL0 planner.
fn explicit_verb(input: u64, n: u64, at: u64, entry: crate::text::entry::Entry) -> bool {
    let mut i = 0u64;
    while i < n && get(input + i) == 32 {
        i = i + 1;
    }
    if i < n && get(input + i) == 47 {
        i = i + 1;
    }
    let verb = entry.len();
    if i + verb > n || !same(input + i, entry.addr(), verb) {
        return false;
    }
    i = i + verb;
    if i < n && get(input + i) != 32 {
        return false;
    }
    while i < n && get(input + i) == 32 {
        i = i + 1;
    }
    i == at
}

pub fn handle(frames: &mut Frames, kernel: u64, input: u64, n: u64, dst: u64, gui: bool) -> Answer {
    let mut out = Text { p: dst, n: 0 };
    let bad = Answer {
        n: 0,
        kind: INVALID,
        target: 0,
    };
    if n == 0 || n > 128 {
        return bad;
    }
    // Monitoring never sends a query to the planner or to a model.
    let pulse = lumafly::pulse::command(&mut out, input, n, frames.free, gui);
    if pulse != 0 {
        return Answer { n: out.n, kind: pulse, target: 0 };
    }
    // Keep literal database keys and values out of the model, personal
    // memory, project dialogue and general-purpose command planner.
    if database::command(&mut out, input, n) {
        return Answer {
            n: out.n,
            kind: GUIDE,
            target: 0,
        };
    }
    // Only the two direct user input paths enter the personal assistant.
    // No model, file reader or scheduled job submits generated commands here.
    let mut fly = Answer {
        n: 0,
        kind: LUMAFLY,
        target: 0,
    };
    if lumafly::command(frames, kernel, &mut out, input, n, &mut fly, gui) {
        fly.n = out.n;
        return fly;
    }
    let before = frames.free;
    let mut proc = Program::create(frames, kernel, PLANNER);
    let data = proc.page(0);
    let mut i = 0u64;
    while i < n {
        let c = get(input + i);
        if c < 32 || c > 126 {
            proc.destroy(frames);
            return bad;
        }
        set(proc.page(2) + i, c);
        i = i + 1;
    }
    unsafe {
        write(data + LEN, n);
        write(data + LANGUAGE, crate::language_id());
    }
    let action = proc.run();
    let at = unsafe { read(data + PLAN_OFFSET) };
    let target = unsafe { read(data + ARG) };
    proc.destroy(frames);
    crate::ensure(before == frames.free, 0xc01);
    if at > n || (action == GOAL && !explicit_verb(input, n, at, lexicon::GOAL_COMMAND)) {
        return bad;
    }
    let arg = input + at;
    let len = n - at;
    let mut answer = Answer {
        n: 0,
        kind: action,
        target: 0,
    };
    match action {
        PROJ_DIALOG => {
            if target != 0 && target == phrases::parse(input, n) {
                let tmp = frames.need(SYSTEM);
                dialog::handle(&mut out, input, n, target, tmp);
                frames.put(SYSTEM, tmp);
            }
        }
        STATUS => {
            add!(out, messages::CPU_COUNT.ptr());
            out.number(before);
            add!(out, messages::FREE_PAGES_AND_STORAGE.ptr());
            if !fs::persistent() {
                add!(out, messages::STORAGE_LOCKED.ptr());
            } else if fs::encrypted() {
                add!(out, messages::STORAGE_ENCRYPTED.ptr());
            } else {
                add!(out, messages::STORAGE_PLAIN.ptr());
            }
            let gg = program::gguf();
            if gg > 0 {
                add!(out, messages::GGUF_MODEL.ptr());
                out.number(gg >> 20);
                add!(out, messages::MEMORY_UNIT.ptr());
            } else {
                add!(out, messages::LOCAL_MODEL.ptr());
            }
            match crate::browser::network() {
                3 => add!(out, messages::NETWORK_MAC_WIFI.ptr()),
                2 => add!(out, messages::NETWORK_WIFI.ptr()),
                1 => add!(out, messages::NETWORK_ETHERNET.ptr()),
                _ => add!(out, messages::NETWORK_OFF.ptr()),
            }
        }
        WATCH | JOBS | STOP | GOAL => {
            jobs::command(&mut out, action, arg, len);
        }
        PROJECT => {
            let tmp = frames.need(SYSTEM);
            answer.target = project(&mut out, arg, len, tmp);
            if answer.target != 0 && fs::parent(answer.target) == 0 {
                dialog::select(answer.target);
                add!(out, messages::PROJECT_ACTIVATED.ptr());
            }
            frames.put(SYSTEM, tmp);
        }
        LIST | INSPECT | NEW_DIR | NEW_TEXT | DRAFT => {
            let tmp = frames.need(SYSTEM);
            if action == DRAFT
                || (action == NEW_TEXT && !explicit_verb(input, n, at, lexicon::WRITE))
            {
                let src = tmp + 2048;
                let used = markdown_input(&mut out, arg, len, src, action == DRAFT);
                if used != 0 {
                    if action == DRAFT {
                        jobs::command(&mut out, action, src, used);
                    } else {
                        storage(&mut out, action, src, used, tmp);
                    }
                }
            } else {
                storage(&mut out, action, arg, len, tmp);
            }
            frames.put(SYSTEM, tmp);
        }
        DESK | OPEN_APP => {
            if !gui {
                add!(out, messages::DESKTOP_REQUIRED.ptr());
            } else if target > 0
                && ((action == DESK && target <= 3) || (action == OPEN_APP && target <= WEB))
            {
                answer.target = target;
                add!(out, messages::OPENED.ptr());
                out.bytes(arg, len);
            }
        }
        GUIDE => {
            add!(out, messages::HELP.ptr());
        }
        END_CHAT => {
            dialog::clear();
            add!(out, messages::SESSION_ENDED.ptr());
        }
        ASK => {
            out.n = language::generate(frames, kernel, arg, len, dst);
        }
        _ => {
            add!(out, messages::UNKNOWN_COMMAND.ptr());
        }
    }
    crate::ensure(before == frames.free, 0xc02);
    answer.n = out.n;
    answer
}
// Only the interactive console accepts language commands. Generated
// answers, search results and app requests never pass through here.
fn select_language(input: u64, n: u64) -> bool {
    if n < 4 || !same(input, b"lang" as *const _ as u64, 4) || (n > 4 && get(input + 4) != 32) {
        return false;
    }
    let mut at = 4u64;
    while at < n && get(input + at) == 32 {
        at = at + 1;
    }
    let mut id = 0u64;
    if at + 2 == n {
        let code = fold(get(input + at)) | (fold(get(input + at + 1)) << 8);
        while id < crate::text::COUNT && crate::text::code(id) != code {
            id = id + 1;
        }
    }
    if at + 2 != n || id == crate::text::COUNT {
        say!(messages::LANGUAGE_USAGE.ptr());
        return true;
    }
    crate::set_language(id);
    say!(messages::LANGUAGE_CHANGED.ptr());
    true
}

pub fn console(frames: &mut Frames, kernel: u64) {
    let buf = frames.need(SYSTEM);
    say!(messages::CONSOLE_WELCOME.ptr());
    lumafly::greet(buf + 256);
    loop {
        say!(messages::CONSOLE_PROMPT.ptr());
        let mut n = 0u64;
        let mut invalid = false;
        loop {
            let c = wait_input(frames, kernel, n == 0);
            if c == 10 || c == 13 {
                break;
            }
            if c == 8 || c == 127 {
                if n > 0 {
                    n = n - 1;
                    say!(b"\x08 \x08\0");
                }
            } else if c >= 32 && c < 127 && n < 128 {
                set(buf + n, c);
                n = n + 1;
                unsafe {
                    crate::uart_byte(c);
                }
            } else {
                invalid = true;
            }
        }
        crate::newline();
        if invalid || n == 0 {
            say!(messages::CONSOLE_INVALID_INPUT.ptr());
            continue;
        }
        if select_language(buf, n) {
            continue;
        }
        if lumafly::pulse::terminal(frames, kernel, buf, n) {
            continue;
        }
        let reply = handle(frames, kernel, buf, n, buf + 256, false);
        if reply.kind == END_CHAT {
            break;
        }
        if reply.n == 0 {
            say!(messages::CONSOLE_NO_ANSWER.ptr());
        }
        let mut i = 0u64;
        while i < reply.n {
            let c = get(buf + 256 + i);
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
    }
    frames.put(SYSTEM, buf);
    say!(b"AGENT END\r\n\0");
}

// CPU 0 runs due jobs while waiting for input. Timer interrupts wake
// the core even when no new keys arrive.
pub fn wait_key(frames: &mut Frames, kernel: u64) -> u64 {
    wait_input(frames, kernel, false)
}
fn ready() -> bool {
    let flags: u64;
    unsafe {
        asm!("ldr {0:w}, [{1}]",out(reg)flags,in(reg)0x09000018u64,options(nostack));
    }
    flags & 16 == 0
}
fn wait_input(frames: &mut Frames, kernel: u64, notify: bool) -> u64 {
    // Give maintenance a turn even under pipelined console requests.
    if notify {
        crate::lumadb::service();
    } else {
        crate::lumadb::service_tail();
    }
    // At a prompt or just after a byte, allow a short burst to arrive
    // without sleeping for a timer tick between characters. Once idle,
    // return to the smaller polling budget until the next input.
    let mut budget = 512u64;
    loop {
        tick(frames, kernel);
        if notify {
            lumafly::notify();
        }
        while budget > 0 {
            if ready() {
                return unsafe { crate::uart_get() };
            }
            budget = budget - 1;
        }
        if crate::lumadb::service() {
            budget = 4;
            continue;
        }
        budget = 32;
        crate::desktop::idle();
    }
}
