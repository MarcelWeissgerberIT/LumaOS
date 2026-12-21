//! EL0 planning and EL1 validation share this grammar. The result holds
//! only the intent and the argument offset in the original input.
use super::token_byte;
use crate::text::phrases as lexicon;
pub const PICK: u64 = 1;
pub const SHOW: u64 = 2;
pub const FORGET: u64 = 3;
pub const FIND: u64 = 4;
pub const MORE: u64 = 5;
pub const HIT: u64 = 6;
pub const READ: u64 = 7;
pub const CONTINUE: u64 = 8;
pub const AGAIN: u64 = 9;
pub const NOTE: u64 = 10;
pub const BACKUP: u64 = 11;
pub const PREVIOUS: u64 = 12;
pub const FIND_IN: u64 = 13;
pub const PICK_AFTER: u64 = 14;
fn skip(p: u64, n: u64, mut i: u64) -> u64 {
    while i < n && token_byte(p + i) == 32 {
        i = i + 1;
    }
    i
}
fn prefix(p: u64, n: u64, mut i: u64, phrase: u64) -> u64 {
    let mut j = 0u64;
    while token_byte(phrase + j) != 0 {
        if i >= n {
            return 0;
        }
        let c = token_byte(p + i);
        let lower = if c >= 65 && c <= 90 { c + 32 } else { c };
        if token_byte(phrase + j) != lower {
            return 0;
        }
        if c == 32 {
            i = skip(p, n, i);
        } else {
            i = i + 1;
        }
        j = j + 1;
    }
    if i < n && token_byte(p + i) != 32 && token_byte(p + i) != 63 {
        return 0;
    }
    skip(p, n, i)
}

pub fn parse(p: u64, n: u64) -> u64 {
    let mut i = skip(p, n, 0);
    if i < n && token_byte(p + i) == 47 {
        i = skip(p, n, i + 1);
    }
    let please = prefix(p, n, i, lexicon::PLEASE.addr());
    if please != 0 {
        i = please;
    }
    let after = prefix(p, n, i, lexicon::PROJECT.addr());
    if after != 0 {
        let mut end = n;
        while end > after && (token_byte(p + end - 1) == 32 || token_byte(p + end - 1) == 63) {
            end = end - 1;
        }
        let suffix = lexicon::OPEN_INFINITIVE.len();
        if end >= after + 1 + suffix
            && token_byte(p + end - suffix - 1) == 32
            && prefix(p, end, end - suffix, lexicon::OPEN_INFINITIVE.addr()) == end
        {
            return PICK_AFTER | (after << 8);
        }
    }
    macro_rules! phrase {
        ($action:expr,$args:expr,$($word:expr),+) => {
            $(
                let at=prefix(p,n,i,$word as *const _ as u64);
                if at!=0 && ($args || at==n || (at+1==n && token_byte(p+at)==63)) {
                    return $action|(at<<8);
                }
            )+
        };
    }
    phrase!(
        PICK,
        true,
        lexicon::OPEN_PROJECT.ptr(),
        lexicon::OPEN_THE_PROJECT.ptr(),
        lexicon::WORK_WITH_PROJECT.ptr(),
        lexicon::WORK_IN_PROJECT.ptr(),
        lexicon::WORK_WITH.ptr(),
        lexicon::USE_PROJECT.ptr(),
        lexicon::SWITCH_TO_PROJECT.ptr(),
        lexicon::SHOW_PROJECT.ptr()
    );
    phrase!(
        SHOW,
        false,
        lexicon::SHOW_THE_PROJECT.ptr(),
        lexicon::SHOW_ME_THE_PROJECT.ptr(),
        lexicon::WHICH_PROJECT_IS_ACTIVE.ptr(),
        lexicon::WHAT_IS_IN_PROJECT.ptr(),
        lexicon::SHOW_THE_FILES.ptr()
    );
    phrase!(
        FORGET,
        false,
        lexicon::FORGET_THE_PROJECT.ptr(),
        lexicon::FORGET_PROJECT.ptr(),
        lexicon::CLEAR_CONTEXT.ptr()
    );
    phrase!(
        AGAIN,
        false,
        lexicon::REPEAT_SEARCH.ptr(),
        lexicon::SEARCH_ONCE_MORE.ptr(),
        lexicon::SEARCH_AGAIN.ptr()
    );
    phrase!(
        FIND_IN,
        true,
        lexicon::WHAT_IS_WRITTEN_IN_PROJECT.ptr(),
        lexicon::SEARCH_IN_PROJECT.ptr()
    );
    phrase!(
        FIND,
        true,
        lexicon::WHERE_CAN_I_FIND.ptr(),
        lexicon::WHAT_DOES_PROJECT_SAY.ptr(),
        lexicon::WHAT_IS_WRITTEN_ON.ptr(),
        lexicon::WHAT_IS_WRITTEN_ABOUT.ptr(),
        lexicon::WHAT_DO_WE_KNOW_ABOUT.ptr(),
        lexicon::WHAT_CAN_YOU_FIND.ptr(),
        lexicon::IS_THERE_ANYTHING_ABOUT.ptr(),
        lexicon::SEARCH_FOR.ptr(),
        lexicon::SEARCH.ptr(),
        lexicon::FIND.ptr(),
        lexicon::WHERE_IS_WRITTEN.ptr(),
        lexicon::AND_ON.ptr(),
        lexicon::AND.ptr()
    );
    phrase!(
        MORE,
        false,
        lexicon::MORE.ptr(),
        lexicon::MORE_HITS.ptr(),
        lexicon::OTHER_HITS.ptr()
    );
    phrase!(
        PREVIOUS,
        false,
        lexicon::PREVIOUS_HITS.ptr(),
        lexicon::BACK.ptr()
    );
    phrase!(
        HIT,
        true,
        lexicon::READ_HIT.ptr(),
        lexicon::SHOW_HIT.ptr(),
        lexicon::HIT.ptr()
    );
    phrase!(
        CONTINUE,
        false,
        lexicon::READ_MORE.ptr(),
        lexicon::CONTINUE_READING.ptr()
    );
    phrase!(
        READ,
        true,
        lexicon::READ_THE_FILE.ptr(),
        lexicon::READ_FILE.ptr(),
        lexicon::SHOW_ME_THE_FILE.ptr()
    );
    phrase!(
        NOTE,
        true,
        lexicon::CREATE_A_NOTE.ptr(),
        lexicon::TAKE_NOTE.ptr()
    );
    phrase!(
        BACKUP,
        false,
        lexicon::BACK_UP_THIS_PROJECT.ptr(),
        lexicon::BACK_UP_THE_PROJECT.ptr()
    );
    0
}
