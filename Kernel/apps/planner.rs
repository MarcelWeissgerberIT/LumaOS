//! The planner sees only the current request. It has no access to files
//! or windows and returns an action with offsets into the input.
use super::*;
use crate::text::phrases as lexicon;
#[path = "../agent/phrases.rs"]
mod phrases;
fn token_byte(p: u64) -> u64 {
    byte(p)
}

fn matches(p: u64, len: u64, word: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        let c = byte(p + i);
        let d = if c >= 65 && c <= 90 { c + 32 } else { c };
        if byte(word + i) == 0 || d != byte(word + i) {
            return false;
        }
        i = i + 1;
    }
    byte(word + i) == 0
}
macro_rules! is {
    ($p:expr,$len:expr,$w:expr) => {
        matches($p, $len, ptr!($w))
    };
}
fn next(p: u64, len: u64) -> u64 {
    let mut i = 0u64;
    while i < len && byte(p + i) != 32 {
        i = i + 1;
    }
    i
}
fn skip(p: u64, len: u64, mut i: u64) -> u64 {
    while i < len && byte(p + i) == 32 {
        i = i + 1;
    }
    i
}
pub fn plan(d: u64) -> u64 {
    if get(d + EVENT) == SEARCH {
        return search(d);
    }
    let n = get(d + LEN);
    if n == 0 || n > 128 {
        return INVALID;
    }
    let src = d + 8192;
    let dialog = phrases::parse(src, n);
    if dialog != 0 {
        set(d + ARG, dialog);
        return PROJ_DIALOG;
    }
    let mut i = skip(src, n, 0);
    if i < n && byte(src + i) == 47 {
        i = i + 1;
    }
    if i >= n {
        return INVALID;
    }
    let p = src + i;
    let size = n - i;
    let cmd = next(p, size);
    let at = skip(src, n, i + cmd);
    let arg = src + at;
    let len = n - at;
    set(d + PLAN_OFFSET, at);
    if is!(p, size, lexicon::STATUS.ptr())
        || is!(p, size, lexicon::DIAGNOSTICS.ptr())
        || is!(p, size, lexicon::FREE_MEMORY_QUESTION.ptr())
        || is!(p, size, lexicon::FREE_MEMORY.ptr())
        || is!(p, size, lexicon::SYSTEM_STATUS.ptr())
    {
        return STATUS;
    }
    if is!(p, size, lexicon::HELP.ptr()) || is!(p, size, lexicon::HELP_ALIAS.ptr()) {
        return GUIDE;
    }
    if is!(p, size, lexicon::END.ptr()) || is!(p, size, lexicon::EXIT.ptr()) {
        return END_CHAT;
    }
    if is!(p, size, lexicon::SHOW_ME_MY_FILES.ptr()) || is!(p, size, lexicon::SHOW_MY_FILES.ptr()) {
        set(d + PLAN_OFFSET, n);
        return LIST;
    }
    if is!(p, cmd, lexicon::WATCH.ptr()) || is!(p, cmd, lexicon::BACK_UP.ptr()) {
        return WATCH;
    }
    if is!(p, cmd, lexicon::GOAL_COMMAND.ptr()) {
        return GOAL;
    }
    if is!(p, cmd, lexicon::DRAFT.ptr()) {
        return DRAFT;
    }
    if is!(p, size, lexicon::JOBS.ptr()) {
        return JOBS;
    }
    if is!(p, size, lexicon::STOP.ptr()) {
        return STOP;
    }
    if is!(p, cmd, lexicon::PROJECT.ptr()) {
        return PROJECT;
    }
    if is!(p, cmd, lexicon::CREATE.ptr()) {
        let article = next(arg, len);
        let from = if is!(arg, article, lexicon::ARTICLE_NEUTER.ptr())
            || is!(arg, article, lexicon::ARTICLE_ACCUSATIVE.ptr())
        {
            skip(src, n, at + article)
        } else {
            at
        };
        let arg = src + from;
        let v = next(arg, n - from);
        let start = skip(src, n, from + v);
        set(d + PLAN_OFFSET, start);
        if is!(arg, v, lexicon::PROJECT.ptr()) {
            return PROJECT;
        }
        if is!(arg, v, lexicon::FOLDER.ptr()) {
            return NEW_DIR;
        }
        if is!(arg, v, lexicon::NOTE.ptr()) {
            return NEW_TEXT;
        }
        return INVALID;
    }
    if is!(p, cmd, lexicon::LIST.ptr())
        || is!(p, cmd, lexicon::LIST_ALIAS.ptr())
        || is!(p, size, lexicon::FILES.ptr())
    {
        return LIST;
    }
    if is!(p, cmd, lexicon::READ.ptr()) || is!(p, cmd, lexicon::INFO.ptr()) {
        return INSPECT;
    }
    if is!(p, cmd, lexicon::FOLDER.ptr()) || is!(p, cmd, lexicon::MAKE_DIRECTORY_ALIAS.ptr()) {
        return NEW_DIR;
    }
    if is!(p, cmd, lexicon::NOTE.ptr()) || is!(p, cmd, lexicon::WRITE.ptr()) {
        return NEW_TEXT;
    }
    if is!(p, cmd, lexicon::SWITCH.ptr()) || is!(p, cmd, lexicon::DESKTOP.ptr()) {
        let space = if is!(arg, len, b"1\0") || is!(arg, len, lexicon::STUDIO.ptr()) {
            1u64
        } else if is!(arg, len, b"2\0") || is!(arg, len, lexicon::CODE.ptr()) {
            2
        } else if is!(arg, len, b"3\0") || is!(arg, len, lexicon::MODELS.ptr()) {
            3
        } else {
            return INVALID;
        };
        set(d + ARG, space);
        return DESK;
    }
    if is!(p, cmd, lexicon::OPEN.ptr()) || is!(p, cmd, lexicon::START.ptr()) {
        let app = if is!(arg, len, lexicon::NOTES.ptr()) {
            NOTES
        } else if is!(arg, len, lexicon::SYSTEM.ptr()) {
            SYSTEM_APP
        } else if is!(arg, len, lexicon::HELP.ptr()) {
            HELP
        } else if is!(arg, len, lexicon::FILES.ptr()) {
            FILES
        } else if is!(arg, len, lexicon::LUMA.ptr()) {
            LUMA
        } else if is!(arg, len, lexicon::WEB.ptr())
            || is!(arg, len, lexicon::BROWSER.ptr())
            || is!(arg, len, b"zunder\0")
        {
            WEB
        } else {
            return INVALID;
        };
        set(d + ARG, app);
        return OPEN_APP;
    }
    if is!(p, cmd, lexicon::ASK.ptr()) && len != 0 {
        return ASK;
    }
    if byte(src) == 47 {
        return INVALID;
    }
    set(d + PLAN_OFFSET, 0);
    ASK
}

// Breadth-first search through 64 states of six facts. Each edge has
// prerequisites and effects. Return only the first step of a shortest
// plan to EL1, then start from fresh observations on the next call.
fn search(d: u64) -> u64 {
    let start = get(d + A);
    let goal = get(d + B);
    let count = get(d + COUNT);
    if start >= 64 || goal >= 64 || count == 0 || count > 16 || start & goal == goal {
        return 0;
    }
    let queue = d + 4096;
    let mut seen = 1u64 << start;
    let mut head = 0u64;
    let mut tail = 1u64;
    set(queue, start);
    while head < tail {
        let item = get(queue + head * 8);
        let facts = item & 63;
        let first = item >> 8;
        let mut action = 1u64;
        while action <= count {
            let at = d + 512 + action * 16;
            let need = get(at);
            let add = get(at + 8);
            if add < 64 && facts & need == need {
                let next = facts | add;
                let bit = 1u64 << next;
                if seen & bit == 0 {
                    let step = if head == 0 { action } else { first };
                    if next & goal == goal {
                        return step;
                    }
                    if tail >= 64 {
                        return 0;
                    }
                    seen = seen | bit;
                    set(queue + tail * 8, next | (step << 8));
                    tail = tail + 1;
                }
            }
            action = action + 1;
        }
        head = head + 1;
    }
    0
}
