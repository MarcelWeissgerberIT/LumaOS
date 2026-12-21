//! Cooperative agent on CPU 0 with one explicit goal per session and
//! bounded follow-up actions. No network access or model code execution.
use super::*;

const STATE: u64 = 0xce00_0000;
const MODE: u64 = STATE;
const DEADLINE: u64 = STATE + 8;
const ID: u64 = STATE + 16;
const LIFE: u64 = STATE + 24;
const REV: u64 = STATE + 32;
const NUM: u64 = STATE + 40;
const PATH_LEN: u64 = STATE + 48;
const INPUT_LEN: u64 = STATE + 56;
const SEQ: u64 = STATE + 64;
const JOB_LANGUAGE: u64 = STATE + 72;
const PATH: u64 = STATE + 128;
const INPUT: u64 = STATE + 256;
const OUTPUT: u64 = STATE + 512;
const TMP: u64 = STATE + 1024;
const NAME: u64 = STATE + 1536;
const WATCHING: u64 = 1;
const WRITING: u64 = 2;
const DONE: u64 = 3;
const ERROR: u64 = 4;
const MAX_VERSIONS: u64 = 4;
const PLANNING: u64 = 5;
#[path = "goal.rs"]
mod goal;

// Do not let model output create a file the local browser will render.
fn markup(path: &Path) -> bool {
    let n = path.len;
    (n >= 5 && same(path.name + n - 5, b".html" as *const _ as u64, 5))
        || (n >= 4 && same(path.name + n - 4, b".htm" as *const _ as u64, 4))
}

fn val(p: u64) -> u64 {
    unsafe { read(p) }
}
fn save(p: u64, v: u64) {
    unsafe {
        write(p, v);
    }
}
pub fn job() -> u64 {
    val(MODE)
}
fn now() -> u64 {
    let v: u64;
    unsafe {
        asm!("mrs {},cntpct_el0",out(reg)v,options(nostack));
    }
    v
}
fn later() {
    let freq: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)freq,options(nostack));
    }
    save(DEADLINE, now() + (freq >> 1));
}
fn reset() {
    let mut i = 0u64;
    while i < 4096 {
        save(STATE + i, 0);
        i = i + 8;
    }
}
pub fn progress() -> u64 {
    val(NUM)
}
pub fn stop() {
    reset();
    say!(b"JOB CANCELLED\r\n\0");
}
fn report(out: &mut Text) {
    if goal::recorded() {
        goal::report(out);
        return;
    }
    match job() {
        WATCHING => add!(out, messages::WATCH_ACTIVE.ptr()),
        WRITING => add!(out, messages::DRAFT_SCHEDULED.ptr()),
        DONE => add!(out, messages::JOB_DONE.ptr()),
        ERROR => add!(out, messages::JOB_PAUSED.ptr()),
        _ => {
            add!(out, messages::JOB_NONE.ptr());
            return;
        }
    }
    add!(out, b"\n\0");
    out.bytes(PATH, val(PATH_LEN));
    if val(INPUT_LEN) == 0 {
        add!(out, messages::BACKUP_COUNT.ptr());
        out.number(val(NUM));
        add!(out, messages::BACKUP_LIMIT.ptr());
        if val(NUM) > 0 {
            add!(out, messages::LAST_BACKUP.ptr());
            out.bytes(NAME, names::SNAPSHOT_TEMPLATE_LEN);
        }
    }
    if job() == WATCHING || job() == WRITING {
        add!(out, messages::CANCEL_HINT.ptr());
    }
}
pub(super) fn command(out: &mut Text, action: u64, src: u64, n: u64) {
    if action == STOP {
        stop();
        add!(out, messages::JOB_CANCELLED.ptr());
        return;
    }
    if action == JOBS {
        report(out);
        return;
    }
    if job() == WATCHING || job() == WRITING || job() == PLANNING {
        add!(out, messages::JOB_BUSY.ptr());
        return;
    }
    if !fs::encrypted() {
        add!(out, messages::ENCRYPTED_STORAGE_REQUIRED.ptr());
        return;
    }
    if action == GOAL {
        goal::start(out, src, n);
        return;
    }
    let mut len = 0u64;
    while len < n && (action == WATCH || get(src + len) != 32) {
        len = len + 1;
    }
    let mut prompt = len;
    while prompt < n && get(src + prompt) == 32 {
        prompt = prompt + 1;
    }
    let path = resolve(src, len, TMP);
    let watch = action == WATCH;
    if watch && !fs::watchable(path.id) {
        add!(out, messages::WATCH_USAGE.ptr());
        return;
    }
    if !watch && markup(&path) {
        add!(out, messages::DRAFT_HTML_BLOCKED.ptr());
        return;
    }
    if !watch && (path.len == 0 || path.id != 0 || prompt >= n) {
        add!(out, messages::DRAFT_USAGE.ptr());
        return;
    }
    reset();
    let id = if watch { path.id } else { path.folder };
    save(ID, id);
    save(JOB_LANGUAGE, crate::language_id());
    save(LIFE, fs::generation(id));
    save(PATH_LEN, len);
    save(INPUT_LEN, n - prompt);
    let mut i = 0u64;
    while i < len {
        set(PATH + i, get(src + i));
        i = i + 1;
    }
    i = prompt;
    while i < n {
        set(INPUT + i - prompt, get(src + i));
        i = i + 1;
    }
    save(MODE, if watch { WATCHING } else { WRITING });
    later();
    report(out);
}
fn copy_version(id: u64) -> u64 {
    if !fs::watchable(id) {
        return 0;
    }
    let buf = NAME + 32;
    let stem = names::SNAPSHOT_TEMPLATE as *const _ as u64;
    let size = names::SNAPSHOT_TEMPLATE_LEN;
    let prefix = size - 3;
    let mut i = 0u64;
    while i < prefix {
        set(buf + i, get(stem + i));
        i = i + 1;
    }
    let mut seq = val(SEQ);
    loop {
        seq = seq + 1;
        if seq > 999 {
            return 0;
        }
        set(buf + prefix, 48 + div(seq, 100));
        set(buf + prefix + 1, 48 + div(seq, 10) - 10 * div(seq, 100));
        set(buf + prefix + 2, 48 + seq - 10 * div(seq, 10));
        if find(0, buf, size, TMP) == 0 {
            break;
        }
    }
    let dest = fs::copy_to(id, 0, buf, size);
    if dest == 0 || find(0, buf, size, TMP) != dest {
        return 0;
    }
    i = 0;
    while i < size {
        set(NAME + i, get(buf + i));
        i = i + 1;
    }
    save(SEQ, seq);
    dest
}
fn snapshot(id: u64) -> bool {
    if copy_version(id) == 0 {
        return false;
    }
    save(REV, fs::revision(id));
    save(NUM, val(NUM) + 1);
    if val(NUM) >= MAX_VERSIONS {
        save(MODE, DONE);
    }
    say!(b"JOB SNAPSHOT count=\0");
    crate::hex(val(NUM));
    crate::newline();
    true
}
fn draft(frames: &mut Frames, kernel: u64, path: &Path) -> bool {
    if path.len == 0 || path.id != 0 || path.folder != val(ID) || markup(path) {
        return false;
    }
    let n = language::generate_for(
        frames,
        kernel,
        INPUT,
        val(INPUT_LEN),
        OUTPUT,
        val(JOB_LANGUAGE),
    );
    // Only private decoder state changes during inference.
    let id = if n == 0 || n > 256 {
        0u64
    } else {
        fs::import_file(path.folder, path.name, path.len, OUTPUT, n)
    };
    let mut i = 0u64;
    while i < 512 {
        save(INPUT + i, 0);
        i = i + 8;
    }
    if id == 0 || fs::size(id) != n {
        return false;
    }
    save(MODE, DONE);
    say!(b"JOB DRAFT saved\r\n\0");
    true
}
pub fn tick(frames: &mut Frames, kernel: u64) -> bool {
    let wlan = crate::wifi::online();
    if wlan {
        crate::wifi::poll();
    }
    let changed = wlan && !crate::wifi::online();
    let state = job();
    if (state != WATCHING && state != WRITING && state != PLANNING) || now() < val(DEADLINE) {
        return changed;
    }
    if state == PLANNING {
        goal::step(frames, kernel);
        // Keep one input interval open after inference so cancellation can
        // still prevent the next write.
        later();
        return true;
    }
    later();
    let id = val(ID);
    let path = resolve(PATH, val(PATH_LEN), TMP);
    let mut ok = fs::encrypted() && fs::generation(id) == val(LIFE);
    if ok && state == WATCHING {
        ok = path.id == id;
        if ok && val(NUM) > 0 && fs::revision(id) == val(REV) {
            return changed;
        }
        if ok {
            ok = snapshot(id);
        }
    } else if ok {
        ok = draft(frames, kernel, &path);
    }
    if !ok {
        save(MODE, ERROR);
        say!(b"JOB STOP\r\n\0");
    }
    true
}
