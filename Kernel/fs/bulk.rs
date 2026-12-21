//! Large files share the file browser's namespace and rules.
//! The 4 KiB Notes API must never overwrite them accidentally.
//! Only the kernel determines addresses and accessible buffer sizes.
use super::*;

pub fn encrypted() -> bool {
    storage::online() && vault::mode()
}

// The mapper needs lengths before making the drive available.
pub fn bulk_len(id: u64) -> u64 {
    if kind(id) == LARGE {
        length(id)
    } else {
        0
    }
}

// Success returns at most cap bytes. EOF returns 0.
// Errors return MAX, including invalid or damaged files.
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

// Publish the complete contents and new name together.
pub fn import_file(p: u64, src_name: u64, n: u64, src: u64, len: u64) -> u64 {
    publish(p, src_name, n, src, len, 0, 0, 0)
}

// Commit a checked app fork and its migrated state in the same generation.
pub fn import_script(
    src_name: u64,
    n: u64,
    src: u64,
    len: u64,
    digest: u64,
    payload: u64,
    values: u64,
) -> u64 {
    publish(0, src_name, n, src, len, digest, payload, values)
}
fn publish(
    p: u64,
    src_name: u64,
    n: u64,
    src: u64,
    len: u64,
    digest: u64,
    payload: u64,
    values: u64,
) -> u64 {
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
    if values != 0 {
        vault::stage_script(id, digest, payload, values);
    }
    if finish(id) {
        id
    } else {
        0
    }
}

// Overwrite ranges or append without creating holes. Reserve all blocks
// of the previous generation until publication.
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
