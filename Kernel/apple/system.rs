//! LumaSystem runs entirely in the firmware-loaded image. No guessed free
//! RAM, disk controller, external filesystem or USB device is needed.
use crate::phys::{byte, put, read, write};
use crate::{adt, ensure, exfat, mmu, ramdisk, screen::Video, service, text::boot};
#[path = "../build/apple/embedded.inc"]
mod embedded;
#[path = "../build/apple/home.inc"]
mod home;
const HOME_CONTEXT: u64 = 5120;

extern "C" {
    static __data: u8;
    static __ramdisk: u8;
    static __init_exec: u8;
    static __home_exec: u8;
}
fn disk() -> u64 {
    (&raw const __ramdisk) as u64
}
pub fn code(id: u64) -> u64 {
    ensure(id == 3 || id == 4, 0xb0a);
    if id == 3 {
        (&raw const __init_exec) as u64
    } else {
        (&raw const __home_exec) as u64
    }
}

// Require a dedicated DATA mapping for this exact image. Reject conflicting
// reservations even if the outer boot_args memory window looks plausible.
pub fn owned(map: u64, start: u64, end: u64, args: u64) -> bool {
    let data = (&raw const __data) as u64;
    let slot = adt::property(map, b"Kernel-DATA\0" as *const _ as u64);
    if data <= start
        || code(3) < data
        || code(3) + mmu::PAGE != code(4)
        || code(4) + mmu::PAGE > disk()
        || disk() + exfat::SIZE != end
        || end > args
        || adt::length(slot) != 16
        || adt::wide(adt::value(slot)) != data
        || adt::wide(adt::value(slot) + 8) != end - data
    {
        return false;
    }
    let mut prop = map + 8;
    let mut left = adt::cell(map);
    while left != 0 {
        if prop != slot && adt::length(prop) == 16 {
            let at = adt::value(prop);
            let base = adt::wide(at);
            let bytes = adt::wide(at + 8);
            if bytes > 0xffff_ffff_ffff_ffff - base
                || (bytes != 0 && base < end && base + bytes > data)
            {
                return false;
            }
        }
        prop = adt::next(prop);
        left = left - 1;
    }
    true
}

// This freestanding build has no BitXor lang item.
fn xor(a: u64, b: u64) -> u64 {
    (a | b) - (a & b)
}

fn intact(src: u64, len: u64, expected: u64) -> bool {
    // CRC-32 is a packaging check, not a code signature.
    let mut crc = 0xffff_ffffu64;
    let mut i = 0u64;
    while i < len {
        crc = xor(crc, unsafe { byte(src + i) });
        let mut bit = 0u64;
        while bit < 8 {
            crc = xor(crc >> 1, (crc & 1) * 0xedb8_8320);
            bit = bit + 1;
        }
        i = i + 1;
    }
    xor(crc, 0xffff_ffff) == expected
}

pub fn valid_payload() -> bool {
    intact(
        embedded::INIT as *const _ as u64,
        embedded::SIZE,
        embedded::CRC,
    ) && intact(home::INIT as *const _ as u64, home::SIZE, home::CRC)
}

pub fn prepare(report: u64) {
    let file = ramdisk::prepare(
        disk(),
        embedded::INIT as *const _ as u64,
        embedded::SIZE,
        boot::AIR_SYSTEM as *const _ as u64,
    );
    ensure(file != 0, 0xb03);
    let launcher = ramdisk::install_home(disk(), home::INIT as *const _ as u64, home::SIZE);
    ensure(launcher != 0, 0xb0b);
    // Each program is reopened from LumaFS. Never execute filesystem pages.
    load(3, file, embedded::SIZE, embedded::CRC);
    load(4, launcher, home::SIZE, home::CRC);
    unsafe {
        asm!("dsb sy", "ic iallu", "dsb sy", "isb", options(nostack));
        write(report + 576, disk());
        write(report + 584, exfat::SIZE);
        write(report + 592, code(3));
        write(report + 600, embedded::SIZE);
        write(report + 624, code(4));
        write(report + 632, home::SIZE);
    }
}

fn load(id: u64, file: u64, len: u64, crc: u64) {
    ensure(len > 0 && len <= mmu::PAGE, 0xb0c);
    let dst = code(id);
    let mut i = 0u64;
    unsafe {
        while i < len {
            put(dst + i, byte(file + i));
            i = i + 1;
        }
    }
    ensure(intact(dst, len, crc), 0xb04);
}

pub fn headline() -> u64 {
    let p = ramdisk::headline(disk());
    ensure(p != 0, 0xb05);
    p
}

pub fn start(fb: &Video, report: u64, ram: u64) {
    // Each call is checked against the exact state of this one-shot process.
    // EL0 supplies small integers only. It cannot select other files or MMIO.
    let init = service::Task::application(3, report + 4096, disk());
    init.request(exfat::SIZE, ram, 8, 1, embedded::SIZE);
    let title = headline();
    let mut n = 0u64;
    while n < 121 && unsafe { byte(title + n) } != 0 {
        n = n + 1;
    }
    ensure(n > 0 && n <= 120, 0xb06);
    init.request(n, ram, 9, ram >> 30, embedded::SIZE);
    ensure(ramdisk::ready(disk(), ram), 0xb07);
    init.request(1, ram, 10, 3, embedded::SIZE);
    init.request(2, 0, 11, 4, embedded::SIZE);
    // Only INIT can launch HOME. It has a separate code page, stack and ASID.
    let app = service::Task::application(4, report + HOME_CONTEXT, disk());
    let sizes = ((ram >> 30) << 32) | (exfat::SIZE >> 20);
    app.request(ram, exfat::SIZE, 12, sizes, home::SIZE);
    fb.system_ready(title);
    unsafe {
        write(report + 608, n);
        write(report + 616, 0x08090a0b);
        write(report + 640, sizes);
    }
}

// Neither the first frame nor subsequent frames depend on an input device.
// Validate the actual EL0 return, including its private sequence number.
pub fn present(fb: &Video, report: u64, text: u64, turn: u64) {
    let ctx = report + HOME_CONTEXT;
    let app = service::Task::foreground(ctx);
    app.request(text, 0, 13, text, home::SIZE);
    unsafe {
        ensure(read(ctx + 8) == turn, 0xb0d);
        if turn == 1 {
            fb.home(read(report + 640));
        }
        fb.clock(read(ctx));
        write(report + 648, turn);
    }
}
