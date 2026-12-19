//! Große Dateien teilen den Namensraum und die Regeln des Dateimanagers.
//! Die 4-KiB-API der Notizen darf sie nicht versehentlich überschreiben.
//! Nur der Kernel bestimmt die Adressen und zugänglichen Puffergrößen.
use super::*;

pub fn encrypted() -> bool {
    storage::online() && vault::mode()
}

// Der Mapper benötigt die Längen bereits vor der Freigabe des Laufwerks.
pub fn bulk_len(id: u64) -> u64 {
    if kind(id) == LARGE {
        length(id)
    } else {
        0
    }
}

// Auf Erfolg werden höchstens cap Bytes geliefert. EOF ergibt 0.
// Ein Fehler ergibt MAX, auch bei einer ungültigen oder beschädigten Datei.
pub fn read_at(id: u64, dst: u64, cap: u64, offset: u64) -> u64 {
    if !storage::online() || (kind(id) != FILE && kind(id) != LARGE) || cap == MAX {
        return MAX;
    }
    let len = length(id);
    if offset >= len || cap == 0 {
        return 0;
    }
    let n = if cap < len - offset {
        cap
    } else {
        len - offset
    };
    if dst == 0 || dst > MAX - n {
        return MAX;
    }
    if kind(id) == FILE {
        vault::copy(dst, block(id) + offset, n);
    } else if !vault::load(id, dst, n, offset) {
        storage::abort();
        return MAX;
    }
    n
}

// Der vollständige Inhalt und der neue Name werden gemeinsam veröffentlicht.
pub fn import_file(p: u64, src_name: u64, n: u64, src: u64, len: u64) -> u64 {
    if !encrypted()
        || len > vault::max_file()
        || (len != 0 && src == 0)
        || src > MAX - len
        || !available(p, src_name, n, 0)
        || !vault::available(vault::blocks_for(len))
    {
        return 0;
    }
    let mut id = 1u64;
    while id < LIMIT && kind(id) != 0 {
        id = id + 1;
    }
    if id == LIMIT || !storage::begin() {
        return 0;
    }
    unsafe {
        write(row(id), if len <= CLUSTER { FILE } else { LARGE });
        write(row(id) + 8, p);
        write(row(id) + 16, len);
    }
    set_name(id, src_name, n);
    if len <= CLUSTER {
        vault::copy(block(id), src, len);
    } else if !vault::store(id, src, len) {
        storage::abort();
        return 0;
    }
    if finish(id) {
        id
    } else {
        0
    }
}

// Teilbereiche überschreiben oder anhängen, ohne Lücken anzulegen. Für die
// alte Generation sind alle Blöcke bis zur Veröffentlichung reserviert.
pub fn write_at(id: u64, src: u64, n: u64, offset: u64) -> bool {
    if !encrypted()
        || (kind(id) != FILE && kind(id) != LARGE)
        || offset > length(id)
        || n > vault::max_file() - offset
        || (n != 0 && src == 0)
        || src > MAX - n
    {
        return false;
    }
    if n == 0 {
        return true;
    }
    let old = length(id);
    let len = if old > offset + n { old } else { offset + n };
    if kind(id) == LARGE {
        let required = ((offset + n + 65535) >> 16) - (offset >> 16);
        if !vault::available(required) || !storage::begin() {
            return false;
        }
        if !vault::patch(id, src, n, offset) {
            storage::abort();
            return false;
        }
        unsafe {
            write(row(id) + 16, len);
        }
        return finish(id);
    }
    if !vault::available(vault::blocks_for(len)) {
        return false;
    }
    let tmp = vault::STAGE;
    if read_at(id, tmp, old, 0) != old {
        return false;
    }
    vault::copy(tmp + offset, src, n);
    let ok = if len <= CLUSTER {
        write_file(id, tmp, len)
    } else if !storage::begin() {
        false
    } else if !vault::store(id, tmp, len) {
        storage::abort();
        false
    } else {
        reset(block(id), CLUSTER);
        unsafe {
            write(row(id), LARGE);
            write(row(id) + 16, len);
        }
        finish(id)
    };
    vault::clear(tmp, len);
    ok
}

#[path = "vault_probe.rs"]
mod test;
pub use self::test::probe_vault;
