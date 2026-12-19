//! Große Dateien nutzen 64-KiB-Blöcke mit unabhängigen Tags. ID, logische
//! Nummer und physische Nummer sind an jeden verschlüsselten Block gebunden.
//! Die gesamte Zuordnung liegt innerhalb der authentisierten Metadaten.
use super::*;

pub fn blocks_for(len: u64) -> u64 {
    if len <= 4096 {
        0
    } else {
        (len + BLOCK - 1) >> 16
    }
}
fn entry(phys: u64) -> u64 {
    MAP + phys * 64
}
fn lookup(id: u64, logical: u64) -> u64 {
    LOOKUP + ((id << 13) + logical) * 8
}

pub fn available(n: u64) -> bool {
    if n == 0 {
        return true;
    }
    if !mode() || n > blocks_count() {
        return false;
    }
    let mut free = 0u64;
    let mut i = 0u64;
    while i < blocks_count() {
        if get(entry(i)) == 0 {
            free = free + 1;
        }
        i = i + 1;
    }
    n <= free
}

// Erst die Grenzen und Eindeutigkeit aller Verweise prüfen. Die Anzahl
// muss genau den Dateilängen entsprechen. Es gibt keine dünnen Dateien.
pub(super) fn index() -> bool {
    clear(LOOKUP, 16 << 20);
    let mut count = 0u64;
    let mut i = 0u64;
    while i < blocks_count() {
        let r = entry(i);
        let id = get(r);
        let logical = get(r + 8);
        if id == 0 {
            if !zeros(r, 64) {
                return false;
            }
        } else {
            if id >= 256
                || get(r + 16) != i
                || logical >= blocks_for(lumafs::bulk_len(id))
                || get(lookup(id, logical)) != 0
            {
                return false;
            }
            set(lookup(id, logical), r);
            count = count + 1;
        }
        i = i + 1;
    }
    let mut expected = 0u64;
    i = 1;
    while i < 256 {
        expected = expected + blocks_for(lumafs::bulk_len(i));
        i = i + 1;
    }
    expected == count
}

fn release(id: u64, mut logical: u64, end: u64) {
    // Nur die Verweise der bisherigen Generation freigeben. Die neuen
    // Einträge sind erst nach commit() über lookup() erreichbar.
    while logical < end {
        let r = get(lookup(id, logical));
        if r == 0 {
            return;
        }
        clear(r, 64);
        logical = logical + 1;
    }
}

pub fn erase(id: u64) {
    release(id, 0, blocks_for(max_file()));
}

fn put_block(id: u64, logical: u64, next: &mut u64, src: u64, n: u64) -> bool {
    let dev = storage::device();
    while *next < blocks_count() && get(entry(*next)) != 0 {
        *next = *next + 1;
    }
    if *next == blocks_count() {
        return false;
    }
    let r = entry(*next);
    let at = DATA + *next * BLOCK;
    set(r, id);
    set(r + 8, logical);
    set(r + 16, *next);
    *next = *next + 1;
    clear(BUF, BLOCK);
    copy(BUF, src, n);
    nonce(r + 24)
        && crypto::seal(KEY, r + 24, r, 24, BUF, BLOCK, r + 48)
        && storage::io(dev, OUT, at, BLOCK, BUF)
        && storage::io(dev, IN, at, BLOCK, BUF + BLOCK)
        && equal(BUF, BUF + BLOCK, BLOCK)
}

// Neue Datei. Der Aufrufer prüft vorab, ob alle Blöcke frei sind.
pub fn store(id: u64, src: u64, len: u64) -> bool {
    if !mode() || id == 0 || id >= 256 || len <= 4096 || len > max_file() {
        return false;
    }
    let mut next = 0u64;
    let mut pos = 0u64;
    while pos < len {
        let n = if len - pos > BLOCK { BLOCK } else { len - pos };
        if !put_block(id, pos >> 16, &mut next, src + pos, n) {
            return false;
        }
        pos = pos + n;
    }
    true
}

// Ein Schreibzugriff ersetzt nur die berührten Blöcke. Der unveränderte
// Rest eines Teilblocks kommt aus der authentisierten alten Generation.
pub fn patch(id: u64, src: u64, n: u64, offset: u64) -> bool {
    let old = lumafs::bulk_len(id);
    if !mode() || old == 0 || offset > old || n == 0 || n > max_file() - offset {
        return false;
    }
    let mut next = 0u64;
    let mut pos = 0u64;
    while pos < n {
        let at = offset + pos;
        let inside = at & (BLOCK - 1);
        let start = at - inside;
        let amount = if n - pos > BLOCK - inside {
            BLOCK - inside
        } else {
            n - pos
        };
        clear(STAGE, BLOCK);
        if start < old {
            let previous = if old - start > BLOCK {
                BLOCK
            } else {
                old - start
            };
            if !load(id, STAGE, previous, start) {
                return false;
            }
        }
        copy(STAGE + inside, src + pos, amount);
        let ok = put_block(id, start >> 16, &mut next, STAGE, BLOCK);
        clear(STAGE, BLOCK);
        if !ok {
            return false;
        }
        pos = pos + amount;
    }
    release(id, offset >> 16, (offset + n + BLOCK - 1) >> 16);
    true
}

pub fn load(id: u64, dst: u64, n: u64, offset: u64) -> bool {
    if !mode() || id == 0 || id >= 256 || offset > max_file() || n > max_file() - offset {
        return false;
    }
    let dev = storage::device();
    let mut pos = 0u64;
    while pos < n {
        let logical = (offset + pos) >> 16;
        let inside = (offset + pos) & (BLOCK - 1);
        let count = if n - pos > BLOCK - inside {
            BLOCK - inside
        } else {
            n - pos
        };
        let r = get(lookup(id, logical));
        if r == 0
            || get(r) != id
            || get(r + 8) != logical
            || get(r + 16) >= blocks_count()
            || !storage::io(dev, IN, DATA + get(r + 16) * BLOCK, BLOCK, BUF)
            || !crypto::open(KEY, r + 24, r, 24, BUF, BLOCK, r + 48)
        {
            clear(dst, pos);
            clear(BUF, BLOCK);
            say!(b"VAULT DATA DENIED\r\n\0");
            return false;
        }
        copy(dst + pos, BUF + inside, count);
        clear(BUF, BLOCK);
        pos = pos + count;
    }
    true
}
