//! Minimale Identitätsabbildung für einen Startkern mit 16-KiB-Seiten.
//! Nur das aktuelle Abbild und der Boot-Framebuffer bleiben erreichbar.
use crate::phys::{read, write};
extern "C" {
    static __tables: u8;
    static __guard: u8;
    static __ro: u8;
    static __data: u8;
}
const PAGE: u64 = 16384;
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
                if va >= self.root + 24 * PAGE {
                    return 0;
                }
                self.next = va + PAGE;
                write(slot, va | 3);
            }
            va
        }
    }
    fn map(&mut self, p: u64, rights: u64) -> bool {
        let l2 = self.descend(self.root, p, 36);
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
            write(slot, p | rights);
        }
        true
    }
}
fn test(el: u64, p: u64, store: bool) -> bool {
    let v: u64;
    unsafe {
        if el == 2 {
            if store {
                asm!("at s1e2w, {}",in(reg)p,options(nostack));
            } else {
                asm!("at s1e2r, {}",in(reg)p,options(nostack));
            }
        } else if store {
            asm!("at s1e1w, {}",in(reg)p,options(nostack));
        } else {
            asm!("at s1e1r, {}",in(reg)p,options(nostack));
        }
        asm!("isb","mrs {},par_el1",out(reg)v,options(nostack));
    }
    v & 1 == 0 && v & MASK == p & MASK
}
pub fn start(el: u64, start: u64, end: u64, video: u64, bytes: u64) -> bool {
    let caps: u64;
    unsafe {
        asm!("mrs {},id_aa64mmfr0_el1",out(reg)caps,options(nostack));
    }
    let granule = (caps >> 20) & 15;
    if (granule != 1 && granule != 2) || caps & 15 < 3 {
        return false;
    }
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
        if p != guard && !tab.map(p, flags) {
            return false;
        }
        p = p + PAGE;
    }
    p = video;
    while p < video + bytes {
        if !tab.map(p, VIDEO) {
            return false;
        }
        p = p + PAGE;
    }
    // TTBR0, 47 Bit VA, 42 Bit PA. Tabellenzugriffe nicht cachebar.
    // Index 0 = Normal NC, Index 1 = Device nGnRE.
    let low = 17u64 | (3u64 << 12) | (2u64 << 14) | (1u64 << 23);
    let common = low | (3u64 << 32);
    let host = low | (3u64 << 16) | (1u64 << 31);
    let attrs = 0x0444u64;
    unsafe {
        if el == 2 {
            let hcr: u64;
            asm!("mrs {},hcr_el2",out(reg)hcr,options(nostack));
            let tcr = if hcr & (1u64 << 34) != 0 {
                common
            } else {
                host
            };
            asm!("dsb sy","msr mair_el2,{0}","msr tcr_el2,{1}","msr ttbr0_el2,{2}",
                 "isb","tlbi alle2","dsb sy","isb","mrs x9,sctlr_el2","orr x9,x9,#1",
                 "msr sctlr_el2,x9","isb",in(reg)attrs,in(reg)tcr,in(reg)root,
                 out("x9") _,options(nostack));
        } else {
            asm!("dsb sy","msr mair_el1,{0}","msr tcr_el1,{1}","msr ttbr0_el1,{2}",
                 "isb","tlbi vmalle1","dsb sy","isb","mrs x9,sctlr_el1","orr x9,x9,#1",
                 "msr sctlr_el1,x9","isb",in(reg)attrs,in(reg)common,in(reg)root,
                 out("x9") _,options(nostack));
        }
    }
    test(el, start + PAGE, false)
        && !test(el, start + PAGE, true)
        && !test(el, ro, true)
        && test(el, root, true)
        && !test(el, guard, false)
        && !test(el, 0, false)
        && test(el, video, true)
}
