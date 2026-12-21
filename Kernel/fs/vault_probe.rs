//! Test mode runs only on a separate test boot. The normal monitor command
//! checks all large files without writing data or displaying their names.
use super::*;
use crate::text::fixtures;
const SIGNAL: u64 = 0xc300_c040;
const SAMPLE: u64 = 0xda00_0000;
const BYTES: u64 = (3 << 20) + 123;

fn pattern(p: u64, save: bool, len: u64) -> bool {
    let patch = b"AcrossBoundary!!" as *const _ as u64;
    let mut i = 0u64;
    while i < len {
        let v = if !save && i >= 65530 && i < 65546 {
            unsafe { byte(patch + i - 65530) }
        } else {
            (i * 73 + (i >> 12) + (i >> 17)) & 255
        };
        if save {
            unsafe {
                put(p + i, v);
            }
        } else if unsafe { byte(p + i) } != v {
            return false;
        }
        i = i + 1;
    }
    true
}

fn exercise(fresh: bool, len: u64) -> bool {
    let dir = fixtures::VAULT_DIR_RAW as *const _ as u64;
    let file = fixtures::VAULT_FILE_RAW as *const _ as u64;
    let patch = b"AcrossBoundary!!" as *const _ as u64;
    if fresh {
        let folder = create(ROOT, dir, fixtures::VAULT_DIR_LEN, true);
        if folder == 0 || !pattern(SAMPLE, true, len) {
            return false;
        }
        let f = import_file(folder, file, fixtures::VAULT_FILE_LEN, SAMPLE, len);
        if f == 0
            || import_file(folder, file, fixtures::VAULT_FILE_LEN, SAMPLE, len) != 0
            || import_file(
                ROOT,
                file,
                fixtures::VAULT_FILE_LEN,
                SAMPLE,
                vault::MAX_FILE + 1,
            ) != 0
            || !write_at(f, patch, 16, 65530)
            || write_at(f, SAMPLE, 8, len + 1)
            || write_file(f, patch, 16)
            || read_file(f, SAMPLE, 4096) != 4097
        {
            return false;
        }
        let dup = copy_to(f, ROOT, file, fixtures::VAULT_FILE_LEN);
        if dup == 0
            || read_at(dup, SAMPLE, len, 0) != len
            || !pattern(SAMPLE, false, len)
            || (len == vault::MAX_FILE
                && (!write_at(f, patch, 16, 65530)
                    || copy_to(f, folder, dir, fixtures::VAULT_DIR_LEN) != 0
                    || write_at(f, SAMPLE, 1, len)))
            || !remove(dup)
        {
            return false;
        }
    }
    let folder = item(ROOT, 0);
    let id = item(folder, 0);
    if folder == 0
        || id == 0
        || count(folder) != 1
        || size(id) != len
        || read_at(id, SAMPLE, 16, 65530) != 16
        || read_at(id, SAMPLE, 20, len - 5) != 5
        || read_at(id, SAMPLE, 1, len) != 0
    {
        return false;
    }
    vault::clear(SAMPLE, len);
    read_at(id, SAMPLE, len, 0) == len && pattern(SAMPLE, false, len)
}

fn check_all() -> bool {
    let mut id = 1u64;
    while id < LIMIT {
        let n = bulk_len(id);
        let mut i = 0u64;
        while i < n {
            let want = if n - i > 65536 { 65536 } else { n - i };
            if read_at(id, SAMPLE, want, i) != want {
                return false;
            }
            i = i + want;
        }
        id = id + 1;
    }
    true
}

pub fn probe_vault() {
    if !encrypted() {
        say!(b"VAULT OFFLINE\r\n\0");
        return;
    }
    let signal = unsafe { read(SIGNAL) };
    let len = if signal == 2 { vault::MAX_FILE } else { BYTES };
    if signal == 1 || signal == 2 {
        unsafe {
            write(SIGNAL, 0);
        }
        let fresh = count(ROOT) == 0;
        if !exercise(fresh, len) {
            say!(b"VAULT TEST DENIED\r\n\0");
        } else if fresh && signal == 2 {
            say!(b"VAULT WRITE PASS bytes=125829120\r\n\0");
        } else if signal == 2 {
            say!(b"VAULT READ PASS bytes=125829120\r\n\0");
        } else if fresh {
            say!(b"VAULT WRITE PASS bytes=3145851\r\n\0");
        } else {
            say!(b"VAULT READ PASS bytes=3145851\r\n\0");
        }
    } else if check_all() {
        say!(b"VAULT CHECK PASS\r\n\0");
    }
    vault::clear(SAMPLE, len);
}
