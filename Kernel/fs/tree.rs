//! Bounded exFAT tree on CPU 0. Each change rebuilds directory entry
//! sets and the allocation table from the validated index.
//! Addresses depend only on the fixed layout and validated IDs.
use super::{copy, sums, STATE};
use crate::exfat::{self, put, upper, BITMAP};
use crate::memory::{byte, read, write};
use crate::storage::{self, CACHE, INDEX, PREFIX};
use crate::vault;

pub const ROOT: u64 = 0;
const LIMIT: u64 = 256;
const CHILDREN: u64 = 42;
const CLUSTER: u64 = 4096;
const FILE: u64 = 1;
const DIR: u64 = 2;
const LARGE: u64 = 3;
const EXT: u64 = STATE + 48;
const MAGIC: u64 = 0x35305346414d554c; // LUMAFS05
const TABLE: u64 = CACHE + INDEX;
const DATA: u64 = TABLE + LIMIT * 64;
const END: u64 = CACHE + PREFIX;
const HEAP: u64 = CACHE + BITMAP;
const ROOT_SET: u64 = CACHE + exfat::ROOT + 6 * 96;
const MAP: u64 = 0xc300_a000; // temporary source-to-destination mapping for copies
const MAX: u64 = 0xffff_ffff_ffff_ffff;

// One 64-byte record per ID. ID 0 stays zeroed and denotes USER.
fn row(id: u64) -> u64 {
    TABLE + id * 64
}
fn block(id: u64) -> u64 {
    DATA + id * CLUSTER
}
fn kind(id: u64) -> u64 {
    if id == ROOT {
        DIR
    } else if id >= LIMIT {
        0
    } else {
        unsafe { read(row(id)) }
    }
}
fn up(id: u64) -> u64 {
    unsafe { read(row(id) + 8) }
}
fn length(id: u64) -> u64 {
    unsafe { read(row(id) + 16) }
}
fn chars(id: u64) -> u64 {
    unsafe { read(row(id) + 24) }
}
fn title(id: u64) -> u64 {
    row(id) + 32
}
fn reset(p: u64, len: u64) {
    let mut i = 0u64;
    while i < len {
        unsafe {
            write(p + i, 0);
        }
        i = i + 8;
    }
}
fn zeros(p: u64, len: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        if unsafe { byte(p + i) } != 0 {
            return false;
        }
        i = i + 1;
    }
    true
}

fn valid_name(src: u64, n: u64) -> bool {
    if n == 0 || n > 15 || src == 0 || src > MAX - n {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = unsafe { byte(src + i) };
        if c < 32
            || c > 126
            || c == 34
            || c == 42
            || c == 47
            || c == 58
            || c == 60
            || c == 62
            || c == 63
            || c == 92
            || c == 124
            || (c == 32 && (i == 0 || i + 1 == n))
            || (c == 46 && i + 1 == n)
        {
            return false;
        }
        i = i + 1;
    }
    true
}

fn equal(lhs: u64, src: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if upper(unsafe { byte(lhs + i) }) != upper(unsafe { byte(src + i) }) {
            return false;
        }
        i = i + 1;
    }
    true
}

fn reserved(p: u64, src: u64, n: u64) -> bool {
    // Restore runs before storage goes online. Use the validated cache header.
    let note = super::note_name(unsafe { read(STATE) });
    p == ROOT && n == note.len && equal(note.name, src, n)
}
fn child_of(id: u64, p: u64) -> bool {
    kind(id) != 0 && up(id) == p
}
fn available(p: u64, src: u64, n: u64, except: u64) -> bool {
    if !valid_name(src, n) || !is_dir(p) || reserved(p, src, n) {
        return false;
    }
    let mut used = 0u64;
    let mut id = 1u64;
    while id < LIMIT {
        if id != except && child_of(id, p) {
            if chars(id) == n && equal(title(id), src, n) {
                return false;
            }
            used = used + 1;
        }
        id = id + 1;
    }
    used < CHILDREN
}

// At most 255 edges bound traversal even in an image with an indirect cycle.
fn below(mut id: u64, ancestor: u64) -> bool {
    let mut steps = 0u64;
    while id != ancestor {
        if id == ROOT || id >= LIMIT || steps >= LIMIT {
            return false;
        }
        id = up(id);
        steps = steps + 1;
    }
    true
}

pub fn count(p: u64) -> u64 {
    if !is_dir(p) || !storage::online() {
        return 0;
    }
    let mut found = 0u64;
    let mut id = 1u64;
    while id < LIMIT {
        if child_of(id, p) {
            found = found + 1;
        }
        id = id + 1;
    }
    found
}

pub fn item(p: u64, mut index: u64) -> u64 {
    if !is_dir(p) || !storage::online() || index >= CHILDREN {
        return 0;
    }
    let mut id = 1u64;
    while id < LIMIT {
        if child_of(id, p) {
            if index == 0 {
                return id;
            }
            index = index - 1;
        }
        id = id + 1;
    }
    0
}
pub fn is_dir(id: u64) -> bool {
    id == ROOT || (storage::online() && kind(id) == DIR)
}
pub fn parent(id: u64) -> u64 {
    if !storage::online() || id == ROOT || kind(id) == 0 {
        ROOT
    } else {
        up(id)
    }
}
pub fn size(id: u64) -> u64 {
    if storage::online() && (kind(id) == FILE || kind(id) == LARGE) {
        length(id)
    } else {
        0
    }
}
pub fn name(id: u64, dst: u64, cap: u64) -> u64 {
    if !storage::online() || id == ROOT || kind(id) == 0 || dst == 0 {
        return 0;
    }
    let n = chars(id);
    if n == 0 || n > 15 || n > cap || dst > MAX - n {
        return 0;
    }
    copy(dst, title(id), n);
    n
}

pub fn read_file(id: u64, dst: u64, cap: u64) -> u64 {
    if !storage::online() || kind(id) != FILE || dst == 0 {
        return CLUSTER + 1;
    }
    let n = length(id);
    if n > cap || n > CLUSTER || dst > MAX - n {
        return CLUSTER + 1;
    }
    copy(dst, block(id), n);
    n
}

// The full remainder of the system cluster must match the generated
// template. Legacy LUMAST04 remains valid for the note.
pub(super) fn prepare(header: u64, blank: bool) -> bool {
    if !blank {
        let marker = unsafe { read(header + 48) };
        if marker != 0 && marker != MAGIC {
            return false;
        }
        copy(EXT, header + 48, 24);
    }
    true
}

pub fn restore() -> bool {
    if unsafe { read(EXT) } == 0 {
        return zeros(EXT, 24) && zeros(TABLE, END - TABLE);
    }
    if !sums(TABLE, END - TABLE, EXT + 8, false) || !zeros(TABLE, 64) {
        return false;
    }
    let mut id = 1u64;
    while id < LIMIT {
        let t = kind(id);
        if t == 0 {
            if !zeros(row(id), 64) || !zeros(block(id), CLUSTER) {
                return false;
            }
        } else {
            let n = chars(id);
            let len = length(id);
            if (t != DIR && t != FILE && t != LARGE)
                || (t != LARGE && len > CLUSTER)
                || (t == LARGE
                    && (!vault::mode()
                        || vault::importing()
                        || len <= CLUSTER
                        || len > vault::max_file()
                        || !zeros(block(id), CLUSTER)))
                || (t == DIR && len != 0)
                || kind(up(id)) != DIR
                || !valid_name(title(id), n)
                || reserved(up(id), title(id), n)
                || !zeros(title(id) + n, 32 - n)
                || (t == FILE && !zeros(block(id) + len, CLUSTER - len))
            {
                return false;
            }
        }
        id = id + 1;
    }
    // All names, types and parents are now ready for cross-checks.
    id = 1;
    while id < LIMIT {
        if kind(id) != 0 {
            if !below(id, ROOT) {
                return false;
            }
            let mut j = 1u64;
            let mut siblings = 0u64;
            while j < LIMIT {
                if child_of(j, up(id)) {
                    if j < id && chars(j) == chars(id) && equal(title(j), title(id), chars(id)) {
                        return false;
                    }
                    siblings = siblings + 1;
                }
                j = j + 1;
            }
            if siblings > CHILDREN {
                return false;
            }
        }
        id = id + 1;
    }
    // The subsequent comparison in storage::mount also checks the rebuilt
    // exFAT directories against every byte read from the medium.
    render();
    true
}

fn mark(p: u64, allocated: bool) {
    let bit = (p - HEAP) >> 12;
    let addr = HEAP + (bit >> 3);
    let mask = 1u64 << (bit & 7);
    unsafe {
        let before = byte(addr);
        put(
            addr,
            if allocated {
                before | mask
            } else {
                before & (255 - mask)
            },
        );
    }
}
fn render() {
    // Four index clusters and USER extend the fixed root from entry set six.
    exfat::entry(
        ROOT_SET,
        b"FILES.IDX" as *const _ as u64,
        9,
        2 + ((TABLE - HEAP) >> 12),
        DATA - TABLE,
        false,
    );
    exfat::entry(
        ROOT_SET + 96,
        b"USER" as *const _ as u64,
        4,
        2 + ((DATA - HEAP) >> 12),
        CLUSTER,
        true,
    );
    let mut p = TABLE;
    while p < DATA {
        mark(p, true);
        p = p + CLUSTER;
    }
    let mut used = (DATA - HEAP) >> 12;
    let mut id = 0u64;
    while id < LIMIT {
        let t = kind(id);
        let occupied = t == DIR || (t == FILE && length(id) > 0);
        mark(block(id), occupied);
        if occupied {
            used = used + 1;
        }
        if t == DIR {
            reset(block(id), CLUSTER);
            let mut j = 1u64;
            let mut at = block(id);
            while j < LIMIT {
                if child_of(j, id) {
                    let dir = kind(j) == DIR;
                    // The exFAT profile remains an in-memory auxiliary index.
                    // Large files use only vault data blocks.
                    let len = if dir {
                        CLUSTER
                    } else if kind(j) == LARGE {
                        0
                    } else {
                        length(j)
                    };
                    exfat::entry(
                        at,
                        title(j),
                        chars(j),
                        2 + ((block(j) - HEAP) >> 12),
                        len,
                        dir,
                    );
                    at = at + 96;
                }
                j = j + 1;
            }
        }
        id = id + 1;
    }
    unsafe {
        put(CACHE + 112, exfat::percent(used));
        write(EXT, MAGIC);
    }
    sums(TABLE, END - TABLE, EXT + 8, true);
}
// Revisions track changes during this session. On an encrypted volume
// node lifetimes survive reboot. Classic exFAT keeps them in RAM.
const CHANGE: u64 = 0xce00_1000;
const LIFE: u64 = 0xce00_2000;
pub fn revision(id: u64) -> u64 {
    if id >= LIMIT {
        0
    } else {
        unsafe { read(CHANGE + id * 8) }
    }
}
pub fn generation(id: u64) -> u64 {
    if id >= LIMIT {
        0
    } else if encrypted() {
        vault::lifetime(id)
    } else {
        unsafe { read(LIFE + id * 8) }
    }
}
fn mark_change(mut id: u64) {
    let mut i = 0u64;
    while i < LIMIT && id < LIMIT {
        unsafe {
            write(CHANGE + id * 8, revision(id) + 1);
        }
        if id == ROOT {
            break;
        }
        id = up(id);
        i = i + 1;
    }
}
fn finish(id: u64) -> bool {
    render();
    if !storage::commit(true) {
        return false;
    }
    mark_change(id);
    true
}
// Limit automatic copying to a small working directory.
pub fn watchable(id: u64) -> bool {
    if !encrypted() || id == ROOT || kind(id) == 0 {
        return false;
    }
    let mut bytes = 0u64;
    let mut count = 0u64;
    let mut i = 1u64;
    while i < LIMIT {
        if kind(i) != 0 && below(i, id) {
            bytes = bytes + length(i);
            count = count + 1;
        }
        i = i + 1;
    }
    count <= 32 && bytes <= 8388608
}

// Reserve no space here. The agent serializes its short plan on CPU 0.
// Check every destination before publishing even the first document.
pub fn fits_project(id: u64, entries: u64, bytes: u64, backup: bool) -> bool {
    if !encrypted()
        || !is_dir(id)
        || entries > CHILDREN
        || count(ROOT) + (if id == 0 || backup { 1 } else { 0 }) > CHILDREN
        || (id != 0 && count(id) + entries > CHILDREN)
    {
        return false;
    }
    let mut free = 0u64;
    let mut nodes = 0u64;
    let mut size = bytes;
    let mut blocks = 0u64;
    let mut i = 1u64;
    while i < LIMIT {
        if kind(i) == 0 {
            free = free + 1;
        } else if backup && below(i, id) {
            nodes = nodes + 1;
            size = size + length(i);
            blocks = blocks + vault::blocks_for(bulk_len(i));
        }
        i = i + 1;
    }
    if backup {
        id != 0
            && nodes + entries <= 32
            && size <= 8388608
            && free >= nodes + entries * 2
            && vault::available(blocks)
    } else {
        free >= entries + (if id == 0 { 1 } else { 0 })
    }
}

fn set_name(id: u64, src: u64, n: u64) {
    unsafe {
        write(row(id) + 24, n);
    }
    reset(title(id), 32);
    copy(title(id), src, n);
}

pub fn create(p: u64, src: u64, n: u64, dir: bool) -> u64 {
    if !storage::online() || !available(p, src, n, 0) {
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
        write(row(id), if dir { DIR } else { FILE });
        write(row(id) + 8, p);
    }
    set_name(id, src, n);
    if finish(id) {
        id
    } else {
        0
    }
}

pub fn write_file(id: u64, src: u64, n: u64) -> bool {
    if !storage::online()
        || kind(id) != FILE
        || n > CLUSTER
        || (n > 0 && src == 0)
        || src > MAX - n
        || !storage::begin()
    {
        return false;
    }
    reset(block(id), CLUSTER);
    copy(block(id), src, n);
    unsafe {
        write(row(id) + 16, n);
    }
    finish(id)
}

pub fn remove(id: u64) -> bool {
    if !storage::online() || id == ROOT || kind(id) == 0 || count(id) != 0 || !storage::begin() {
        return false;
    }
    // Retire the ID in the same commit that frees the directory slot.
    let durable = encrypted();
    if durable && !vault::retire(id) {
        return false;
    }
    let old = up(id);
    if kind(id) == LARGE {
        vault::erase(id);
    }
    reset(row(id), 64);
    reset(block(id), CLUSTER);
    if !finish(old) {
        return false;
    }
    if !durable {
        unsafe {
            write(LIFE + id * 8, generation(id) + 1);
        }
    }
    true
}

pub fn rename(id: u64, src: u64, n: u64) -> bool {
    if !storage::online()
        || id == ROOT
        || kind(id) == 0
        || !available(up(id), src, n, id)
        || !storage::begin()
    {
        return false;
    }
    set_name(id, src, n);
    finish(id)
}

pub fn move_to(id: u64, p: u64) -> bool {
    if !storage::online()
        || id == ROOT
        || kind(id) == 0
        || !available(p, title(id), chars(id), id)
        || below(p, id)
        || !storage::begin()
    {
        return false;
    }
    let old = up(id);
    unsafe {
        write(row(id) + 8, p);
    }
    if !finish(id) {
        return false;
    }
    mark_change(old);
    true
}

fn mapped(id: u64) -> u64 {
    unsafe { read(MAP + id * 8) }
}
pub fn copy_to(id: u64, p: u64, src: u64, n: u64) -> u64 {
    if !storage::online() || id == ROOT || kind(id) == 0 || !available(p, src, n, 0) || below(p, id)
    {
        return 0;
    }
    // Check space for the entire subtree before making any changes.
    // The mapping is independent of the order of parents and children.
    reset(MAP, LIMIT * 8);
    let mut next = 1u64;
    let mut required = 0u64;
    let mut i = 1u64;
    while i < LIMIT {
        if kind(i) != 0 && below(i, id) {
            required = required + vault::blocks_for(bulk_len(i));
            while next < LIMIT && kind(next) != 0 {
                next = next + 1;
            }
            if next == LIMIT {
                return 0;
            }
            unsafe {
                write(MAP + i * 8, next);
            }
            next = next + 1;
        }
        i = i + 1;
    }
    if !vault::available(required) || !storage::begin() {
        return 0;
    }
    i = 1;
    while i < LIMIT {
        let dest = mapped(i);
        if dest != 0 {
            unsafe {
                write(row(dest), kind(i));
                write(row(dest) + 8, if i == id { p } else { mapped(up(i)) });
                write(row(dest) + 16, length(i));
            }
            if i == id {
                set_name(dest, src, n);
            } else {
                set_name(dest, title(i), chars(i));
            }
            if kind(i) == FILE {
                copy(block(dest), block(i), length(i));
            } else if kind(i) == LARGE {
                let n = length(i);
                let ok = vault::load(i, vault::STAGE, n, 0) && vault::store(dest, vault::STAGE, n);
                vault::clear(vault::STAGE, n);
                if !ok {
                    storage::abort();
                    return 0;
                }
            }
        }
        i = i + 1;
    }
    if finish(mapped(id)) {
        mapped(id)
    } else {
        0
    }
}

#[path = "probe.rs"]
mod probe;
pub use self::probe::probe_files;

#[path = "bulk.rs"]
mod bulk;
pub use self::bulk::*;

// CPU 0 serializes all mutations. Reserve the folder ID by inspection
// so the journal can name its exact lifetime before the single commit.
pub fn project_slot() -> u64 {
    let mut id = 1u64;
    while id < LIMIT && kind(id) != 0 {
        id = id + 1;
    }
    if id < LIMIT {
        id
    } else {
        0
    }
}

// Check names, collisions and free slots before touching the directory.
// Publish all files, their folder and the optional Git baseline together.
pub fn publish_project(
    folder: u64,
    name: u64,
    n: u64,
    path: u64,
    k: u64,
    header: u64,
    files: u64,
) -> u64 {
    let stride = crate::project::STRIDE;
    if !encrypted()
        || folder == 0
        || folder != project_slot()
        || !crate::project::header(header, folder)
        || files == 0
        || files > crate::project::LIMIT
        || count(ROOT) > CHILDREN - 2
        || !available(ROOT, name, n, 0)
        || !available(ROOT, path, k, 0)
        || (n == k && equal(name, path, k))
    {
        return 0;
    }
    let base = unsafe { read(header + 24) };
    if base != 0 && base != files {
        return 0;
    }
    let log_size = 64 + base * stride;
    if !vault::available(vault::blocks_for(log_size)) {
        return 0;
    }
    let mut i = 0u64;
    let mut id = folder + 1;
    let mut first = 0u64;
    while i <= files {
        while id < LIMIT && kind(id) != 0 {
            id = id + 1;
        }
        if id == LIMIT {
            return 0;
        }
        if i < files {
            let r = header + 64 + i * stride;
            let m = unsafe { read(r + 16) };
            if !valid_name(r + 48, m) || (unsafe { read(r + 24) }) > CLUSTER {
                return 0;
            }
            let mut j = 0u64;
            while j < i {
                let t = header + 64 + j * stride;
                if m == (unsafe { read(t + 16) }) && equal(r + 48, t + 48, m) {
                    return 0;
                }
                j = j + 1;
            }
            if i == 0 {
                first = id;
            }
        }
        id = id + 1;
        i = i + 1;
    }
    if !storage::begin() {
        return 0;
    }
    unsafe {
        write(row(folder), DIR);
    }
    set_name(folder, name, n);
    i = 0;
    id = first;
    while i <= files {
        while id < LIMIT && kind(id) != 0 {
            id = id + 1;
        }
        let log = i == files;
        let r = header + 64 + i * stride;
        let size = if log {
            log_size
        } else {
            unsafe { read(r + 24) }
        };
        unsafe {
            write(row(id), if size > CLUSTER { LARGE } else { FILE });
            write(row(id) + 8, if log { ROOT } else { folder });
            write(row(id) + 16, size);
        }
        if log {
            set_name(id, path, k);
        } else {
            set_name(id, r + 48, unsafe { read(r + 16) });
        }
        let data = if log { header } else { r + 128 };
        if size <= CLUSTER {
            copy(block(id), data, size);
        } else if !vault::store(id, data, size) {
            storage::abort();
            return 0;
        }
        i = i + 1;
        id = id + 1;
    }
    if finish(folder) {
        first
    } else {
        0
    }
}
