//! Persist the private LumaFLY page as one transaction, independent of user
//! keys. An older volume is read in place until the first accepted write.
//! Once a private slot exists, an invalid image must never revive old facts.
use super::{clear, copy, put64, val, MAGIC, PAGE, READY};
use crate::lumadb as db;

const BLOCK: u64 = 384;
const LAST: u64 = 11;
const TAIL: u64 = 4096 - (LAST - 1) * BLOCK;
const VERSION: u64 = 0x32594c46414d554c; // LUMAFLY2
const BUFFER: u64 = READY + 3072; // Private scratch, outside the learner's workspace.

fn read(slot: u64) -> bool {
    let n = db::fly_read(slot, BUFFER);
    if slot == LAST {
        n == TAIL + 8 && val(BUFFER + TAIL) == VERSION
    } else {
        n == BLOCK
    }
}

fn length(slot: u64) -> u64 {
    if slot == LAST {
        TAIL
    } else {
        BLOCK
    }
}

fn address(slot: u64) -> u64 {
    PAGE + (slot - 1) * BLOCK
}

pub(super) fn load() -> bool {
    if db::status() != db::OK {
        return false;
    }
    if !db::fly_present() {
        return crate::vault::load_fly(PAGE);
    }
    let mut slot = 1u64;
    while slot <= LAST {
        if !read(slot) {
            clear(BUFFER, BLOCK);
            return false;
        }
        copy(address(slot), BUFFER, length(slot));
        slot = slot + 1;
    }
    clear(BUFFER, BLOCK);
    // Only the old vault page may be empty on a new installation.
    val(PAGE) == MAGIC
}

// Compare the committed image with the new page using byte-exact words.
// In particular, changing only a letter's case is still a change.
fn changed(slot: u64) -> bool {
    let mut i = 0u64;
    while i < length(slot) {
        if val(address(slot) + i) != val(BUFFER + i) {
            return true;
        }
        i = i + 8;
    }
    false
}

fn publish() -> bool {
    let first = !db::fly_present();
    let mut mask = 0u64;
    let mut slot = 1u64;
    while slot <= LAST {
        if !first && !read(slot) {
            return false;
        }
        if first || changed(slot) {
            mask = mask | (1u64 << slot);
        }
        slot = slot + 1;
    }
    if mask == 0 {
        return true;
    }
    if !db::fly_begin() {
        return false;
    }
    slot = 1;
    while slot <= LAST {
        if mask & (1u64 << slot) != 0 {
            let staged = if slot == LAST {
                copy(BUFFER, address(slot), TAIL);
                put64(BUFFER + TAIL, VERSION);
                db::fly_stage(slot, BUFFER, TAIL + 8)
            } else {
                db::fly_stage(slot, address(slot), BLOCK)
            };
            if !staged {
                db::fly_abort();
                return false;
            }
        }
        slot = slot + 1;
    }
    if !db::fly_commit() {
        db::fly_abort();
        return false;
    }
    true
}

pub(super) fn save() -> bool {
    let success = db::status() == db::OK && publish();
    clear(BUFFER, BLOCK);
    success
}
