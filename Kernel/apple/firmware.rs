//! Memory reservations for an Apple handoff. The caller has validated the common
//! boot_args prefix, its physical address, topOfKernelData and the ADT.
use crate::{adt, profile};

extern "C" {
    static __ro: u8;
    static __data: u8;
}

fn segment(prop: u64, base: u64, end: u64) -> bool {
    prop == 0
        || (adt::length(prop) == 16
            && adt::wide(adt::value(prop)) == base
            && adt::wide(adt::value(prop) + 8) == end - base)
}

// iBoot can describe the Mach-O segments individually in /chosen/memory-map.
// Validate the physical ranges after relocation against image.ld. The RAM
// system additionally requires a dedicated Kernel-DATA in system::owned.
// https://asahilinux.org/docs/fw/macho-boot-protocol/
pub fn image(map: u64, start: u64, end: u64) -> bool {
    let text = start + profile::PAGE;
    let ro = (&raw const __ro) as u64;
    let data = (&raw const __data) as u64;
    let hdr = adt::property(map, b"Kernel-_HDR\0" as *const _ as u64);
    let code = adt::property(map, b"Kernel-TEXT\0" as *const _ as u64);
    let constants = adt::property(map, b"Kernel-RODA\0" as *const _ as u64);
    let writable = adt::property(map, b"Kernel-DATA\0" as *const _ as u64);
    let header = adt::property(map, b"Kernel-mach_header\0" as *const _ as u64);
    if !(text < ro && ro < data && data < end)
        || !segment(hdr, start, text)
        || !segment(code, text, ro)
        || !segment(constants, ro, data)
        || !segment(writable, data, end)
    {
        return false;
    }
    // The automatic header record can describe just the header and its
    // five load commands (32 + 288 + 4*72) or include page padding.
    if header != 0
        && !adt::covered(
            map,
            b"Kernel-mach_header\0" as *const _ as u64,
            start,
            608,
            text,
        )
    {
        return false;
    }
    // An unrelated reservation must not intrude into a code or data page.
    let mut prop = map + 8;
    let mut left = adt::cell(map);
    while left != 0 {
        if prop != hdr
            && prop != header
            && prop != code
            && prop != constants
            && prop != writable
            && adt::length(prop) == 16
        {
            let base = adt::wide(adt::value(prop));
            let span = adt::wide(adt::value(prop) + 8);
            if span > 0xffff_ffff_ffff_ffff - base
                || (span != 0 && base < end && base + span > start)
            {
                return false;
            }
        }
        prop = adt::next(prop);
        left = left - 1;
    }
    true
}

// If the firmware publishes /vram/reg, require the full mapped framebuffer,
// including its final 16 KiB translation page, inside the display reservation.
// Older handoffs without this node still undergo Video::valid's DRAM checks.
// https://github.com/AsahiLinux/m1n1/blob/main/src/kboot.c#L1636-L1654
// https://github.com/aurora-silicon/adt-collection/blob/main/live/27.2/t8132-j713.txt#L1045-L1049
pub fn video(root: u64, node: u64, pa: u64, bytes: u64, first: u64, stop: u64) -> bool {
    if node == 0 {
        return true;
    }
    let status = b"status\0" as *const _ as u64;
    if adt::property(node, status) != 0
        && !adt::string(node, status, b"okay\0" as *const _ as u64)
        && !adt::string(node, status, b"ok\0" as *const _ as u64)
    {
        return false;
    }
    let reg = adt::property(node, b"reg\0" as *const _ as u64);
    if !adt::profile_cell(root, b"#address-cells\0" as *const _ as u64, 2)
        || !adt::profile_cell(root, b"#size-cells\0" as *const _ as u64, 2)
        || adt::length(reg) != 16
    {
        return false;
    }
    let base = adt::wide(adt::value(reg));
    let size = adt::wide(adt::value(reg) + 8);
    let mapped = (bytes + profile::PAGE - 1) & 0xffff_ffff_c000;
    crate::inside(base, size, first, stop) && crate::inside(pa, mapped, base, base + size)
}

pub fn dram_size(chosen: u64, map: u64, args: u64, top: u64, revision: u64) -> u64 {
    let base_key = b"dram-base\0" as *const _ as u64;
    let size_key = b"dram-size\0" as *const _ as u64;
    if adt::length(adt::property(chosen, base_key)) != 8 {
        return 0;
    }
    let size = if adt::property(chosen, size_key) != 0 {
        // A malformed or zero property must not select a different source.
        adt::number(chosen, size_key)
    } else {
        // XNU documents bootFlags starting with revision 2. Never guess a
        // legacy layout. See pexpert/pexpert/arm64/boot.h and the RV2/RV3
        // command line lengths in AsahiLinux/m1n1 src/xnuboot.h.
        let command_bytes = match revision {
            2 => 608u64,
            3 => 1024u64,
            _ => return 0,
        };
        // The aligned command area starts at byte 112. Skip bootFlags and
        // require the entire final u64 to fit in both the map and top.
        let offset = 112 + command_bytes + 8;
        if args & 7 != 0
            || top > profile::LIMIT
            || !adt::covered(map, b"BootArgs\0" as *const _ as u64, args, offset + 8, top)
        {
            return 0;
        }
        adt::wide(args + offset)
    };
    if profile::dram(adt::number(chosen, base_key), size) {
        size
    } else {
        0
    }
}
