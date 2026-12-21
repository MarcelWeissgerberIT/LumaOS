//! Explicit Luma Code projects. Ordinary directories never implicitly
//! become repositories. Journal names bind to the directory lifetime.
//! A pull imports a working tree plus its actual Git parent, without
//! making the caller's archive into a trusted journal.
use crate::{
    lumafs as fs,
    memory::{byte, put, read, write},
    paint::div,
    vault::{clear, copy},
};
pub const STRIDE: u64 = 4224;
pub const LIMIT: u64 = 8;
pub const MAGIC: u64 = 0x31304443414d554c;
const STAGE: u64 = 0xce3d0000;

fn word(p: u64) -> u64 {
    unsafe { read(p) }
}
fn set(p: u64, x: u64) {
    unsafe { write(p, x) }
}
fn get(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn ch(p: u64, x: u64) {
    unsafe { put(p, x) }
}

pub fn leaf(p: u64, n: u64) -> bool {
    if n == 0 || n > 15 || get(p + n - 1) == 46 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = get(p + i);
        if !((c >= 48 && c <= 57)
            || ((c | 32) >= 97 && (c | 32) <= 122)
            || (i > 0 && (c == 45 || c == 46 || c == 95)))
        {
            return false;
        }
        i = i + 1;
    }
    true
}
pub fn text(p: u64, n: u64) -> bool {
    if n > 4096 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = get(p + i);
        if c < 128 {
            if (c < 32 && c != 9 && c != 10 && c != 13) || c == 127 {
                return false;
            }
            i = i + 1;
        } else {
            let scalar = crate::utf8::decode(p + i, n - i);
            if scalar.len == 1 || scalar.code < 160 {
                return false;
            }
            i = i + scalar.len;
        }
    }
    true
}
pub fn name_len(p: u64) -> u64 {
    let mut n = 0u64;
    while n < 16 && get(p + n) != 0 {
        n = n + 1;
    }
    if leaf(p, n) {
        n
    } else {
        0
    }
}
fn digits(p: u64, value: u64) -> u64 {
    let mut x = value;
    let mut n = 1u64;
    while x >= 10 {
        n = n + 1;
        x = div(x, 10);
    }
    let mut i = n;
    x = value;
    while i != 0 {
        i = i - 1;
        let q = div(x, 10);
        ch(p + i, 48 + x - q * 10);
        x = q;
    }
    n
}
// The caller reserves 32 bytes including room for an oversized generation.
pub fn journal(p: u64, id: u64) -> u64 {
    ch(p, 80);
    let mut n = 1 + digits(p + 1, id);
    ch(p + n, 45);
    n = n + 1 + digits(p + n + 1, fs::generation(id));
    if n > 12 {
        return 0;
    }
    copy(p + n, b".lg" as *const _ as u64, 3);
    n + 3
}
pub fn has_parent(header: u64) -> bool {
    let mut i = 0u64;
    while i < 20 {
        if get(header + 32 + i) != 0 {
            return true;
        }
        i = i + 1;
    }
    false
}
pub fn header(h: u64, folder: u64) -> bool {
    word(h) == MAGIC
        && word(h + 8) == folder
        && word(h + 16) == fs::generation(folder)
        && word(h + 24) <= LIMIT
        && (if word(h + 24) != 0 {
            has_parent(h)
        } else {
            !has_parent(h)
        })
}
fn starter<const N: usize>(first: u64, source: &[u8; N]) {
    set(first + 16, 7);
    set(first + 24, N as u64);
    copy(first + 48, b"main.rs" as *const _ as u64, 7);
    copy(first + 128, source as *const _ as u64, N as u64);
}
fn create(name: u64, n: u64, archive: u64, len: u64) -> u64 {
    if !leaf(name, n) || !fs::encrypted() {
        return 0;
    }
    let folder = fs::project_slot();
    let path = STAGE + 64 + LIMIT * STRIDE;
    if folder == 0 {
        return 0;
    }
    let k = journal(path, folder);
    if k == 0 {
        return 0;
    }
    set(STAGE, MAGIC);
    set(STAGE + 8, folder);
    set(STAGE + 16, fs::generation(folder));
    let first = STAGE + 64;
    let mut count = 1u64;
    if archive == 0 {
        starter(first, b"fn main() {\n    println!(\"Hello, LumaOS!\");\n}\n");
    } else {
        if len < 64 || word(archive) != 0x31304a50414d554c {
            return 0;
        }
        count = word(archive + 8);
        if count == 0 || count > LIMIT || len != 64 + count * STRIDE {
            return 0;
        }
        set(STAGE + 24, count);
        copy(STAGE + 32, archive + 16, 20);
        if !has_parent(STAGE) {
            return 0;
        }
        let mut i = 0u64;
        while i < count {
            let r = archive + 64 + i * STRIDE;
            let file = first + i * STRIDE;
            let m = name_len(r + 32);
            let size = word(r + 16);
            if m == 0 || !text(r + 128, size) {
                return 0;
            }
            set(file, count);
            set(file + 16, m);
            set(file + 24, size);
            copy(file + 48, r + 32, m);
            copy(file + 128, r + 128, size);
            i = i + 1;
        }
    }
    fs::publish_project(folder, name, n, path, k, STAGE, count)
}
pub fn import(name: u64, n: u64, archive: u64, len: u64) -> u64 {
    clear(STAGE, 64 + LIMIT * STRIDE + 32);
    let file = create(name, n, archive, len);
    clear(STAGE, 64 + LIMIT * STRIDE + 32);
    file
}
