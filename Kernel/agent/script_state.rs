//! Persist only typed values from a validated app. The interpreter
//! rebuilds the display and condition from the matching Markdown source.
use super::*;
use crate::vault;

// Private CPU 0 scratch beyond the session and library projection.
const DIGEST: u64 = LIBRARY + ls::ITEMS + ls::MAX_ITEMS * ls::ITEM_SIZE;
const SAMPLE: u64 = DIGEST + 32;

// 20 bits fit any Int or Text selection. 22 bits hold the local day
// through year 9999. The high 22 bits carry the version and type.
const VERSION: u64 = 0x4c53_1000_0000_0000;
const WINDOW_TAG: u64 = VERSION | (3 << 42);
const VALUE_MASK: u64 = 0x000f_ffff;
const DAY_MASK: u64 = 0x003f_ffff;

// Hash before EL0 receives the source page. RESTORE reuses the saved
// value without invoking a button or writing a new generation.
pub(super) fn prepare(id: u64, source: u64, n: u64, d: u64, resume: bool) {
    crate::net::digest(source, n, DIGEST);
    let record = vault::load_script(id, DIGEST);
    let value = record & VALUE_MASK;
    let tag = (record >> 42) << 42;
    let number = tag == (VERSION | (ls::INT << 42)) && value <= 999999;
    let text = tag == (VERSION | (ls::TEXT << 42)) && value <= 3;
    let saved = if number || text || tag == WINDOW_TAG {
        (record >> 20) & DAY_MASK
    } else {
        0
    };
    // Sample once per request. A missing clock or backward adjustment
    // must not discard a previously saved value or its date.
    let today = plan::local_day();
    put64(SAMPLE, if today > saved { today } else { saved });
    if saved != 0 && today > saved {
        // A Text button always sets a literal, independent of the old text.
        if number && val(d + ls::PRESS) != 0 {
            put64(d + ls::CURRENT, ls::INITIAL);
        }
    } else if tag == WINDOW_TAG && resume && vault::load_snapshot(id, d + ls::SAVED) {
        put64(d + ls::HAS_STATE, 1);
    } else if (resume || val(d + ls::PRESS) != 0) && (number || text) {
        put64(d + ls::CURRENT, value);
        if resume {
            put64(d + ls::PRESS, ls::RESTORE);
        }
    }
}

// The caller publishes this result to the UI only after a successful
// transaction. Reset removes the record, restoring the initializer.
pub(super) fn commit(id: u64, b: u64, reset: bool) -> bool {
    let rich = val(b + ls::KIND) == ls::RICH;
    if !rich && val(b + ls::KIND) != ls::APP {
        return false;
    }
    let payload = if reset {
        0
    } else {
        let day = if val(b + ls::ROLLOVER) == 1 {
            val(SAMPLE)
        } else {
            0
        };
        if day > DAY_MASK {
            return false;
        }
        if rich {
            WINDOW_TAG | (day << 20)
        } else {
            VERSION | (val(b + ls::TYPE) << 42) | (day << 20) | val(b + ls::VALUE)
        }
    };
    vault::store_script(
        id,
        DIGEST,
        payload,
        if rich && !reset { b + ls::VALUES } else { 0 },
    )
}

pub(super) fn publish(path: u64, size: u64, doc: u64, n: u64, b: u64) -> u64 {
    crate::net::digest(doc, n, DIGEST);
    let day = if val(b + ls::ROLLOVER) == 1 {
        val(SAMPLE)
    } else {
        0
    };
    if day > DAY_MASK {
        return 0;
    }
    fs::import_script(
        path,
        size,
        doc,
        n,
        DIGEST,
        WINDOW_TAG | (day << 20),
        b + ls::VALUES,
    )
}
