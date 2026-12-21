//! Volatile startup volume. Only the boot CPU accesses this private mapping.
//! Sources are trusted kernel addresses, never pointers supplied by EL0.
#![cfg(system_image)]

use crate::exfat;
use crate::memory::{byte, put};

const LIMIT: u64 = 0xffff_ffff_ffff_ffff;
const MAX_TITLE: u64 = 120;
// Exclusive scratch ranges in the boot CPU's report page, following the
// init context (4096..4400). Output bytes are always written before use.
fn scratch() -> u64 {
    (&raw const crate::__report) as u64 + 4608
}

fn copy(dst: u64, src: u64, size: u64) {
    let mut i = 0u64;
    while i < size {
        unsafe { put(dst + i, byte(src + i)) }
        i = i + 1;
    }
}

// Return the address obtained from a fresh directory scan only after
// verifying the complete file against its original in kernel memory.
fn store(base: u64, name: u64, chars: u64, src: u64, size: u64) -> u64 {
    let dst = exfat::create(base, name, chars, size);
    if dst == 0 {
        return 0;
    }
    copy(dst, src, size);
    let mut actual = 0u64;
    let file = exfat::open(base, name, chars, &mut actual);
    if file != dst || actual != size {
        return 0;
    }
    let mut i = 0u64;
    while i < size {
        if unsafe { byte(file + i) != byte(src + i) } {
            return 0;
        }
        i = i + 1;
    }
    file
}

pub fn install_home(base: u64, program: u64, len: u64) -> u64 {
    if len == 0 || len > 16384 {
        return 0;
    }
    store(base, b"HOME.BIN" as *const _ as u64, 8, program, len)
}

fn system_name() -> u64 {
    b"SYSTEM.MD" as *const _ as u64
}

pub fn prepare(base: u64, binary: u64, len: u64, welcome: u64) -> u64 {
    if base == 0
        || base & 7 != 0
        || base > LIMIT - exfat::SIZE
        || len == 0
        || len > 16384
        || binary == 0
        || binary > LIMIT - len
        || (binary < base + exfat::SIZE && binary + len > base)
        || welcome == 0
        || welcome > LIMIT - MAX_TITLE
    {
        return 0;
    }

    // "# " + up to 120 UTF-8 bytes + LF. Keep the NUL out of the file.
    let md = scratch();
    copy(md, b"# " as *const _ as u64, 2);
    let mut n = 0u64;
    while n <= MAX_TITLE {
        let c = unsafe { byte(welcome + n) };
        if c == 0 {
            break;
        }
        if c < 32 || c == 127 {
            return 0;
        }
        unsafe { put(md + 2 + n, c) }
        n = n + 1;
    }
    if n == 0 || n > MAX_TITLE {
        return 0;
    }
    unsafe { put(md + 2 + n, 10) }

    exfat::format(base);
    let init = store(base, b"INIT.BIN" as *const _ as u64, 8, binary, len);
    if init == 0 || store(base, system_name(), 9, md, n + 3) == 0 {
        return 0;
    }
    init
}

// The display expects a C string. Preserve the on-disk newline and never
// rely on bytes outside the file. The result lasts until the next call.
pub fn headline(base: u64) -> u64 {
    let mut size = 0u64;
    let md = exfat::open(base, system_name(), 9, &mut size);
    if md == 0 || size < 4 || size > MAX_TITLE + 3 {
        return 0;
    }
    if unsafe { byte(md) != 35 || byte(md + 1) != 32 || byte(md + size - 1) != 10 } {
        return 0;
    }
    let buf = scratch() + 128;
    let mut i = 0u64;
    while i < size - 3 {
        let c = unsafe { byte(md + 2 + i) };
        if c < 32 || c == 127 {
            return 0;
        }
        unsafe { put(buf + i, c) }
        i = i + 1;
    }
    unsafe { put(buf + i, 0) }
    buf
}

fn number(dst: u64, value: u64) -> u64 {
    let q: u64;
    unsafe {
        asm!("udiv {}, {}, {}", out(reg)q, in(reg)value, in(reg)10u64, options(nostack));
    }
    let pos = if q == 0 { dst } else { number(dst, q) };
    unsafe { put(pos, 48 + value - q * 10) }
    pos + 1
}

pub fn ready(base: u64, ram: u64) -> bool {
    // At most eleven decimal digits for a u64 byte count expressed in GiB.
    let md = scratch();
    copy(md, b"# LumaOS\n\n- RAM " as *const _ as u64, 16);
    let next = number(md + 16, ram >> 30);
    copy(next, b" GiB\n- LumaFS RAM disk " as *const _ as u64, 23);
    let unit = number(next + 23, exfat::SIZE >> 20);
    copy(unit, b" MiB\n" as *const _ as u64, 5);
    store(base, b"BOOT.MD" as *const _ as u64, 7, md, unit + 5 - md) != 0
}
