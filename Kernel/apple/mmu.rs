//! One EL1 address space with shared privileged mappings. Each service has a 16
//! KiB root table and maps its private EL0 data and stack page at the same
//! virtual address.
use crate::phys::{read, write};
extern "C" {
    static __tables: u8;
    static __guard: u8;
    static __ro: u8;
    static __data: u8;
    static __el0: u8;
    static __private: u8;
}
pub const PAGE: u64 = 16384;
pub const TEXT: u64 = 1u64 << 45;
pub const STACK: u64 = TEXT + 2 * PAGE;
const USER_RX: u64 = 0xfc3 | (1u64 << 53);
const USER_RW: u64 = 0xf43 | (3u64 << 53);
const RW: u64 = 0x703 | (3u64 << 53);
const RX: u64 = 0x783;
const RO: u64 = RX | (3u64 << 53);
const VIDEO: u64 = 0x707 | (3u64 << 53);
const MASK: u64 = 0xffffffffc000;
struct Tables {
    root: u64,
    next: u64,
}
impl Tables {
    fn descend(&mut self, base: u64, address: u64, shift: u64) -> u64 {
        let slot = base + ((address >> shift) & 2047) * 8;
        unsafe {
            let mut va = read(slot) & MASK;
            if va == 0 {
                va = self.next;
                if va >= self.root + 30 * PAGE {
                    return 0;
                }
                self.next = va + PAGE;
                write(slot, va | 3);
            }
            va
        }
    }
    fn alias(&mut self, root: u64, p: u64, pa: u64, rights: u64) -> bool {
        let l2 = self.descend(root, p, 36);
        if l2 == 0 {
            return false;
        }
        let l3 = self.descend(l2, p, 25);
        if l3 == 0 {
            return false;
        }
        let slot = l3 + ((p >> 14) & 2047) * 8;
        unsafe {
            if read(slot) != 0 {
                return false;
            }
            write(slot, pa | rights);
        }
        true
    }
}
fn test(p: u64, store: bool) -> bool {
    let v: u64;
    unsafe {
        if store {
            asm!("at s1e1w, {}",in(reg)p,options(nostack));
        } else {
            asm!("at s1e1r, {}",in(reg)p,options(nostack));
        }
        asm!("isb","mrs {},par_el1",out(reg)v,options(nostack));
    }
    v & 1 == 0 && v & MASK == p & MASK
}
pub fn table(id: u64) -> u64 {
    let root = (&raw const __tables) as u64;
    if id == 0 {
        return root;
    }
    crate::ensure(id <= 2, 0xa10);
    (root + (29 + id) * PAGE) | (id << 48)
}
pub fn data(id: u64) -> u64 {
    crate::ensure(id > 0 && id <= 2, 0xa11);
    (&raw const __private) as u64 + (id - 1) * PAGE
}
pub fn supported() -> bool {
    let caps: u64;
    unsafe {
        asm!("mrs {},id_aa64mmfr0_el1",out(reg)caps,options(nostack));
    }
    let granule = (caps >> 20) & 15;
    (granule == 1 || granule == 2) && caps & 15 >= 3
}
pub fn start(start: u64, end: u64, video: u64, bytes: u64, input: bool) -> bool {
    let root = (&raw const __tables) as u64;
    let guard = (&raw const __guard) as u64;
    let ro = (&raw const __ro) as u64;
    let rw = (&raw const __data) as u64;
    let mut tab = Tables {
        root,
        next: root + PAGE,
    };
    let mut p = start;
    while p < end {
        let flags = if p == start || (p >= ro && p < rw) {
            RO
        } else if p >= rw {
            RW
        } else {
            RX
        };
        if p != guard && !tab.alias(root, p, p, flags) {
            return false;
        }
        p = p + PAGE;
    }
    p = video;
    while p < video + bytes {
        if !tab.alias(root, p, p, VIDEO) {
            return false;
        }
        p = p + PAGE;
    }
    // The J713 receive FIFO has a dedicated privileged, read-only, XN
    // mapping. MAIR attribute 2 is Device-nGnRnE (no posted accesses).
    let fifo = crate::mtp::DATA;
    if input && !tab.alias(root, fifo, fifo, RO | 8) {
        return false;
    }
    // ASIDs 1 and 2 are reserved. The 32nd and 31st pages hold their table roots
    // and stay out of the free pool.
    let mut id = 1u64;
    while id <= 2 {
        let target = table(id) & MASK;
        let mut at = 0u64;
        while at < PAGE {
            unsafe {
                write(target + at, read(root + at));
            }
            at = at + 8;
        }
        if !tab.alias(target, TEXT, (&raw const __el0) as u64, USER_RX)
            || !tab.alias(target, STACK, data(id), USER_RW)
        {
            return false;
        }
        id = id + 1;
    }
    // TTBR0 uses 47-bit VAs, 42-bit PAs and non-cacheable table walks. Index 0
    // selects Normal NC and index 1 selects Device nGnRE.
    let tcr = 17u64 | (3u64 << 12) | (2u64 << 14) | (1u64 << 23) | (3u64 << 32);
    let attrs = 0x0444u64;
    unsafe {
        asm!("dsb sy","msr mair_el1,{0}","msr tcr_el1,{1}","msr ttbr0_el1,{2}",
             "isb","tlbi vmalle1","dsb sy","isb","mrs x9,sctlr_el1","orr x9,x9,#1",
             "msr sctlr_el1,x9","isb",in(reg)attrs,in(reg)tcr,in(reg)root,
             out("x9") _,options(nostack));
    }
    test(start + PAGE, false)
        && (!input || (test(fifo, false) && !test(fifo, true)))
        && !test(start + PAGE, true)
        && !test(ro, true)
        && test(root, true)
        && !test(guard, false)
        && !test(0, false)
        && test(video, true)
        && !test(STACK, false)
}
