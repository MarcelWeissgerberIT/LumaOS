//! DRAM extent for an Apple handoff. The caller has validated the common
//! boot_args prefix, its physical address, topOfKernelData and the ADT.
use crate::{adt, profile};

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
