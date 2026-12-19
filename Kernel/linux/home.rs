//! Flüchtiges /home/luma eines einzelnen Prozesses. Die ABI löscht den
//! gesamten Bereich vor und nach jedem Lauf. Nur die CPU 0 greift darauf zu.
use super::{abi, error, get, set};
use crate::memory::{read, write};

const EXE: u64 = 0xcf120000;
const BASE: u64 = 0xcf121000;
const PATH: u64 = BASE + 1024;
const TARGET: u64 = PATH + 512;
const TMP: u64 = TARGET + 512;
const ROOT: u64 = BASE + 4096;
const DATA: u64 = BASE + 16384;
const DIR: u64 = 0o40000;
const FILE: u64 = 0o100000;
const LINK: u64 = 0o120000;
const INT: u64 = 0xffffffff;

fn r(p: u64) -> u64 {
    unsafe { read(p) }
}
fn w(p: u64, n: u64) {
    unsafe { write(p, n) }
}
fn clear(p: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        w(p + i, 0);
        i = i + 8;
    }
}
fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        set(dst + i, get(src + i));
        i = i + 1;
    }
}
fn equal(p: u64, q: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(p + i) != get(q + i) {
            return false;
        }
        if get(p + i) == 0 {
            return true;
        }
        i = i + 1;
    }
    true
}
fn path(t: u64, p: u64, dst: u64) -> u64 {
    let mut i = 0u64;
    while i < 256 {
        if p >= 0x40000000 || !abi::valid(t, p + i, 1, false) {
            return error(14);
        }
        let c = abi::load(t, p + i, 1);
        set(dst + i, c);
        if c == 0 {
            return 0;
        }
        i = i + 1;
    }
    error(36)
}
// 13 offene Dateien. Je 64 Byte für Knoten, Position, Status, CLOEXEC, flock.
fn slot(fd: u64) -> u64 {
    BASE + 64 * fd
}
fn handle(fd: u64) -> u64 {
    if fd >= 3 && fd <= 15 && r(slot(fd)) != 0 {
        slot(fd)
    } else {
        0
    }
}
fn data(node: u64) -> u64 {
    DATA + ((node - ROOT) << 4)
}
fn kind(node: u64) -> u64 {
    r(node) & 0o170000
}
fn inode(node: u64) -> u64 {
    1 + ((node - ROOT) >> 8)
}

// Je 256 Byte pro Knoten. Die Verweise auf Eltern bleiben innerhalb dieses
// Baums. Nur beim letzten Bestandteil darf ein neuer Knoten entstehen.
fn resolve(at: u64, create: u64, exclusive: bool) -> u64 {
    let mut dir = ROOT;
    let mut p = PATH;
    if get(p) == 0 {
        return error(2);
    }
    if get(p) == 47 {
        if !equal(p, b"/home/luma" as *const _ as u64, 10)
            || (get(p + 10) != 0 && get(p + 10) != 47)
        {
            return error(2);
        }
        p = p + 10;
    } else if at != 0xffffff9c {
        let f = handle(at);
        if f == 0 {
            return error(9);
        }
        dir = r(f);
    }
    loop {
        if kind(dir) == LINK {
            return error(40);
        }
        if kind(dir) != DIR {
            return error(20);
        }
        while get(p) == 47 {
            p = p + 1;
        }
        if get(p) == 0 {
            return if exclusive { error(17) } else { dir };
        }
        if r(dir) & 0o100 == 0 {
            return error(13);
        }
        let start = p;
        while get(p) != 0 && get(p) != 47 {
            p = p + 1;
        }
        let len = p - start;
        if len > 223 {
            return error(36);
        }
        if get(start) == 46 {
            if len == 1 {
                continue;
            }
            if len == 2 && get(start + 1) == 46 {
                if dir == ROOT {
                    return error(13);
                }
                dir = r(dir + 8);
                continue;
            }
        }
        let mut node = ROOT + 256;
        while node < DATA && r(node) != 0 {
            if r(node + 8) == dir && r(node + 24) == len && equal(start, node + 32, len) {
                break;
            }
            node = node + 256;
        }
        if node == DATA || r(node) == 0 {
            if get(p) == 47 && create & 0o170000 == DIR {
                while get(p) == 47 {
                    p = p + 1;
                }
            }
            if create == 0 || get(p) != 0 {
                return error(2);
            }
            if r(dir) & 0o200 == 0 {
                return error(13);
            }
            if node == DATA {
                return error(28);
            }
            w(node, create);
            w(node + 8, dir);
            w(node + 24, len);
            copy(node + 32, start, len);
            return node;
        }
        if get(p) == 0 {
            return if exclusive { error(17) } else { node };
        }
        dir = node;
    }
}

fn open(at: u64, flags: u64, mode: u64) -> u64 {
    let access = flags & 3;
    let create = flags & 64 != 0;
    let directory = flags & 0x4000 != 0;
    if flags & 0xacec3 != flags
        || access == 3
        || (directory && create)
        || (flags & 512 != 0 && access == 0)
    {
        return error(22);
    }
    let mut fd = 3u64;
    while fd <= 15 && handle(fd) != 0 {
        fd = fd + 1;
    }
    if fd > 15 {
        return error(24);
    }
    let mut node = resolve(at, 0, false);
    let new = node == error(2) && create;
    if new {
        node = resolve(at, FILE | (mode & 0o700), true);
    } else if node < DATA && create && flags & 128 != 0 {
        return error(17);
    }
    if node >= DATA {
        return node;
    }
    if kind(node) == LINK {
        return error(40);
    }
    if directory && kind(node) != DIR {
        return error(20);
    }
    if kind(node) == DIR && access != 0 {
        return error(21);
    }
    if !new && ((access != 1 && r(node) & 0o400 == 0) || (access != 0 && r(node) & 0o200 == 0)) {
        return error(13);
    }
    if flags & 512 != 0 {
        clear(data(node), 4096);
        w(node + 16, 0);
    }
    let f = slot(fd);
    w(f, node);
    w(f + 8, 0);
    w(f + 16, flags & 0x2cc03);
    w(f + 24, flags >> 19);
    w(f + 32, 0);
    fd
}

fn stat(t: u64, p: u64, node: u64) -> u64 {
    clear(TMP, 128);
    w(TMP, 1);
    w(TMP + 8, inode(node));
    w(TMP + 16, r(node) | (1u64 << 32));
    w(TMP + 24, 1000 | (1000u64 << 32));
    w(TMP + 48, r(node + 16));
    w(TMP + 56, 4096);
    w(TMP + 64, (r(node + 16) + 511) >> 9);
    if abi::transfer(t, p, TMP, 128, true) {
        0
    } else {
        error(14)
    }
}

fn list(t: u64, f: u64, p: u64, n: u64) -> u64 {
    let dir = r(f);
    if kind(dir) != DIR {
        return error(20);
    }
    let mut i = r(f + 8);
    let mut used = 0u64;
    while i < 49 {
        let node = if i == 0 {
            dir
        } else if i == 1 {
            r(dir + 8)
        } else {
            ROOT + (i - 1) * 256
        };
        if i > 1 && (r(node) == 0 || r(node + 8) != dir) {
            i = i + 1;
            continue;
        }
        let len = if i < 2 { i + 1 } else { r(node + 24) };
        let bytes = ((27 + len) >> 3) << 3;
        if bytes > n - used {
            return if used == 0 { error(22) } else { used };
        }
        clear(TMP, bytes);
        w(TMP, inode(node));
        w(TMP + 8, i + 1);
        w(TMP + 16, bytes | ((kind(node) >> 12) << 16));
        if i < 2 {
            set(TMP + 19, 46);
            if i == 1 {
                set(TMP + 20, 46);
            }
        } else {
            copy(TMP + 19, node + 32, len);
        }
        if p >= 0x40000000 || !abi::transfer(t, p + used, TMP, bytes, true) {
            return if used == 0 { error(14) } else { used };
        }
        i = i + 1;
        used = used + bytes;
        w(f + 8, i);
    }
    used
}

fn file(nr: u64, t: u64, fd: u64, p: u64, n: u64) -> u64 {
    let f = handle(fd);
    if f == 0 {
        return error(9);
    }
    let node = r(f);
    let size = r(node + 16);
    let flags = r(f + 16);
    let mut pos = r(f + 8);
    match nr {
        25 => {
            return match p {
                1 => r(f + 24),
                2 => {
                    w(f + 24, n & 1);
                    0
                }
                3 => flags,
                4 => {
                    if n & 0x2cc03 != n {
                        return error(22);
                    }
                    w(f + 16, (flags & 0x2c003) | (n & 0xc00));
                    0
                }
                _ => error(22),
            }
        }
        32 => {
            let lock = p & 3;
            if p == 8 || p == 12 {
                w(f + 32, 0);
                return 0;
            }
            if p > 7 || lock == 0 || lock == 3 {
                return error(22);
            }
            let mut other = slot(3);
            while other < slot(16) {
                let held = r(other + 32);
                if other != f && r(other) == node && held != 0 && (held == 2 || lock == 2) {
                    return error(11);
                }
                other = other + 64;
            }
            w(f + 32, lock);
            return 0;
        }
        57 => {
            w(f, 0);
            return 0;
        }
        61 => return list(t, f, p, n),
        62 => {
            let base = match n {
                0 => 0,
                1 => pos,
                2 => size,
                _ => return error(22),
            };
            if p >> 63 != 0 {
                let back = (0xffffffffffffffff - p) + 1;
                if back > base {
                    return error(22);
                }
                pos = base - back;
            } else {
                if p > 4096 - base {
                    return error(22);
                }
                pos = base + p;
            }
            if kind(node) == DIR && pos > 49 {
                return error(22);
            }
            w(f + 8, pos);
            return pos;
        }
        80 => return stat(t, p, node),
        63 | 64 => {}
        _ => return error(38),
    }
    if kind(node) != FILE {
        return error(21);
    }
    let output = nr == 63;
    if (output && flags & 3 == 1) || (!output && flags & 3 == 0) {
        return error(9);
    }
    if n == 0 {
        return 0;
    }
    if !output && flags & 1024 != 0 {
        pos = size;
    }
    let end = if output { size } else { 4096 };
    if pos >= end {
        return if output { 0 } else { error(27) };
    }
    let len = if n < end - pos { n } else { end - pos };
    if !abi::transfer(t, p, data(node) + pos, len, output) {
        return error(14);
    }
    w(f + 8, pos + len);
    if !output && pos + len > size {
        w(node + 16, pos + len);
    }
    len
}

fn link(t: u64, at: u64, p: u64, cap: u64) -> u64 {
    if cap == 0 {
        return error(22);
    }
    let mut src = EXE;
    if !equal(PATH, b"/proc/self/exe\0" as *const _ as u64, 15) {
        if equal(PATH, b"/\0" as *const _ as u64, 2)
            || equal(PATH, b"/home\0" as *const _ as u64, 6)
            || equal(PATH, b"/bin\0" as *const _ as u64, 5)
            || equal(PATH, EXE, 256)
        {
            return error(22);
        }
        let node = resolve(at, 0, false);
        if node >= DATA {
            return node;
        }
        if kind(node) != LINK {
            return error(22);
        }
        src = data(node);
    }
    let mut len = 0u64;
    while len < 256 && len < cap && get(src + len) != 0 {
        len = len + 1;
    }
    if len == 0 {
        return error(2);
    }
    if abi::transfer(t, p, src, len, true) {
        len
    } else {
        error(14)
    }
}

pub(super) fn call(nr: u64, ctx: u64, t: u64) -> u64 {
    if r(ROOT) == 0 {
        w(ROOT, DIR | 0o700);
        w(ROOT + 8, ROOT);
    }
    let a = r(ctx);
    let b = r(ctx + 8);
    let c = r(ctx + 16);
    let d = r(ctx + 24);
    let fd = a & INT;
    if nr == 25 || nr == 32 || nr == 57 || nr == 61 || nr == 62 || nr == 63 || nr == 64 || nr == 80
    {
        return file(nr, t, fd, b, c);
    }
    let status = path(t, if nr == 36 { c } else { b }, PATH);
    if status != 0 {
        return status;
    }
    if nr == 56 {
        return open(fd, c & INT, d);
    }
    if nr == 78 {
        return link(t, fd, c, d);
    }
    if nr == 36 {
        let status = path(t, a, TARGET);
        if status != 0 {
            return status;
        }
        let mut len = 0u64;
        while get(TARGET + len) != 0 {
            len = len + 1;
        }
        if len == 0 {
            return error(2);
        }
        let node = resolve(b & INT, LINK | 0o777, true);
        if node >= DATA {
            return node;
        }
        w(node + 16, len);
        copy(data(node), TARGET, len + 1);
        return 0;
    }
    if nr == 34 {
        let node = resolve(fd, DIR | (c & 0o700), true);
        return if node >= DATA { node } else { 0 };
    }
    if nr == 79 {
        if d & 0x1900 != d {
            return error(22);
        }
        if d & 4096 != 0 && get(PATH) == 0 {
            return if fd == 0xffffff9c {
                stat(t, c, ROOT)
            } else {
                file(80, t, fd, c, 0)
            };
        }
    }
    let node = resolve(fd, 0, false);
    if node >= DATA {
        return node;
    }
    if kind(node) == LINK && (nr != 79 || d & 256 == 0) {
        return error(40);
    }
    if nr == 53 {
        w(node, kind(node) | (c & 0o700));
        return 0;
    }
    if nr == 79 {
        return stat(t, c, node);
    }
    error(38)
}
