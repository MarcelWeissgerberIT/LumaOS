//! Private RAM filesystem for one process on CPU 0. Only the session may import
//! selected files and startup data or collect auth.json. The guest can write to
//! its home and /tmp. Under /project it can edit only individually approved RAM
//! copies. Symlinks can be stored and read but are never followed.
use super::{abi, error, get, session, set, tty};
use crate::memory::{read, write};
use crate::vault;

const EXE: u64 = 0xcf120000;
const BASE: u64 = 0xcf121000;
const FDS: u64 = 0xcf130000;
// Set at import time and discarded with the RAM filesystem.
const TOOL_CONFIG: u64 = BASE;
const PATH: u64 = BASE + 1024;
const TARGET: u64 = PATH + 512;
const TMP: u64 = TARGET + 512;
const ROOT: u64 = BASE + 4096;
const HOMES: u64 = ROOT + 256;
const HOME: u64 = HOMES + 256;
const TEMP: u64 = HOME + 256;
const PROJECT: u64 = TEMP + 256;
const ETC: u64 = PROJECT + 256;
const SSL: u64 = ETC + 256;
const CERTS: u64 = SSL + 256;
const CA: u64 = CERTS + 256;
const HOSTS: u64 = CA + 256;
const FIRST: u64 = HOSTS + 256;
const COUNT: u64 = 144;
const END: u64 = ROOT + COUNT * 256;
const DATA: u64 = 0xcf300000;
const LIMIT: u64 = 65536;
const BUNDLE: u64 = DATA + COUNT * LIMIT;
const LARGE: u64 = 0xcb000000;
const DB_LIMIT: u64 = 4 * 1024 * 1024;
const DB_COUNT: u64 = 8;
const DB_END: u64 = LARGE + DB_LIMIT * DB_COUNT;
const AUTH_LIMIT: u64 = 32752;
const SHM: u64 = 0xcfe80000;
const SHM_USED: u64 = END + 4096;
// After the database slots, store a count and up to 32 nodes in successful EL1
// import order. reset() clears this table too.
const PROJECT_INDEX: u64 = SHM_USED + 128;
const PROJECT_RW: u64 = 3;
const CWD: u64 = 0xffffff9c;
const INVALID: u64 = 0xffffffffffffffff;
macro_rules! text {
    ($s:literal) => {
        $s as *const _ as u64
    };
}
const DIR: u64 = 0o40000;
const FILE: u64 = 0o100000;
const LINK: u64 = 0o120000;
const PATH_ONLY: u64 = 0x200000;
const INT: u64 = 0xffffffff;

fn r(p: u64) -> u64 {
    unsafe { read(p) }
}
fn w(p: u64, n: u64) {
    unsafe { write(p, n) }
}
fn clear(p: u64, n: u64) {
    vault::clear(p, n)
}
fn copy(dst: u64, src: u64, n: u64) {
    vault::copy(dst, src, n)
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
// FDs 16..55 belong to events and the terminal. Only the verified Codex session
// may open 40 more files for databases and journals.
pub(super) fn descriptor(fd: u64) -> bool {
    (fd >= 3 && fd <= 15) || (fd >= 56 && fd <= 95 && session::active())
}
fn next(fd: u64) -> u64 {
    if fd == 15 {
        56
    } else {
        fd + 1
    }
}
fn slot(fd: u64) -> u64 {
    FDS + 64 * fd
}
fn handle(fd: u64) -> u64 {
    if descriptor(fd) && r(slot(fd)) != 0 {
        slot(fd)
    } else {
        0
    }
}
fn data(node: u64) -> u64 {
    let address = r(extra(node));
    if address != 0 {
        address
    } else if node == CA {
        BUNDLE
    } else {
        DATA + ((node - ROOT) << 8)
    }
}
fn extra(node: u64) -> u64 {
    END + ((node - ROOT) >> 4)
}
fn committed(n: u64) -> u64 {
    ((n + 4095) >> 12) << 12
}
// Charge file pages only as contents grow. A shared file owns its
// entire pinned slot until session teardown, regardless of aliases.
fn set_size(node: u64, n: u64) {
    if data(node) < SHM {
        let before = committed(r(node + 16));
        let after = committed(n);
        if after > before {
            crate::pulse_ram::allocate(after - before);
        } else if before > after {
            crate::pulse_ram::release(before - after);
        }
    }
    w(node + 16, n);
}
fn suffix(node: u64, pattern: u64, n: u64) -> bool {
    let size = r(node + 24);
    size > n && equal(node + 32 + size - n, pattern, n)
}

// Only separately created, private *-shm files are eligible. Their physical
// pages stay reserved until session end, even after unlink or close.
pub(super) fn shared(fd: u64, len: u64, prot: u64, off: u64) -> u64 {
    let f = handle(fd);
    if !session::active()
        || f == 0
        || r(f + 16) & 3 != 2
        || prot != 3
        || len == 0
        || (len | off) & 4095 != 0
    {
        return 0;
    }
    let node = r(f);
    let size = r(node + 16);
    if node < FIRST
        || kind(node) != FILE
        || !writable(node)
        || r(node + 8) == 0
        || r(extra(node) + 8) != 1
        || size > LIMIT
        || off >= size
        || len > size - off
    {
        return 0;
    }
    let src = data(node);
    if src >= SHM {
        return src + off;
    }
    let used = r(SHM_USED);
    if used >= 8 || (src >= LARGE && src < DB_END) {
        return 0;
    }
    let dst = SHM + used * LIMIT;
    copy(dst, src, size);
    clear(src, LIMIT);
    w(SHM_USED, used + 1);
    crate::pulse_ram::allocate(LIMIT - committed(size));
    w(extra(node), dst);
    dst + off
}
fn kind(node: u64) -> u64 {
    r(node) & 0o170000
}
fn inode(node: u64) -> u64 {
    1 + ((node - ROOT) >> 8)
}

fn capacity(node: u64) -> u64 {
    let src = data(node);
    if src >= LARGE && src < DB_END {
        DB_LIMIT
    } else if node == CA {
        8 * LIMIT
    } else {
        LIMIT
    }
}
fn identity(node: u64) -> bool {
    r(extra(node) + 8) == 2
}
// Eight separate extensions for SQLite, journals and temporary files. SQLite
// also uses unnamed temporary files unlinked immediately. Identity files,
// project files and SHM buffers retain their limits.
fn maximum(node: u64) -> u64 {
    if r(node + 8) == PROJECT {
        return LIMIT;
    }
    if identity(node) {
        return AUTH_LIMIT;
    }
    if session::active()
        && writable(node)
        && kind(node) == FILE
        && r(extra(node) + 8) == 0
        && (r(node + 8) == 0
            || suffix(node, text!(b".sqlite"), 7)
            || suffix(node, text!(b".sqlite-wal"), 11)
            || suffix(node, text!(b".sqlite-journal"), 15)
            || suffix(node, text!(b".db"), 3)
            || suffix(node, text!(b".db-wal"), 7)
            || suffix(node, text!(b".db-journal"), 11))
    {
        return DB_LIMIT;
    }
    capacity(node)
}
fn grow(node: u64, size: u64) -> bool {
    if size > maximum(node) {
        return false;
    }
    if size <= capacity(node) {
        return true;
    }
    let mut slot = 0u64;
    while slot < DB_COUNT {
        let owner = SHM_USED + 8 + slot * 8;
        if r(owner) == 0 {
            let dst = LARGE + slot * DB_LIMIT;
            let src = data(node);
            copy(dst, src, r(node + 16));
            clear(src, LIMIT);
            w(owner, node);
            w(extra(node), dst);
            return true;
        }
        slot = slot + 1;
    }
    false
}
fn cwd() -> u64 {
    if session::active() {
        PROJECT
    } else {
        HOME
    }
}
fn writable(node: u64) -> bool {
    node == HOME
        || node == TEMP
        || (node >= FIRST && node < END && node != r(TOOL_CONFIG) && r(node + 8) != PROJECT)
}
// Independent of writable(). Data access grants no permission for chmod,
// directory changes, shared memory or larger database regions.
fn write_data(node: u64) -> bool {
    writable(node)
        || (session::active()
            && r(node + 8) == PROJECT
            && r(node) == (FILE | 0o600)
            && r(extra(node)) == 0
            && r(extra(node) + 8) == PROJECT_RW)
}
fn changeable(node: u64) -> bool {
    node >= FIRST
        && !(session::tools() && node == FIRST)
        && writable(node)
        && r(node + 8) != 0
        && r(r(node + 8)) & 0o300 == 0o300
}
fn install(node: u64, parent: u64, mode: u64, name: u64, len: u64) {
    w(node, mode);
    w(node + 8, parent);
    w(node + 24, len);
    copy(node + 32, name, len);
    if mode & 0o170000 == FILE && parent != PROJECT {
        if suffix(node, text!(b"-shm"), 4) {
            w(extra(node) + 8, 1);
        } else if len == 9 && equal(name, text!(b"auth.json"), 9) {
            w(extra(node) + 8, 2);
        }
    }
}
pub(super) fn reset() {
    clear(BASE, 0xf000);
    clear(FDS, 0x2000);
    clear(LARGE, DB_COUNT * DB_LIMIT);
    clear(DATA, (COUNT + 48) * LIMIT);
}
pub(super) fn init() {
    reset();
    // Node and descriptor storage. end_process releases these pages
    // together with the remaining file contents after session cleanup.
    crate::pulse_ram::allocate(0xf000 + 0x2000);
    w(ROOT, DIR | 0o500);
    w(ROOT + 8, ROOT);
    install(HOMES, ROOT, DIR | 0o500, text!(b"home"), 4);
    install(HOME, HOMES, DIR | 0o700, text!(b"luma"), 4);
    if session::active() {
        install(TEMP, ROOT, DIR | 0o700, text!(b"tmp"), 3);
        install(PROJECT, ROOT, DIR | 0o500, text!(b"project"), 7);
        install(ETC, ROOT, DIR | 0o500, text!(b"etc"), 3);
        install(SSL, ETC, DIR | 0o500, text!(b"ssl"), 3);
        install(CERTS, SSL, DIR | 0o500, text!(b"certs"), 5);
        // CODEX_HOME points to a directory even at first login.
        install(FIRST, HOME, DIR | 0o700, text!(b".codex"), 6);
    }
}
fn child(dir: u64, name: u64, len: u64) -> u64 {
    let mut node = ROOT + 256;
    while node < END {
        if r(node + 8) == dir && r(node + 24) == len && equal(name, node + 32, len) {
            return node;
        }
        node = node + 256;
    }
    0
}
fn vacant() -> u64 {
    let mut node = FIRST;
    while node < END && r(node) != 0 {
        node = node + 256;
    }
    node
}
fn dot(name: u64, len: u64) -> bool {
    (len == 1 || len == 2) && get(name) == 46 && (len == 1 || get(name + 1) == 46)
}
fn exact(name: u64) -> bool {
    equal(PATH, name, 256)
}

// EL1 always passes an absolute path without NUL in the first len bytes. Only
// this function creates read-only content, never a guest path.
pub(super) fn seed(path: u64, len: u64, src: u64, n: u64) -> bool {
    if !session::active()
        || r(ROOT) == 0
        || len == 0
        || len > 255
        || path == 0
        || path > INVALID - len
        || n > 8 * LIMIT
        || (n != 0 && src == 0)
        || src > INVALID - n
    {
        return false;
    }
    let mut i = 0u64;
    while i < len {
        if get(path + i) == 0 {
            return false;
        }
        i = i + 1;
    }
    copy(PATH, path, len);
    set(PATH + len, 0);
    let node = if exact(text!(b"/etc/ssl/certs/ca-certificates.crt\0")) {
        if r(CA) != 0 {
            return false;
        }
        install(CA, CERTS, FILE | 0o400, PATH + 15, len - 15);
        CA
    } else if n > LIMIT {
        return false;
    } else if exact(text!(b"/etc/hosts\0")) {
        if r(HOSTS) != 0 {
            return false;
        }
        install(HOSTS, ETC, FILE | 0o400, PATH + 5, 5);
        HOSTS
    } else if session::tools() && exact(text!(b"/home/luma/.codex/config.toml\0")) {
        let item = resolve(CWD, FILE | 0o400, true);
        if item >= END {
            return false;
        }
        w(TOOL_CONFIG, item);
        item
    } else if exact(text!(b"/home/luma/.codex/auth.json\0")) {
        if n == 0 || n > AUTH_LIMIT {
            return false;
        }
        let item = resolve(CWD, FILE | 0o600, true);
        if item >= END {
            return false;
        }
        item
    } else if len > 9 && len <= 63 && equal(PATH, text!(b"/project/"), 9) {
        let name = PATH + 9;
        let size = len - 9;
        if child(PROJECT, name, size) != 0 {
            return false;
        }
        i = 0;
        while i < size {
            let c = get(name + i);
            let plain =
                (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95;
            let separator =
                i > 0 && (c == 45 || (c == 46 && i + 1 < size && get(name + i - 1) != 46));
            if !plain && !separator {
                return false;
            }
            i = i + 1;
        }
        let files = r(PROJECT_INDEX);
        let item = vacant();
        if files >= 32 || item == END {
            return false;
        }
        install(item, PROJECT, FILE | 0o400, name, size);
        w(PROJECT_INDEX + 8 + files * 8, item);
        w(PROJECT_INDEX, files + 1);
        item
    } else {
        return false;
    };
    if n != 0 {
        copy(data(node), src, n);
    }
    set_size(node, n);
    true
}

fn project_node(index: u64) -> u64 {
    if !session::active() || index >= 32 || index >= r(PROJECT_INDEX) {
        return 0;
    }
    let node = r(PROJECT_INDEX + 8 + index * 8);
    if node < FIRST
        || node >= END
        || node & 255 != 0
        || kind(node) != FILE
        || r(node + 8) != PROJECT
        || r(node + 16) > LIMIT
        || r(extra(node)) != 0
    {
        return 0;
    }
    node
}

/// Only EL1 can authorize access to an existing project copy in this session.
pub(super) fn permit(index: u64) -> bool {
    let node = project_node(index);
    if node == 0 {
        return false;
    }
    w(extra(node) + 8, PROJECT_RW);
    w(node, FILE | 0o600);
    true
}

/// EL1 reserves 64 KiB for dst. Access failures return INVALID without output.
/// An empty file is a valid result.
pub(super) fn project(index: u64, dst: u64) -> u64 {
    let node = project_node(index);
    if node == 0 || !write_data(node) || dst == 0 || dst > INVALID - LIMIT {
        return INVALID;
    }
    let len = r(node + 16);
    copy(dst, data(node), len);
    len
}

/// Fixed destination of codex exec -o /tmp/answer. No guest path resolution or
/// symlink traversal. As with project, dst spans 64 KiB.
pub(super) fn answer(dst: u64) -> u64 {
    if !session::active() || kind(TEMP) != DIR || dst == 0 || dst > INVALID - LIMIT {
        return INVALID;
    }
    let node = child(TEMP, text!(b"answer"), 6);
    if node < FIRST || kind(node) != FILE || identity(node) || r(node + 16) > LIMIT {
        return INVALID;
    }
    let len = r(node + 16);
    copy(dst, data(node), len);
    len
}

// Only a missing file returns 0. Invalid types, empty files and oversized data
// must never count as a logout.
pub(super) fn auth(dst: u64, cap: u64) -> u64 {
    if !session::active() || r(ROOT) == 0 {
        return INVALID;
    }
    let dir = child(HOME, text!(b".codex"), 6);
    if dir == 0 {
        return 0;
    }
    if kind(dir) != DIR {
        return INVALID;
    }
    let node = child(dir, text!(b"auth.json"), 9);
    if node == 0 {
        return 0;
    }
    let n = r(node + 16);
    if kind(node) != FILE || n == 0 || n > AUTH_LIMIT || n > cap || dst == 0 || dst > INVALID - n {
        return INVALID;
    }
    copy(dst, data(node), n);
    n
}

// Resolution starts at the root, working directory or a directory descriptor.
// Only the final component may be missing.
fn resolve(at: u64, create: u64, exclusive: bool) -> u64 {
    let mut p = PATH;
    if get(p) == 0 {
        return error(2);
    }
    let mut dir = if get(p) == 47 {
        ROOT
    } else if at == CWD {
        cwd()
    } else {
        let f = handle(at);
        if f == 0 {
            return error(9);
        }
        r(f)
    };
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
        if dot(start, len) {
            if len == 2 {
                if dir == ROOT || dir == HOME || dir == TEMP || dir == PROJECT {
                    return error(13);
                }
                dir = r(dir + 8);
            }
            continue;
        }
        let node = child(dir, start, len);
        if node == 0 {
            if get(p) == 47 && create & 0o170000 == DIR {
                while get(p) == 47 {
                    p = p + 1;
                }
            }
            if create == 0 || get(p) != 0 {
                return error(2);
            }
            if !writable(dir) {
                return error(30);
            }
            if r(dir) & 0o200 == 0 {
                return error(13);
            }
            let free = vacant();
            if free == END {
                return error(28);
            }
            install(free, dir, create, start, len);
            return free;
        }
        if get(p) == 0 {
            return if exclusive { error(17) } else { node };
        }
        dir = node;
    }
}

fn held(node: u64) -> bool {
    let mut fd = 3u64;
    while descriptor(fd) {
        if r(slot(fd)) == node {
            return true;
        }
        fd = next(fd);
    }
    false
}
fn drop_node(node: u64) {
    if held(node) || data(node) >= SHM {
        // Open descriptors retain access after a name is removed.
        w(node + 8, 0);
        w(node + 24, 0);
        clear(node + 32, 224);
    } else {
        let src = data(node);
        clear(src, capacity(node));
        set_size(node, 0);
        if src >= LARGE && src < DB_END {
            w(SHM_USED + 8 + ((src - LARGE) >> 22) * 8, 0);
        }
        clear(extra(node), 16);
        clear(node, 256);
    }
}
fn removable(node: u64, dir: bool) -> u64 {
    if !changeable(node) {
        return error(30);
    }
    if kind(node) == DIR {
        if !dir {
            return error(21);
        }
        if held(node) {
            return error(16);
        }
        let mut i = FIRST;
        while i < END {
            if r(i + 8) == node {
                return error(39);
            }
            i = i + 256;
        }
    } else if dir {
        return error(20);
    }
    0
}
fn leaf() -> u64 {
    let mut p = PATH;
    let mut last = p;
    while get(p) != 0 {
        if get(p) == 47 {
            last = p + 1;
        }
        p = p + 1;
    }
    if last == p || p - last > 223 || dot(last, p - last) {
        0
    } else {
        last
    }
}
fn rename(t: u64, src: u64, at: u64, p: u64, flags: u64) -> u64 {
    if flags > 1 {
        return error(22);
    }
    if !changeable(src) {
        return error(30);
    }
    if data(src) >= SHM {
        return error(16);
    }
    let status = path(t, p, PATH);
    if status != 0 {
        return status;
    }
    let name = leaf();
    if name == 0 {
        return error(22);
    }
    let mut len = 0u64;
    while get(name + len) != 0 {
        len = len + 1;
    }
    copy(TARGET, name, len);
    if len == 9 && equal(TARGET, text!(b"auth.json"), 9) && r(src + 16) > AUTH_LIMIT {
        return error(27);
    }
    if name == PATH {
        set(PATH, 46);
        set(PATH + 1, 0);
    } else {
        set(name, 0);
    }
    let parent = resolve(at, 0, false);
    if parent >= END {
        return parent;
    }
    if kind(parent) == LINK {
        return error(40);
    }
    if kind(parent) != DIR {
        return error(20);
    }
    if !writable(parent) {
        return error(30);
    }
    if r(parent) & 0o300 != 0o300 {
        return error(13);
    }
    let mut i = parent;
    while i != ROOT {
        if i == src {
            return error(22);
        }
        i = r(i + 8);
    }
    let dest = child(parent, TARGET, len);
    if dest != 0 {
        if flags != 0 {
            return error(17);
        }
        if dest == src {
            return 0;
        }
        let rc = removable(dest, kind(src) == DIR);
        if rc != 0 {
            return rc;
        }
        drop_node(dest);
    }
    w(src + 8, parent);
    // Identity files retain the stricter limit even when accessed through open
    // descriptors after rename or unlink.
    if !identity(src) {
        w(
            extra(src) + 8,
            if len == 9 && equal(TARGET, text!(b"auth.json"), 9) {
                2
            } else {
                0
            },
        );
    }
    w(src + 24, len);
    clear(src + 32, 224);
    copy(src + 32, TARGET, len);
    0
}
fn open(at: u64, flags: u64, mode: u64) -> u64 {
    if session::interactive() && exact(text!(b"/dev/tty\0")) {
        return tty::open(flags);
    }
    let access = flags & 3;
    let create = flags & 64 != 0;
    let directory = flags & 0x4000 != 0;
    // O_PATH provides an openat anchor without file access.
    let path_only = flags & PATH_ONLY != 0;
    if (path_only && (!session::active() || flags & 0x2ac000 != flags))
        || (!path_only && flags & 0xacfc3 != flags)
        || access == 3
        || (directory && create)
        || (flags & 512 != 0 && access == 0)
    {
        return error(22);
    }
    let mut fd = 3u64;
    while descriptor(fd) && handle(fd) != 0 {
        fd = next(fd);
    }
    if !descriptor(fd) {
        return error(24);
    }
    let mut node = resolve(at, 0, false);
    let new = node == error(2) && create;
    if new {
        node = resolve(at, FILE | (mode & 0o700), true);
    } else if node < END && create && flags & 128 != 0 {
        return error(17);
    }
    if node >= END {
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
    if access != 0 && !write_data(node) {
        return error(30);
    }
    if !path_only
        && !new
        && ((access != 1 && r(node) & 0o400 == 0) || (access != 0 && r(node) & 0o200 == 0))
    {
        return error(13);
    }
    if flags & 512 != 0 {
        clear(data(node), capacity(node));
        set_size(node, 0);
    }
    let f = slot(fd);
    w(f, node);
    w(f + 8, 0);
    w(f + 16, flags & 0x22cc03);
    w(f + 24, (flags >> 19) & 1);
    w(f + 32, 0);
    fd
}

fn chmod(node: u64, mode: u64) -> u64 {
    if !writable(node) {
        return error(30);
    }
    if kind(node) == LINK {
        return error(40);
    }
    w(node, kind(node) | (mode & 0o700));
    0
}
fn statx(t: u64, p: u64, node: u64) -> u64 {
    clear(TMP, 256);
    w(TMP, 0x71f | (4096u64 << 32));
    w(TMP + 16, 1 | (1000u64 << 32));
    w(TMP + 24, 1000 | (r(node) << 32));
    w(TMP + 32, inode(node));
    w(TMP + 40, r(node + 16));
    w(TMP + 48, (r(node + 16) + 511) >> 9);
    w(TMP + 136, 1u64 << 32);
    if abi::transfer(t, p, TMP, 256, true) {
        0
    } else {
        error(14)
    }
}

fn statfs(t: u64, p: u64, node: u64) -> u64 {
    let mut free = 0u64;
    let mut i = FIRST;
    while i < END {
        if r(i) == 0 {
            free = free + 1;
        }
        i = i + 256;
    }
    // Each free extension replaces a node's normal 64 KiB region. Reserved SHM
    // and certificate pages are unavailable.
    let mut blocks = COUNT * (LIMIT >> 12);
    let mut available = free * (LIMIT >> 12);
    if session::active() {
        let growth = (DB_LIMIT - LIMIT) >> 12;
        blocks = blocks + DB_COUNT * growth;
        i = 0;
        while i < DB_COUNT {
            if r(SHM_USED + 8 + i * 8) == 0 {
                available = available + growth;
            }
            i = i + 1;
        }
    }
    clear(TMP, 120);
    w(TMP, 0x01021994); // TMPFS_MAGIC
    w(TMP + 8, 4096);
    w(TMP + 16, blocks);
    w(TMP + 24, available);
    w(TMP + 32, available);
    w(TMP + 40, COUNT);
    w(TMP + 48, free);
    w(TMP + 56, 1);
    w(TMP + 64, 223);
    w(TMP + 72, 4096);
    w(TMP + 80, if write_data(node) { 14 } else { 15 });
    if abi::transfer(t, p, TMP, 120, true) {
        0
    } else {
        error(14)
    }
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
    while i < COUNT + 1 {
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

fn offset(base: u64, delta: u64) -> u64 {
    if delta >> 63 != 0 {
        let back = (INVALID - delta) + 1;
        if back > base {
            INVALID
        } else {
            base - back
        }
    } else if delta > 0x7fffffffffffffff - base {
        INVALID
    } else {
        base + delta
    }
}

// A process owns its POSIX record locks across all threads and FDs. This tree
// belongs to exactly one process, so there is no competing lock owner. SQLite
// intentionally locks ranges far beyond the end of a file.
fn lock(t: u64, f: u64, cmd: u64, ptr: u64) -> u64 {
    if !abi::valid(t, ptr, 32, false) {
        return error(14);
    }
    let ty = abi::load(t, ptr, 2);
    let base = match abi::load(t, ptr + 2, 2) {
        0 => 0,
        1 => r(f + 8),
        2 => r(r(f) + 16),
        _ => return error(22),
    };
    let start = offset(base, abi::load(t, ptr + 8, 8));
    let len = abi::load(t, ptr + 16, 8);
    if ty > 2 || start == INVALID || offset(start, len) == INVALID {
        return error(22);
    }
    if cmd == 5 {
        if ty == 2 {
            return error(22);
        }
        return if abi::store(t, ptr, 2, 2) {
            0
        } else {
            error(14)
        };
    }
    let access = r(f + 16) & 3;
    if (ty == 0 && access == 1) || (ty == 1 && access == 0) {
        return error(9);
    }
    0
}
fn file(nr: u64, t: u64, fd: u64, p: u64, n: u64, off: u64) -> u64 {
    let f = handle(fd);
    if f == 0 {
        return error(9);
    }
    let node = r(f);
    let size = r(node + 16);
    let flags = r(f + 16);
    let mut pos = r(f + 8);
    if flags & PATH_ONLY != 0 && nr != 80 && nr != 57 && !(nr == 25 && p >= 1 && p <= 3) {
        return error(9);
    }
    match nr {
        25 => {
            return match p {
                1 => r(f + 24),
                2 => {
                    w(f + 24, n & 1);
                    0
                }
                3 => flags,
                5 | 6 | 7 => lock(t, f, p, n),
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
            let mut index = 3u64;
            while descriptor(index) {
                let other = slot(index);
                let held = r(other + 32);
                if other != f && r(other) == node && held != 0 && (held == 2 || lock == 2) {
                    return error(11);
                }
                index = next(index);
            }
            w(f + 32, lock);
            return 0;
        }
        46 => {
            if flags & 3 == 0 || kind(node) != FILE {
                return error(22);
            }
            if !write_data(node) {
                return error(30);
            }
            if p > maximum(node) {
                return error(27);
            }
            if !grow(node, p) {
                return error(28);
            }
            if p < size {
                clear(data(node) + p, size - p);
            }
            set_size(node, p);
            return 0;
        }
        52 => return chmod(node, p),
        82 | 83 => return 0,
        57 => {
            w(f, 0);
            if r(node + 8) == 0 {
                drop_node(node);
            }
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
                if base > maximum(node) || p > maximum(node) - base {
                    return error(22);
                }
                pos = base + p;
            }
            if kind(node) == DIR && pos > COUNT + 1 {
                return error(22);
            }
            w(f + 8, pos);
            return pos;
        }
        80 => return stat(t, p, node),
        63 | 64 | 67 | 68 => {}
        _ => return error(38),
    }
    if kind(node) != FILE {
        return error(21);
    }
    let output = nr == 63 || nr == 67;
    let positioned = nr == 67 || nr == 68;
    if positioned {
        if off >> 63 != 0 {
            return error(22);
        }
        pos = off;
    }
    if (output && flags & 3 == 1) || (!output && flags & 3 == 0) {
        return error(9);
    }
    if n == 0 {
        return 0;
    }
    if !output && flags & 1024 != 0 {
        pos = size;
    }
    if !output && !write_data(node) {
        return error(30);
    }
    let end = if output { size } else { maximum(node) };
    if pos >= end {
        return if output { 0 } else { error(27) };
    }
    if !output && (identity(node) || r(node + 8) == PROJECT) && n > end - pos {
        return error(27);
    }
    let len = if n < end - pos { n } else { end - pos };
    if !output && !grow(node, pos + len) {
        return error(28);
    }
    if !abi::transfer(t, p, data(node) + pos, len, output) {
        return error(14);
    }
    if !positioned {
        w(f + 8, pos + len);
    }
    if !output && pos + len > size {
        set_size(node, pos + len);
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
        if node >= END {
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
        init();
    }
    let a = r(ctx);
    let b = r(ctx + 8);
    let c = r(ctx + 16);
    let d = r(ctx + 24);
    let fd = a & INT;
    if nr == 17 {
        let dir = if session::active() {
            text!(b"/project\0")
        } else {
            text!(b"/home/luma\0")
        };
        let n = if session::active() { 9 } else { 11 };
        if b < n {
            return error(34);
        }
        return if abi::transfer(t, a, dir, n, true) {
            n
        } else {
            error(14)
        };
    }
    if nr == 43 || nr == 44 {
        let node = if nr == 43 {
            let rc = path(t, a, PATH);
            if rc != 0 {
                return rc;
            }
            let item = resolve(CWD, 0, false);
            if item >= END {
                return item;
            }
            if kind(item) == LINK {
                return error(40);
            }
            item
        } else {
            let f = handle(fd);
            if f == 0 {
                return error(9);
            }
            r(f)
        };
        return statfs(t, b, node);
    }
    match nr {
        25 | 32 | 46 | 52 | 57 | 61 | 62 | 63 | 64 | 67 | 68 | 80 | 82 | 83 => {
            return file(nr, t, fd, b, c, d)
        }
        34 | 35 | 36 | 38 | 48 | 53 | 56 | 78 | 79 | 276 | 291 | 439 => {}
        _ => return error(38),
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
            // Keep references to project data out of private aliases.
            if session::active()
                && (len == 0 || get(TARGET + len - 1) == 47)
                && equal(TARGET + len, text!(b"project"), 7)
                && (get(TARGET + len + 7) == 0 || get(TARGET + len + 7) == 47)
            {
                return error(1);
            }
            len = len + 1;
        }
        if len == 0 {
            return error(2);
        }
        let node = resolve(b & INT, LINK | 0o777, true);
        if node >= END {
            return node;
        }
        set_size(node, len);
        copy(data(node), TARGET, len + 1);
        return 0;
    }
    if nr == 34 {
        let node = resolve(fd, DIR | (c & 0o700), true);
        return if node >= END { node } else { 0 };
    }
    let flags = match nr {
        79 | 439 => d & INT,
        291 => c & INT,
        _ => 0,
    };
    if flags & 0x1900 != flags {
        return error(22);
    }
    let node = if flags & 4096 != 0 && get(PATH) == 0 {
        if fd == CWD {
            cwd()
        } else {
            let f = handle(fd);
            if f == 0 {
                return error(9);
            }
            r(f)
        }
    } else {
        resolve(fd, 0, false)
    };
    if node >= END {
        return node;
    }
    if nr == 35 || nr == 38 || nr == 276 {
        if leaf() == 0 {
            return error(22);
        }
        if nr == 35 {
            if c != 0 && c != 512 {
                return error(22);
            }
            let rc = removable(node, c == 512);
            if rc == 0 {
                drop_node(node);
            }
            return rc;
        }
        return rename(
            t,
            node,
            c & INT,
            d,
            if nr == 38 { 0 } else { r(ctx + 32) & INT },
        );
    }
    if kind(node) == LINK && flags & 256 == 0 {
        return error(40);
    }
    match nr {
        53 => chmod(node, c),
        79 => stat(t, c, node),
        291 => statx(t, r(ctx + 32), node),
        48 | 439 => {
            if c > 7 {
                return error(22);
            }
            if ((r(node) >> 6) & c) == c {
                0
            } else {
                error(13)
            }
        }
        _ => error(38),
    }
}
