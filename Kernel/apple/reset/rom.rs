//! Test-only reset ROM for QEMU virt. This is NOT a Mac bootloader.
//! No host PC injection, bootstrap OS, drive, UART or keyboard is needed.
//! The ROM models one fixed, synthetic J713 memory map. It cannot change
//! boot policy or model Apple's trust decisions and firmware services.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../../lang.rs"]
pub mod lang;
#[rustc_builtin_macro]
macro_rules! asm {
    () => {};
}
#[rustc_builtin_macro]
macro_rules! global_asm {
    () => {};
}
#[path = "../../phys.rs"]
mod phys;
use phys::{byte, put, read, write};

global_asm!(
    ".section .reset,\"ax\"",
    ".global reset",
    "reset:",
    "msr daifset, #15",
    "msr spsel, #1",
    "mov x0, #0x40200000",
    "mov sp, x0",
    "b cold_start",
    ".text"
);

// The two high RAM windows are QEMU DIMMs. The remaining 16 GiB profile
// is descriptive only. The boot CPU never probes gaps between windows.
const RECORD: u64 = 0x40100000;
const SOURCE: u64 = 0x8000;
const PAGE: u64 = 0x4000;
const HIGH: u64 = 1 << 40;
const RAM: u64 = 16 << 30;
const PHYS: u64 = HIGH + (32 << 20);
const IMAGE: u64 = PHYS + (8 << 20);
const TREE: u64 = IMAGE - 0x80000;
const ARGS: u64 = IMAGE + (34 << 20);
const END: u64 = HIGH + RAM - (32 << 20);
const FB: u64 = END + (4 << 20);
const VIRT: u64 = 0xfffffe0000000000;
const UNSLID: u64 = 0xfffffe0007004000;

fn stop(code: u64) -> ! {
    unsafe {
        write(RECORD, code);
        asm!("dsb sy", "2: wfe", "b 2b", options(noreturn, nostack));
    }
}

// Read only fixed, aligned flash offsets until *every* segment is checked.
// A malformed image must never select an address outside the fixed slot.
fn image_word(pos: u64) -> u64 {
    unsafe { read(SOURCE + pos) }
}
fn segment(i: u64, pos: u64) -> u64 {
    image_word(320 + i * 72 + pos)
}

fn validate(size: u64) -> u64 {
    if size < 32 << 20
        || size > 33 << 20
        || size & (PAGE - 1) != 0
        || image_word(0) != 0x0100000c_feedfacf
        || image_word(8) != 0x0000000c_00000002
        || image_word(16) != 0x00000240_00000005
        || image_word(24) != 4
        || image_word(32) != 0x00000120_00000005
        || image_word(40) != 0x00000044_00000006
    {
        stop(0xe01);
    }
    let entry = image_word(304);
    if entry != UNSLID + PAGE + 64 || image_word(312) != 0 {
        stop(0xe02);
    }
    let mut i = 0u64;
    let mut cursor = 0u64;
    while i < 4 {
        let name = match i {
            0 => 0x5244485fu64, // _HDR
            1 => 0x54584554,
            2 => 0x41444f52,
            _ => 0x41544144,
        };
        let perm = if i == 1 {
            5u64
        } else if i == 3 {
            3u64
        } else {
            1u64
        };
        let len = segment(i, 32);
        if segment(i, 0) != 0x4800000019
            || segment(i, 8) != name
            || segment(i, 16) != 0
            || segment(i, 24) != UNSLID + cursor
            || segment(i, 40) != cursor
            || segment(i, 48) != len
            || segment(i, 56) != perm | (perm << 32)
            || segment(i, 64) != 0
            || len == 0
            || len > size - cursor
            || len & (PAGE - 1) != 0
            || (i == 0 && len != PAGE)
            || (i == 3 && len != 49 * PAGE + (32 << 20))
        {
            stop(0xe03);
        }
        cursor = cursor + len;
        i = i + 1;
    }
    if cursor != size {
        stop(0xe04);
    }
    IMAGE + (entry - UNSLID)
}

// ADT properties are only four-byte aligned. Emit them bytewise before
// enabling translation. All keys and values below are ROM constants.
struct Tree {
    at: u64,
}
impl Tree {
    fn number(&mut self, value: u64, bytes: u64) {
        let mut i = 0u64;
        while i < bytes {
            unsafe {
                put(self.at, value >> (8 * i));
            }
            self.at = self.at + 1;
            i = i + 1;
        }
    }
    fn string(&mut self, src: u64, bytes: u64) {
        let mut i = 0u64;
        let mut c = 1u64;
        while i < bytes {
            unsafe {
                if c != 0 {
                    c = byte(src + i);
                }
                put(self.at, c);
            }
            self.at = self.at + 1;
            i = i + 1;
        }
    }
    fn property(&mut self, key: u64, count: u64) {
        if self.at + 68 > TREE + PAGE {
            stop(0xe05);
        }
        self.string(key, 32);
        self.number(count, 4);
    }
    fn text(&mut self, key: u64, value: u64) {
        self.property(key, 32);
        self.string(value, 32);
    }
    fn cell(&mut self, key: u64, value: u64) {
        self.property(key, 4);
        self.number(value, 4);
    }
    fn range(&mut self, key: u64, addr: u64, size: u64) {
        self.property(key, 16);
        self.number(addr, 8);
        self.number(size, 8);
    }
    fn node(&mut self, name: u64, props: u64, children: u64) {
        self.number(props + 1, 4);
        self.number(children, 4);
        self.text(b"name\0" as *const _ as u64, name);
    }
}

macro_rules! key {
    ($s:literal) => {
        $s as *const _ as u64
    };
}
fn tree() -> u64 {
    let mut dt = Tree { at: TREE };
    dt.node(key!(b"device-tree\0"), 5, 3);
    dt.text(key!(b"model\0"), key!(b"Mac16,12\0"));
    dt.text(key!(b"target-type\0"), key!(b"J713\0"));
    dt.text(key!(b"platform-name\0"), key!(b"t8132\0"));
    dt.cell(key!(b"#address-cells\0"), 2);
    dt.cell(key!(b"#size-cells\0"), 2);
    dt.node(key!(b"chosen\0"), 3, 1);
    dt.cell(key!(b"chip-id\0"), 0x8132);
    dt.cell(key!(b"board-id\0"), 0x2c);
    dt.property(key!(b"dram-base\0"), 8);
    dt.number(HIGH, 8); // Use the physical size in revision 3 boot_args.
    dt.node(key!(b"memory-map\0"), 7, 0);
    dt.range(key!(b"DeviceTree\0"), TREE, PAGE);
    dt.range(key!(b"BootArgs\0"), ARGS, PAGE);
    dt.range(key!(b"Kernel-mach_header\0"), IMAGE, 608);
    let mut i = 0u64;
    while i < 4 {
        let k = match i {
            0 => key!(b"Kernel-_HDR\0"),
            1 => key!(b"Kernel-TEXT\0"),
            2 => key!(b"Kernel-RODA\0"),
            _ => key!(b"Kernel-DATA\0"),
        };
        dt.range(k, IMAGE + segment(i, 40), segment(i, 32));
        i = i + 1;
    }
    dt.node(key!(b"arm-io\0"), 0, 0);
    dt.node(key!(b"vram\0"), 1, 0);
    dt.range(key!(b"reg\0"), FB, 20 << 20);
    dt.at - TREE
}

#[no_mangle]
pub extern "C" fn cold_start() -> ! {
    unsafe {
        write(RECORD, 0);
        write(RECORD + 40, read(RECORD + 40) + 1);
    }
    let size = unsafe { read(PAGE) };
    let pc = validate(size);
    let mut i = 0u64;
    unsafe {
        // QEMU flash is mapped as a device. All reads are aligned.
        while i < size {
            write(IMAGE + i, read(SOURCE + i));
            i = i + 8;
        }
        let bytes = tree();
        let mut j = 0u64;
        while j < PAGE {
            write(ARGS + j, 0);
            j = j + 8;
        }
        write(ARGS, 0x20003);
        write(ARGS + 8, VIRT);
        write(ARGS + 16, PHYS);
        write(ARGS + 24, END - PHYS);
        write(ARGS + 32, ARGS + PAGE);
        write(ARGS + 40, FB);
        write(ARGS + 48, 1);
        write(ARGS + 56, 10368);
        write(ARGS + 64, 2560);
        write(ARGS + 72, 1664);
        write(ARGS + 80, 30 | (2u64 << 16));
        write(ARGS + 96, VIRT + (TREE - PHYS));
        write(ARGS + 104, bytes);
        write(ARGS + 1144, RAM);
        write(RECORD + 8, pc);
        write(RECORD + 16, ARGS);
        write(RECORD + 24, size);
        write(RECORD + 32, IMAGE + segment(3, 40));
        write(RECORD, 1);
        asm!("dsb sy", "ic iallu", "dsb sy", "isb", "br x1",
            in("x0") ARGS, in("x1") pc, options(noreturn, nostack));
    }
}
