//! QEMU virt boots this bare-metal ELF with a flattened device tree at
//! the start of RAM. Inspect it before enabling translation. Never follow
//! a guest-supplied pointer or walk into the kernel at offset 0x80000.
//! https://www.qemu.org/docs/master/system/arm/virt.html#hardware-configuration-information
use crate::phys::byte;
const BASE: u64 = 0x4000_0000;
const LIMIT: u64 = 0x80000;
// This board has a fixed layout. A reported range which cannot even
// contain the running monitor is inconsistent with that layout.
fn plausible(n: u64) -> bool {
    n >= crate::pulse::BASE + 10 * 4096 - BASE && n <= (1u64 << 36) - BASE
}
// This word is in the privileged boot page, alongside language and time.
// A raw launch with neither source reports the capacity as unknown.
pub fn boot_capacity() -> u64 {
    let n = unsafe { crate::phys::read(0xc300_d068) };
    if n & 0xfffff == 0 && plausible(n) {
        n
    } else {
        0
    }
}
fn b(p: u64) -> u64 {
    unsafe { byte(BASE + p) }
}
fn word(p: u64) -> u64 {
    (b(p) << 24) | (b(p + 1) << 16) | (b(p + 2) << 8) | b(p + 3)
}
fn wide(p: u64) -> u64 {
    (word(p) << 32) | word(p + 4)
}
fn aligned(n: u64) -> u64 {
    (n + 3) & 0xffff_ffff_ffff_fffc
}
// The board uses a single memory@40000000 node with two address cells
// and two size cells. Do not infer the capacity from the kernel layout.
pub fn capacity() -> u64 {
    if word(0) != 0xd00dfeed {
        return 0;
    }
    let size = word(4);
    let mut at = word(8);
    let names = word(12);
    let end = at + word(36);
    let names_end = names + word(32);
    // Padded trees may advertise a larger totalsize. Only the two
    // bounded sections below are accessed, never the trailing padding.
    if size < 40
        || at < 40
        || names < 40
        || end > size
        || names_end > size
        || end > LIMIT
        || names_end > LIMIT
    {
        return 0;
    }
    let mut depth = 0u64;
    let mut ram = false;
    let mut found = 0u64;
    while at + 4 <= end {
        let kind = word(at);
        at = at + 4;
        match kind {
            1 => {
                let name = at;
                while at < end && b(at) != 0 {
                    at = at + 1;
                }
                if at >= end {
                    return 0;
                }
                depth = depth + 1;
                if depth == 2 {
                    ram = at >= name + 6
                        && word(name) == 0x6d656d6f
                        && b(name + 4) == 114
                        && b(name + 5) == 121
                        && (b(name + 6) == 0 || b(name + 6) == 64);
                }
                at = aligned(at + 1);
            }
            2 => {
                if depth == 0 {
                    return 0;
                }
                if depth == 2 {
                    ram = false;
                }
                depth = depth - 1;
            }
            3 => {
                if at + 8 > end {
                    return 0;
                }
                let len = word(at);
                let key = names + word(at + 4);
                at = at + 8;
                if at + len > end || key >= names_end {
                    return 0;
                }
                if depth == 2 && ram && key + 4 <= names_end && word(key) == 0x72656700 {
                    if len != 16 || wide(at) != BASE || found != 0 {
                        return 0;
                    }
                    found = wide(at + 8);
                    if !plausible(found) || found & 4095 != 0 {
                        return 0;
                    }
                }
                at = aligned(at + len);
            }
            4 => {}
            9 => return if depth == 0 { found } else { 0 },
            _ => return 0,
        }
    }
    0
}
