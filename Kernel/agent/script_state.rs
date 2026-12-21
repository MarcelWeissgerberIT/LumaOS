//! Persist only typed values from a validated app. The interpreter
//! rebuilds the display and condition from the matching Markdown source.
use super::*;
use crate::{lumadb as db, vault};

// Private CPU 0 scratch beyond the session and library projection.
const DIGEST: u64 = LIBRARY + ls::ITEMS + ls::MAX_ITEMS * ls::ITEM_SIZE;
const SAMPLE: u64 = DIGEST + 32;
// The script generator's last 256-byte label buffer ends here. An app
// record contains the local day and one complete, typed window snapshot.
const SNAPSHOT: u64 = SESSION + 3072;
const RECORD_BYTES: u64 = 8 + ls::STATE_BYTES;

// 20 bits fit any Int or Text selection. 22 bits hold the local day
// through year 9999. The high 22 bits carry the version and type.
const VERSION: u64 = 0x4c53_1000_0000_0000;
const WINDOW_TAG: u64 = VERSION | (3 << 42);
// The low 20 bits are unused in a regular window's metadata.
const DATABASE_SEED: u64 = 1;
const VALUE_MASK: u64 = 0x000f_ffff;
const DAY_MASK: u64 = 0x003f_ffff;

pub(super) fn database(b: u64) -> bool {
    val(b + ls::KIND) == ls::RICH && val(b + ls::DATABASE) == 1
}
pub(super) fn online() -> bool {
    db::status() == db::OK
}

// A write can be interrupted after publishing its first verified head.
// In that case callers need to reopen the volume to see the durable value.
pub(super) fn save_error(out: &mut Text, b: u64) {
    if !database(b) {
        out.msg(fly::LS_SAVE_FAILED);
    } else if !online() {
        out.msg(messages::DB_IO);
    } else if db::count() >= db::capacity() {
        out.msg(messages::DB_FULL);
    } else {
        out.msg(fly::LS_SAVE_FAILED);
    }
}

// Hash before EL0 receives the source page. RESTORE reuses the saved
// value without invoking a button or writing a new generation.
pub(super) fn prepare(id: u64, source: u64, n: u64, d: u64, resume: bool) -> bool {
    crate::net::digest(source, n, DIGEST);
    // This lookup is scoped by EL1 to the current file, lifetime and
    // source digest. No app-provided key can address another record.
    let local = db::app_read(id, DIGEST, SNAPSHOT);
    let valid = local <= 2 && (local != 1 || val(SNAPSHOT) <= DAY_MASK);
    let record = if local == 1 && valid {
        WINDOW_TAG | (val(SNAPSHOT) << 20)
    } else {
        // A fork's first state shares the LumaFS transaction that created
        // its Markdown. Reset or a changed digest masks only that seed.
        // A user who removes the declaration can still save a normal app.
        let prior = vault::load_script(id, DIGEST);
        if local != 0 && (prior >> 42) << 42 == WINDOW_TAG && prior & VALUE_MASK == DATABASE_SEED {
            0
        } else {
            prior
        }
    };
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
    } else if tag == WINDOW_TAG && resume {
        if local == 1 && valid {
            copy(d + ls::SAVED, SNAPSHOT + 8, ls::STATE_BYTES);
            put64(d + ls::HAS_STATE, 1);
        } else if vault::load_snapshot(id, d + ls::SAVED) {
            put64(d + ls::HAS_STATE, 1);
        }
    } else if (resume || val(d + ls::PRESS) != 0) && (number || text) {
        put64(d + ls::CURRENT, value);
        if resume {
            put64(d + ls::PRESS, ls::RESTORE);
        }
    }
    clear(SNAPSHOT, RECORD_BYTES);
    valid && online()
}

// The caller publishes this result to the UI only after a successful
// transaction. A DB reset appends a marker that restores the initializer.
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
    if database(b) {
        if reset {
            return db::app_write(id, DIGEST, 0);
        }
        put64(SNAPSHOT, (payload >> 20) & DAY_MASK);
        copy(SNAPSHOT + 8, b + ls::VALUES, ls::STATE_BYTES);
        let saved = db::app_write(id, DIGEST, SNAPSHOT);
        clear(SNAPSHOT, RECORD_BYTES);
        return saved;
    }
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
        WINDOW_TAG | (day << 20) | if database(b) { DATABASE_SEED } else { 0 },
        b + ls::VALUES,
    )
}
