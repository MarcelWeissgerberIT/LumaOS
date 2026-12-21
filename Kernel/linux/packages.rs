//! Programme/NAME.lx contains a 32-byte header and the original ELF file. LumaFS
//! stores both in one file transaction. The format does not establish
//! provenance. Execution requires an explicit user command.
use super::*;
use crate::text::storage as names;

const MAGIC: u64 = 0x3130584c414d554c; // LUMALX01
const PATH: u64 = USED + 64;
const SCRATCH: u64 = USED + 128;
const FILE: u64 = USED + 256;

fn valid(name: u64, n: u64) -> bool {
    if n == 0 || n > 12 {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let c = get(name + i);
        if !(c >= 97 && c <= 122) && !(i > 0 && ((c >= 48 && c <= 57) || c == 45 || c == 95)) {
            return false;
        }
        i = i + 1;
    }
    true
}

fn directory() -> u64 {
    agent::resolve(
        names::APPS_DIR_RAW as *const _ as u64,
        names::APPS_DIR_LEN,
        SCRATCH,
    )
    .id
}

fn target(name: u64, n: u64) -> u64 {
    vault::copy(
        PATH,
        names::APPS_PREFIX_RAW as *const _ as u64,
        names::APPS_PREFIX_LEN,
    );
    vault::copy(PATH + names::APPS_PREFIX_LEN, name, n);
    vault::copy(
        PATH + names::APPS_PREFIX_LEN + n,
        b".lx" as *const _ as u64,
        3,
    );
    agent::resolve(PATH, names::APPS_PREFIX_LEN + 3 + n, SCRATCH).id
}

pub(super) fn install(name: u64, n: u64, size: u64) -> u64 {
    if !valid(name, n) {
        return BAD_ARGS;
    }
    if !fs::encrypted() {
        return STORAGE;
    }
    if size > LIMIT {
        return 5;
    }
    let status = elf::check(IMAGE + HEADER, size);
    if status != 0 {
        return status;
    }
    let mut dir = directory();
    let new_dir = dir == 0;
    if new_dir {
        dir = fs::create(
            0,
            names::APPS_DIR_RAW as *const _ as u64,
            names::APPS_DIR_LEN,
            true,
        );
    }
    if dir == 0 || !fs::is_dir(dir) {
        return STORAGE;
    }
    if target(name, n) != 0 {
        return EXISTS;
    }
    vault::clear(IMAGE, HEADER);
    unsafe {
        write(IMAGE, MAGIC);
        write(IMAGE + 8, size);
    }
    vault::copy(IMAGE + 16, name, n);
    if fs::import_file(
        dir,
        PATH + names::APPS_PREFIX_LEN,
        n + 3,
        IMAGE,
        size + HEADER,
    ) == 0
    {
        if new_dir && fs::encrypted() && fs::count(dir) == 0 {
            fs::remove(dir);
        }
        return STORAGE;
    }
    0
}

fn package(id: u64, name: u64, n: u64) -> bool {
    if id == 0 || fs::is_dir(id) {
        return false;
    }
    let size = fs::size(id);
    if size < HEADER + 64 || size > HEADER + LIMIT || fs::read_at(id, IMAGE, HEADER, 0) != HEADER {
        return false;
    }
    if unsafe { read(IMAGE) } != MAGIC
        || unsafe { read(IMAGE + 8) } != size - HEADER
        || !equal(name, IMAGE + 16, n)
    {
        return false;
    }
    let mut i = 16 + n;
    while i < HEADER {
        if get(IMAGE + i) != 0 {
            return false;
        }
        i = i + 1;
    }
    true
}

pub(super) fn list() -> u64 {
    let dir = directory();
    if dir == 0 {
        return 0;
    }
    if !fs::is_dir(dir) {
        return STORAGE;
    }
    let count = fs::count(dir);
    let mut i = 0u64;
    while i < count {
        let id = fs::item(dir, i);
        let len = fs::name(id, FILE, 15);
        // LumaFS path matching ignores case. Listing must accept the same names
        // as the start command.
        let mut j = 0u64;
        while j < len {
            let c = get(FILE + j);
            if c >= 65 && c <= 90 {
                set(FILE + j, c + 32);
            }
            j = j + 1;
        }
        if len > 3
            && valid(FILE, len - 3)
            && equal(FILE + len - 3, b".lx" as *const _ as u64, 3)
            && package(id, FILE, len - 3)
        {
            append(1, FILE, len - 3);
            append(1, b"\n" as *const _ as u64, 1);
        }
        i = i + 1;
    }
    vault::clear(IMAGE, HEADER);
    if fs::encrypted() {
        0
    } else {
        unsafe { write(USED, 0) }
        STORAGE
    }
}

pub(super) fn remove(name: u64, n: u64) -> u64 {
    if !valid(name, n) {
        return BAD_ARGS;
    }
    let id = target(name, n);
    if id == 0 {
        return NOT_INSTALLED;
    }
    let ok = package(id, name, n);
    vault::clear(IMAGE, HEADER);
    if !ok {
        return INVALID;
    }
    if fs::remove(id) {
        0
    } else {
        STORAGE
    }
}

pub(super) fn start(frames: &mut Frames, kernel: u64, args: u64, len: u64) -> u64 {
    launch(frames, kernel, args, len, false)
}
pub(super) fn launch(frames: &mut Frames, kernel: u64, args: u64, len: u64, managed: bool) -> u64 {
    let mut n = 0u64;
    while n < len && get(args + n) != 32 {
        n = n + 1;
    }
    if !valid(args, n) {
        return BAD_ARGS;
    }
    let id = target(args, n);
    if id == 0 {
        return NOT_INSTALLED;
    }
    let previous = crate::pulse_resources::begin_launch();
    if !package(id, args, n) {
        crate::pulse_resources::end_launch(previous);
        vault::clear(IMAGE, HEADER);
        return INVALID;
    }
    let size = fs::size(id) - HEADER;
    let src = IMAGE + HEADER;
    crate::pulse_ram::image(size + HEADER);
    let status = if fs::read_at(id, src, size, HEADER) != size {
        STORAGE
    } else if elf::check(src, size) != 0 {
        INVALID
    } else {
        abi::begin(args, n);
        let result = if session::prepare(src, size, args, len) && !(managed && session::active()) {
            crate::pulse_watch::profile(crate::pulse::EXTERNAL, id, fs::generation(id));
            runtime::run(frames, kernel, src, args, len, managed)
        } else {
            INVALID
        };
        let code = session::finish(result);
        abi::reset();
        code
    };
    vault::clear(IMAGE, HEADER + size);
    crate::pulse_ram::end_process();
    crate::pulse_resources::end_launch(previous);
    status
}
