//! LumaSystem runs entirely in the firmware-loaded image. No guessed free
//! RAM, disk controller, external filesystem or USB device is needed.
use crate::phys::{byte, put, write};
use crate::{adt, ensure, exfat, mmu, ramdisk, screen::Video, service, text::boot};
#[path = "../build/apple/embedded.inc"]
mod embedded;

extern "C" {
    static __data: u8;
    static __ramdisk: u8;
    static __init_exec: u8;
}
fn disk() -> u64 {
    (&raw const __ramdisk) as u64
}
pub fn code() -> u64 {
    (&raw const __init_exec) as u64
}

// Require a dedicated DATA mapping for this exact image. Reject conflicting
// reservations even if the outer boot_args memory window looks plausible.
pub fn owned(map: u64, start: u64, end: u64, args: u64) -> bool {
    let data = (&raw const __data) as u64;
    let slot = adt::property(map, b"Kernel-DATA\0" as *const _ as u64);
    if data <= start
        || code() < data
        || code() + mmu::PAGE > disk()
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

fn intact(src: u64) -> bool {
    // CRC-32 is a packaging check, not a code signature.
    let mut crc = 0xffff_ffffu64;
    let mut i = 0u64;
    while i < embedded::SIZE {
        crc = xor(crc, unsafe { byte(src + i) });
        let mut bit = 0u64;
        while bit < 8 {
            crc = xor(crc >> 1, (crc & 1) * 0xedb8_8320);
            bit = bit + 1;
        }
        i = i + 1;
    }
    xor(crc, 0xffff_ffff) == embedded::CRC
}

pub fn valid_payload() -> bool {
    intact(embedded::INIT as *const _ as u64)
}

pub fn prepare(report: u64) {
    let file = ramdisk::prepare(
        disk(),
        embedded::INIT as *const _ as u64,
        embedded::SIZE,
        boot::AIR_SYSTEM as *const _ as u64,
    );
    ensure(file != 0, 0xb03);
    // Copy from the reopened file into a fresh 16 KiB page before enabling
    // translation. No mutable filesystem page can ever be executed at EL0.
    let mut i = 0u64;
    unsafe {
        while i < embedded::SIZE {
            put(code() + i, byte(file + i));
            i = i + 1;
        }
        asm!("dsb sy", "ic iallu", "dsb sy", "isb", options(nostack));
        ensure(intact(code()), 0xb04);
        write(report + 576, disk());
        write(report + 584, exfat::SIZE);
        write(report + 592, code());
        write(report + 600, embedded::SIZE);
    }
}

pub fn headline() -> u64 {
    let p = ramdisk::headline(disk());
    ensure(p != 0, 0xb05);
    p
}

pub fn start(fb: &Video, report: u64, ram: u64) {
    // Each call is checked against the exact state of this one-shot process.
    // EL0 supplies small integers only. It cannot select other files or MMIO.
    let init = service::Task::first(report + 4096, disk());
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
    fb.system_ready(title);
    unsafe {
        write(report + 608, n);
        write(report + 616, 0x08090a);
    }
}
