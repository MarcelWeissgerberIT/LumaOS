//! Early ARM64 kernel for the Apple handoff, running on the boot CPU alone.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../lang.rs"]
pub mod lang;
#[path = "../build/text/apple.inc"]
pub mod text;
#[rustc_builtin_macro]
macro_rules! asm {
    () => {};
}
#[rustc_builtin_macro]
macro_rules! include_bytes {
    () => {};
}
macro_rules! say {
    ($message:literal) => {
        crate::ipc_complete($message as *const _ as u64)
    };
}
#[path = "../font.rs"]
mod font;
#[path = "../ipc.rs"]
mod ipc;
#[path = "../mark.rs"]
mod mark;
#[path = "../phys.rs"]
pub mod phys;
#[path = "../typeface.rs"]
mod typeface;
#[path = "../unifont.rs"]
pub mod unifont;
#[path = "../utf8.rs"]
pub mod utf8;
mod memory {
    #[cfg(system_image)]
    pub use crate::phys::{byte, put};
    pub use crate::phys::{read, write};
}
mod adt;
mod cpu;
#[cfg(system_image)]
#[path = "../exfat.rs"]
pub mod exfat;
mod firmware;
mod keyboard;
mod mmu;
mod mtp;
mod profile;
#[cfg(system_image)]
mod ramdisk;
mod screen;
mod service;
#[cfg(system_image)]
mod system;
mod wlan;
use phys::{read, write};
extern "C" {
    fn fail(code: u64) -> !;
    static __test_page: u8;
    static __report: u8;
}
fn ensure(ok: bool, code: u64) {
    if !ok {
        unsafe { fail(code) }
    }
}
fn ipc_complete(text: u64) {
    let report = (&raw const __report) as u64;
    let mut i = 0u64;
    while i < 127 {
        let c = adt::byte(text + i);
        if c == 0 {
            break;
        }
        unsafe {
            phys::put(report + 256 + i, c);
        }
        i = i + 1;
    }
    unsafe {
        write(report + 88, 1024);
    }
}

// Write and clear only our own unused page. Never probe arbitrary RAM or
// apparently free firmware pages.
fn memory_test(p: u64) -> bool {
    let mut i = 0u64;
    while i < 16384 {
        unsafe {
            write(p + i, 0xa55aa55aa55aa55a + i);
        }
        i = i + 8;
    }
    unsafe {
        asm!("dsb sy", options(nostack));
    }
    i = 0;
    while i < 16384 {
        unsafe {
            if read(p + i) != 0xa55aa55aa55aa55a + i {
                return false;
            }
            write(p + i, 0);
        }
        i = i + 8;
    }
    unsafe {
        asm!("dsb sy", options(nostack));
    }
    i = 0;
    while i < 16384 {
        if unsafe { read(p + i) } != 0 {
            return false;
        }
        i = i + 8;
    }
    true
}
fn mailbox(p: u64) {
    ipc::preflight(p, 2);
    let sender = ipc::Endpoint::grant(p, 2);
    let receiver = ipc::Endpoint::grant(p, 3);
    let mut got = 0u64;
    let mut i = 0u64;
    while i < 1024 {
        ensure(sender.call(1, 6, 2, i, &mut got) == 1, 0x511);
        ensure(receiver.call(17, 7, 3, 0, &mut got) == 1 && got == i, 0x512);
        i = i + 1;
    }
    ipc::finish(p, 2);
}
use profile::{aligned, LIMIT};
fn inside(base: u64, n: u64, start: u64, stop: u64) -> bool {
    base >= start && base <= stop && n > 0 && n <= stop - base
}
#[no_mangle]
pub extern "C" fn apple_main(args: u64, el: u64, start: u64, end: u64, report: u64) -> u64 {
    unsafe {
        write(report + 16, el);
    }
    // The firmware ABI guarantees a readable boot header. Reject obvious pointer
    // errors before the first access.
    if !aligned(start)
        || end >= LIMIT
        || args < end
        || args > LIMIT - 108
        || args - end > 0x40000000
        || args & 7 != 0
    {
        return 1;
    }
    let version = adt::cell(args);
    let revision = version & 65535;
    if revision < 1 || revision > 3 || (version >> 16 != 1 && version >> 16 != 2) {
        return 2;
    }
    let virt = unsafe { read(args + 8) };
    let phys = unsafe { read(args + 16) };
    let ram = unsafe { read(args + 24) };
    let top = unsafe { read(args + 32) };
    if !aligned(virt)
        || virt >> 48 != 65535
        || !aligned(phys)
        || !aligned(top)
        || !inside(phys, ram, 0, LIMIT)
        || start < phys
        || !inside(args, 108, end, top)
        || top > phys + ram
    {
        return 3;
    }
    let va = unsafe { read(args + 96) };
    let n = adt::cell(args + 104);
    if va < virt || (va & 3) != 0 || va - virt >= ram || n < 8 || n > 0x1000000 {
        return 4;
    }
    let adt_pa = phys + (va - virt);
    if !inside(adt_pa, n, phys, start) {
        return 4;
    }
    let mut tree = adt::Tree::new();
    if !tree.read(adt_pa, n) {
        return 5;
    }
    unsafe {
        write(report + 24, version);
        write(report + 32, tree.nodes);
        write(report + 40, tree.wlan);
    }
    let base = adt::number(tree.chosen, b"dram-base\0" as *const _ as u64);
    let size = firmware::dram_size(tree.chosen, tree.map, args, top, revision);
    if !profile::dram(base, size)
        || !inside(phys, ram, base, base + size)
        || !adt::covered(
            tree.map,
            b"DeviceTree\0" as *const _ as u64,
            adt_pa,
            n,
            start,
        )
        || !adt::covered(tree.map, b"BootArgs\0" as *const _ as u64, args, 108, top)
    {
        return 6;
    }
    #[cfg(system_image)]
    if !tree.air || !system::owned(tree.map, start, end, args) {
        return 0xb01;
    }
    if tree.air && !firmware::image(tree.map, start, end) {
        return 0xb01;
    }
    let fb = screen::Video::load(args + 40, tree.air);
    if !fb.valid(phys + ram, base + size)
        || (tree.air
            && !firmware::video(
                adt_pa,
                tree.vram,
                fb.pa,
                fb.bytes(),
                phys + ram,
                base + size,
            ))
    {
        return 7;
    }
    let page = (&raw const __test_page) as u64;
    unsafe {
        write(report + 48, base);
        write(report + 56, size);
        write(report + 64, fb.depth);
        write(report + 72, page);
    }
    if !memory_test(page) {
        return 8;
    }
    if !mmu::supported() {
        return 9;
    }
    let midr: u64;
    unsafe {
        asm!("mrs {},midr_el1",out(reg)midr,options(nostack));
        write(report + 112, midr);
    }
    #[cfg(system_image)]
    if !system::valid_payload() {
        return 0xb02;
    }
    // On J713, establish visible progress while still on the firmware's
    // physical addressing. Never draw before identity, range and CPU checks.
    if tree.air {
        if !cpu::prepare(midr, report) {
            return 10;
        }
        fb.first_frame(report, midr >> 24 == 0x61);
    }
    #[cfg(system_image)]
    system::prepare(report);
    let input = tree.input.bind(tree.air, tree.chosen, base, size);
    if !mmu::start(start, end, fb.pa, fb.bytes(), input == mtp::ACTIVE) {
        return 9;
    }
    if tree.air {
        fb.progress(report, 2);
    }
    unsafe {
        write(report + 80, 16384);
    }
    mailbox(page);
    if tree.air {
        fb.progress(report, 3);
    } else {
        fb.show(el, size, tree.nodes, tree.wlan, midr >> 24 == 0x61);
    }
    #[cfg(system_image)]
    system::start(&fb, report, size);
    service::run(&fb, report, input)
}
