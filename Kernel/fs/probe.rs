//! The test writes only on an explicit boot signal from test_persistence.py.
//! In normal operation z displays only the number of top-level entries.
use super::*;
use crate::text::fixtures;

const TEST_FLAG: u64 = 0xc300_b000;
const BUF: u64 = storage::PROBE;
fn same(src: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if unsafe { byte(BUF + i) != byte(src + i) } {
            return false;
        }
        i = i + 1;
    }
    true
}
fn named(id: u64, src: u64, n: u64) -> bool {
    id != 0 && name(id, BUF, 15) == n && same(src, n)
}

fn exercise() -> bool {
    let text = fixtures::FS_CONTENT_RAW as *const _ as u64;
    let project = fixtures::FS_PROJECTS_RAW as *const _ as u64;
    let archive = fixtures::FS_ARCHIVE_RAW as *const _ as u64;
    let child = fixtures::FS_CHAPTER_RAW as *const _ as u64;
    let file = fixtures::FS_DOCUMENT_RAW as *const _ as u64;
    let empty = fixtures::FS_EMPTY_RAW as *const _ as u64;
    if count(ROOT) == 0 {
        let note = super::super::built_in_note();
        let a = create(ROOT, project, fixtures::FS_PROJECTS_LEN, true);
        let b = create(ROOT, b"TEMP" as *const _ as u64, 4, true);
        let f = create(ROOT, b"TEST" as *const _ as u64, 4, false);
        // Fill one cluster, return to an empty file and reuse the same slot.
        // The comparison covers all 4096 bytes.
        let mut i = 0u64;
        while i < CLUSTER {
            unsafe {
                put(BUF + i, 65 + (i & 15));
            }
            i = i + 1;
        }
        if !write_file(f, BUF, CLUSTER) {
            return false;
        }
        reset(BUF, CLUSTER);
        if read_file(f, BUF, CLUSTER) != CLUSTER {
            return false;
        }
        i = 0;
        while i < CLUSTER {
            if unsafe { byte(BUF + i) } != 65 + (i & 15) {
                return false;
            }
            i = i + 1;
        }
        // The fixed note stays reserved even with different capitalization.
        copy(BUF, note.name, note.len);
        unsafe {
            put(BUF, 110);
        }
        if a == 0
            || b == 0
            || f == 0
            || !write_file(f, 0, 0)
            || read_file(f, BUF, 1) != 0
            || !write_file(f, text, fixtures::FS_CONTENT_LEN)
            || !rename(f, file, fixtures::FS_DOCUMENT_LEN)
            || !move_to(f, b)
            || !rename(b, child, fixtures::FS_CHAPTER_LEN)
            || !move_to(b, a)
            || move_to(a, b)
            || copy_to(a, b, archive, fixtures::FS_ARCHIVE_LEN) != 0
            || remove(a)
            || create(
                ROOT,
                fixtures::FS_UPPERCASE_RAW as *const _ as u64,
                fixtures::FS_UPPERCASE_LEN,
                false,
            ) != 0
            || create(ROOT, BUF, note.len, false) != 0
            || rename(a, b"../oops" as *const _ as u64, 7)
            || create(ROOT, MAX, 2, true) != 0
            || create(ROOT, file, 16, false) != 0
            || write_file(a, text, fixtures::FS_CONTENT_LEN)
            || write_file(f, text, 4097)
            || write_file(f, MAX, 1)
            || name(MAX, BUF, 15) != 0
            || name(f, BUF, fixtures::FS_DOCUMENT_LEN - 1) != 0
            || size(f) != fixtures::FS_CONTENT_LEN
            || read_file(f, BUF, 13) != 4097
            || read_file(b, BUF, 4096) != 4097
            || !is_dir(ROOT)
            || parent(ROOT) != ROOT
            || remove(ROOT)
        {
            return false;
        }
        let other = copy_to(a, ROOT, archive, fixtures::FS_ARCHIVE_LEN);
        if other == 0 || !write_file(f, text, 5) {
            return false;
        }
        let trash = copy_to(f, ROOT, empty, fixtures::FS_EMPTY_LEN);
        if trash == 0
            || !remove(trash)
            || read_file(trash, BUF, 4096) != 4097
            || create(ROOT, empty, fixtures::FS_EMPTY_LEN, false) == 0
            || !super::super::save_note(b"LumaOS 0.4\n" as *const _ as u64, 11)
        {
            return false;
        }
    }
    let a = item(ROOT, 0);
    let b = item(a, 0);
    let f = item(b, 0);
    let c = item(ROOT, 1);
    let d = item(c, 0);
    let g = item(d, 0);
    let e = item(ROOT, 2);
    count(ROOT) == 3
        && item(ROOT, 3) == 0
        && named(a, project, fixtures::FS_PROJECTS_LEN)
        && named(c, archive, fixtures::FS_ARCHIVE_LEN)
        && named(b, child, fixtures::FS_CHAPTER_LEN)
        && named(d, child, fixtures::FS_CHAPTER_LEN)
        && named(f, file, fixtures::FS_DOCUMENT_LEN)
        && named(g, file, fixtures::FS_DOCUMENT_LEN)
        && f != g
        && b != d
        && parent(g) == d
        && parent(d) == c
        && parent(b) == a
        && parent(f) == b
        && named(e, empty, fixtures::FS_EMPTY_LEN)
        && !is_dir(e)
        && size(e) == 0
        && read_file(e, BUF, 4096) == 0
        && read_file(f, BUF, 5) == 5
        && same(text, 5)
        && read_file(g, BUF, fixtures::FS_CONTENT_LEN) == fixtures::FS_CONTENT_LEN
        && same(text, fixtures::FS_CONTENT_LEN)
}
pub fn probe_files() {
    if !storage::online() {
        say!(b"FILES OFFLINE\r\n\0");
    } else if unsafe { read(TEST_FLAG) } != 1 {
        say!(b"FILES USER count=\0");
        crate::hex(count(ROOT));
        crate::newline();
    } else {
        unsafe {
            write(TEST_FLAG, 0);
        }
        let fresh = count(ROOT) == 0;
        if super::super::load_note(BUF, 4096) != 11
            || !same(b"LumaOS 0.4\n" as *const _ as u64, 11)
            || !exercise()
        {
            say!(b"FILES TEST FAILED\r\n\0");
        } else if fresh {
            say!(b"FILES WRITE PASS\r\n\0");
        } else {
            say!(b"FILES READ PASS\r\n\0");
        }
    }
}
