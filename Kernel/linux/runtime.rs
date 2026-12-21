//! Short-lived synchronous EL0 process on CPU 0. The caller has validated the
//! ELF header, segment bounds and immutable source length. All user data is
//! copied into dedicated, cleared frames. Auxiliary vector numbers follow the
//! Linux ABI.
//! <https://github.com/torvalds/linux/blob/master/include/uapi/linux/auxvec.h>
use crate::memory::{byte, put, read, write, Frames, PAGE};
use crate::mmu::{self, USER_RW, USER_RX};
use crate::text::agent as messages;

const FIRST: u64 = 0x10000;
const END: u64 = 0x20000000;
const ANON: u64 = 0x3e000000;
const SMALL: u64 = 0x30000000;
// After load(), all ELF data resides in its final pages. Only a Codex session
// may reuse the transfer area for private pages, zeroed before allocation.
pub(super) fn end() -> u64 {
    if super::session::active() {
        ANON
    } else {
        SMALL
    }
}
fn physical(va: u64) -> u64 {
    if va < SMALL {
        BASE + va
    } else {
        super::IMAGE + (va - SMALL)
    }
}
const BASE: u64 = 0x50000000;
const SEED: u64 = 0xcf00a000;
const DEBUG: u64 = 0xcf009000;
const TOP: u64 = 0x40000000;
const STACK: u64 = TOP - 512 * PAGE;
const MASK: u64 = 0xfffff000; // Physical frames lie below 4 GiB.
const RO: u64 = USER_RX | (1u64 << 54);
const TABLE: u64 = 3;
const ASID: u64 = 138;
const BIT: u64 = 1u64 << 11;
const BAD: u64 = 256;
const BUSY: u64 = 257;
const TIMEOUT: u64 = 258;
const TRAP: u64 = 259;
const DENIED: u64 = 260;
extern "C" {
    static mut __program_asids: u64;
    fn timer_init();
    fn timer_stop();
    fn run_user(ctx: u64, deadline: u64) -> u64;
}

// The table argument refers only to the private L2 table for the first GiB. The
// result is valid only up to the next page boundary.
pub(super) fn resolve(table: u64, va: u64, writable: bool) -> u64 {
    if !((va >= FIRST && va < ANON) || (va >= STACK && va < TOP)) {
        return 0;
    }
    unsafe {
        let l2 = read(table + (va >> 21) * 8);
        if l2 & 3 != TABLE {
            return 0;
        }
        let pte = read((l2 & MASK) + ((va >> 12) & 511) * 8);
        let pa = pte & MASK;
        let flags = pte - pa;
        if flags == USER_RW || (!writable && (flags == USER_RX || flags == RO)) {
            return pa + (va & 4095);
        }
    }
    0
}

pub(super) fn executable(table: u64, va: u64) -> bool {
    if va & 3 != 0 || va >= END || resolve(table, va, false) == 0 {
        return false;
    }
    let pte = unsafe { read(slot(table, va)) };
    pte - (pte & MASK) == USER_RX
}

pub(super) fn now() -> u64 {
    let n: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0",out(reg)n,options(nostack));
    }
    n
}

// IRQs are masked in EL1. WFI still returns on a pending timer interrupt. Reset
// the PPI before reentering EL0.
pub(super) fn idle(ticks: u64) {
    let start = now();
    unsafe {
        asm!("msr cntp_tval_el0, {}", "msr cntp_ctl_el0, {}", "isb", "wfi",
            in(reg)ticks,in(reg)1u64,options(nostack));
        timer_init();
    }
    crate::pulse_cpu::idle(start);
}

pub(super) fn expired(deadline: u64) -> bool {
    now() >= deadline
}

fn copy(dst: u64, src: u64, n: u64) {
    let chunks = n >> 6;
    if chunks != 0 {
        unsafe {
            asm!("2:", "ldp x9,x10,[{s}]", "ldp x11,x12,[{s},#16]",
                 "ldp x13,x14,[{s},#32]", "ldp x15,x16,[{s},#48]",
                 "stp x9,x10,[{d}]", "stp x11,x12,[{d},#16]",
                 "stp x13,x14,[{d},#32]", "stp x15,x16,[{d},#48]",
                 "add {s},{s},#64","add {d},{d},#64","subs {n},{n},#1","b.ne 2b",
                 s=inout(reg)src=>_,d=inout(reg)dst=>_,n=inout(reg)chunks=>_,
                 out("x9") _,out("x10") _,out("x11") _,out("x12") _,out("x13") _,
                 out("x14") _,out("x15") _,out("x16") _,options(nostack));
        }
    }
    crate::vault::copy(dst + (chunks << 6), src + (chunks << 6), n & 63);
}

fn clear(pa: u64) {
    unsafe {
        asm!("2:", "stp xzr,xzr,[{p}]", "stp xzr,xzr,[{p},#16]",
            "stp xzr,xzr,[{p},#32]", "stp xzr,xzr,[{p},#48]",
            "add {p},{p},#64","subs {n},{n},#1","b.ne 2b",
            p=inout(reg)pa=>_, n=inout(reg)64u64=>_, options(nostack));
    }
}

fn flush() {
    unsafe {
        asm!("dsb ishst","tlbi aside1is, {}","dsb ish","isb",in(reg)(ASID << 48),options(nostack));
    }
}

fn slot(table: u64, va: u64) -> u64 {
    (unsafe { read(table + (va >> 21) * 8) } & MASK) + ((va >> 12) & 511) * 8
}

// Eight RAM files reserved for the embedded database's WAL index. Only
// explicitly bound pages are eligible. Physical memory stays reserved until
// session end even after unlink or munmap.
fn shared_page(pa: u64) -> bool {
    pa >= 0xcfe80000 && pa < 0xcff00000
}
pub(super) fn shared(table: u64, len: u64, fd: u64, prot: u64, off: u64) -> u64 {
    if len == 0 || len > 65536 || (len | off) & 4095 != 0 || prot != 3 {
        return 0;
    }
    let va = free_range(table, len);
    if va == 0 {
        return 0;
    }
    let pa = super::home::shared(fd, len, prot, off);
    if !shared_page(pa) || pa & 4095 != 0 || !shared_page(pa + len - 1) {
        return 0;
    }
    let mut i = 0u64;
    while i < len {
        unsafe {
            write(slot(table, va + i), (pa + i) | USER_RW);
        }
        i = i + PAGE;
    }
    flush();
    va
}
pub(super) fn free_range(table: u64, len: u64) -> u64 {
    let mut at = 0x22000000u64;
    let mut start = at;
    while at < end() {
        let used = unsafe { read(slot(table, at)) };
        at = at + PAGE;
        if used != 0 {
            start = at;
        } else if at - start >= len {
            return start;
        }
    }
    0
}
// Anonymous pages only. ELF, RELRO, the guard region and the stack stay out of
// reach. PROT_NONE keeps the physical address in an invalid PTE.
fn change(table: u64, va: u64, len: u64, prot: u64, action: u64) -> bool {
    if va < END
        || va >= end()
        || len == 0
        || len > end() - va
        || (va | len) & 4095 != 0
        || (prot != 0 && prot != 1 && prot != 3)
    {
        return false;
    }
    let end = va + len;
    let flags = if prot == 3 {
        USER_RW
    } else if prot == 1 {
        RO
    } else {
        0
    };
    unsafe {
        let mut a = va;
        while a < end {
            let p = read(slot(table, a));
            if (action == 0 && p != 0) || (action == 1 && p == 0) {
                return false;
            }
            a = a + PAGE;
        }
        if action != 0 {
            a = va;
            while a < end {
                let p = slot(table, a);
                write(p, read(p) & MASK);
                a = a + PAGE;
            }
            flush();
        }
        a = va;
        while a < end {
            let p = slot(table, a);
            if action == 2 {
                if read(p) != 0 {
                    if !shared_page(read(p) & MASK) {
                        clear(read(p) & MASK);
                        crate::pulse_ram::release(PAGE);
                    }
                    write(p, 0);
                }
            } else {
                if action == 0 {
                    clear(physical(a));
                    crate::pulse_ram::allocate(PAGE);
                }
                let pa = if action == 1 {
                    read(p) & MASK
                } else {
                    physical(a)
                };
                write(p, pa | flags);
            }
            a = a + PAGE;
        }
        flush();
    }
    true
}

#[allow(dead_code)]
pub(super) fn map(table: u64, va: u64, len: u64, prot: u64) -> bool {
    change(table, va, len, prot, 0)
}
#[allow(dead_code)]
pub(super) fn protect(table: u64, va: u64, len: u64, prot: u64) -> bool {
    change(table, va, len, prot, 1)
}
#[allow(dead_code)]
pub(super) fn unmap(table: u64, va: u64, len: u64) -> bool {
    change(table, va, len, 0, 2)
}

fn budget(src: u64, count: u64, entry: u64) -> u64 {
    if count == 0 || count > 16 || entry & 3 != 0 {
        return 0;
    }
    let mut pages = 0u64;
    let mut tables = 0u64;
    let mut last = 0xffffu64;
    let mut executable = false;
    let mut ph = src + 64;
    while ph < src + 64 + count * 56 {
        unsafe {
            let kind = read(ph);
            if kind & 0xffffffff == 1 {
                let flags = kind >> 32;
                let start = read(ph + 16);
                let file = read(ph + 32);
                let size = read(ph + 40);
                if start < FIRST
                    || start >= END
                    || size == 0
                    || size > END - start
                    || file > size
                    || flags < 4
                    || flags > 6
                {
                    return 0;
                }
                {
                    let mut region = start >> 21;
                    let limit = start + size - 1;
                    pages = pages + (limit >> 12) + 1 - (start >> 12);
                    while region <= limit >> 21 {
                        if last != region {
                            last = region;
                            tables = tables + 1;
                        }
                        region = region + 1;
                    }
                    if flags == 5 && entry >= start && file >= 4 && entry - start <= file - 4 {
                        executable = true;
                    }
                }
            }
        }
        ph = ph + 56;
    }
    // Root, L2, context, stack L3, 512 stack pages and up to 240 anonymous L3
    // tables.
    if executable && pages <= 384 * 256 {
        516 + ((end() - END) >> 21) + tables
    } else {
        0
    }
}

fn page(frames: &mut Frames, table: u64, va: u64, flags: u64) -> u64 {
    unsafe {
        let slot = table + (va >> 21) * 8;
        if read(slot) == 0 {
            write(slot, frames.need(ASID) | TABLE);
        } else if read(slot) & 3 != TABLE {
            return 0;
        }
        let pte = (read(slot) & MASK) + ((va >> 12) & 511) * 8;
        if read(pte) != 0 {
            return 0; // Segments must never share a page.
        }
        let pa = if va >= STACK {
            frames.need(ASID)
        } else {
            clear(BASE + va);
            crate::pulse_ram::allocate(PAGE);
            BASE + va
        };
        write(pte, pa | flags);
        pa
    }
}

fn load(frames: &mut Frames, table: u64, src: u64, count: u64) -> bool {
    let ctr: u64;
    unsafe {
        asm!("mrs {},ctr_el0",out(reg)ctr,options(nostack));
    }
    let line = 4u64 << ((ctr >> 16) & 15);
    let mut ph = src + 64;
    while ph < src + 64 + count * 56 {
        unsafe {
            let kind = read(ph);
            if kind & 0xffffffff == 1 && read(ph + 40) != 0 {
                let flags = match kind >> 32 {
                    5 => USER_RX,
                    6 => USER_RW,
                    _ => RO,
                };
                let base = read(ph + 16);
                let source = src + read(ph + 8);
                let end = base + read(ph + 40);
                let file_end = base + read(ph + 32);
                let mut va = base & MASK;
                while va < end {
                    let pa = page(frames, table, va, flags);
                    if pa == 0 {
                        return false;
                    }
                    let from = if va < base { base } else { va };
                    let to = if va + PAGE < file_end {
                        va + PAGE
                    } else {
                        file_end
                    };
                    if from < to {
                        copy(pa + (from - va), source + (from - base), to - from);
                    }
                    if flags == USER_RX {
                        let mut p = pa;
                        while p < pa + PAGE {
                            asm!("dc cvau, {}",in(reg)p,options(nostack));
                            p = p + line;
                        }
                    }
                    va = va + PAGE;
                }
            }
        }
        ph = ph + 56;
    }
    // Apply GNU_RELRO after loading and before first activating TTBR0.
    ph = src + 64;
    while ph < src + 64 + count * 56 {
        unsafe {
            if read(ph) & 0xffffffff == 0x6474e552 {
                let start = read(ph + 16);
                let mut va = start & MASK;
                let end = start + read(ph + 40);
                if start < FIRST || end > END || end <= start || end & 4095 != 0 {
                    return false;
                }
                while va < end {
                    if resolve(table, va, true) == 0 {
                        return false;
                    }
                    write(slot(table, va), (BASE + va) | RO);
                    va = va + PAGE;
                }
            }
        }
        ph = ph + 56;
    }
    // Data was written through EL1 and runs at different virtual addresses.
    // Invalidate all I-cache aliases on the sole CPU executing the process.
    unsafe {
        asm!("dsb ish", "ic iallu", "dsb ish", "isb", options(nostack));
    }
    true
}

fn aux(p: u64, key: u64, value: u64) -> u64 {
    unsafe {
        write(p, key);
        write(p + 8, value);
    }
    p + 16
}

// The top stack frame holds the 16-byte-aligned initial SP, up to 64 argument
// pointers, the auxiliary vector, optional PHDRs and argument strings.
fn stack(top_page: u64, src: u64, count: u64, argv: u64, n: u64) -> bool {
    let sp = top_page + PAGE - 3072;
    let strings = top_page + PAGE - 128;
    let mut argc = 0u64;
    let mut word = false;
    let mut used = 0u64;
    let mut i = 0u64;
    unsafe {
        while i < n {
            let c = byte(argv + i);
            if c < 32 || c > 126 || (i == 0 && c == 32) {
                return false;
            }
            if c == 32 {
                if word {
                    used = used + 1;
                }
                word = false;
            } else {
                if !word {
                    argc = argc + 1;
                    write(sp + argc * 8, TOP - 128 + used);
                    word = true;
                }
                put(strings + used, c);
                used = used + 1;
            }
            i = i + 1;
        }
        write(sp, argc);
        // Make a separate copy for ELF files without mapped PHDRs.
        let mut phdr = 0u64;
        let mut p = src + 64;
        while p < src + 64 + 56 * count {
            let off = read(p + 8);
            if read(p) & 0xffffffff == 1 && off <= 64 && read(p + 32) >= 64 - off + count * 56 {
                phdr = read(p + 16) + 64 - off;
                break;
            }
            p = p + 56;
        }
        if phdr == 0 {
            phdr = TOP - 1024;
            copy(top_page + PAGE - 1024, src + 64, 56 * count);
        }
        // Provide HOME, PATH and LUMA_LANG without inheriting the development
        // host's environment. The zero-filled page provides the terminating null
        // pointers.
        copy(
            top_page + PAGE - 1088,
            b"HOME=/home/luma\0" as *const _ as u64,
            16,
        );
        copy(
            top_page + PAGE - 1072,
            b"PATH=/bin\0" as *const _ as u64,
            10,
        );
        write(sp + (argc + 2) * 8, TOP - 1088);
        write(sp + (argc + 3) * 8, TOP - 1072);
        let locale = crate::text::environment(crate::language_id());
        copy(top_page + PAGE - 1104, locale, 13);
        write(sp + (argc + 4) * 8, TOP - 1104);
        p = super::session::environment(top_page + PAGE, TOP, sp + (argc + 5) * 8) + 8;
        p = aux(p, 3, phdr);
        p = aux(p, 4, 56);
        p = aux(p, 5, count);
        p = aux(p, 6, PAGE);
        p = aux(p, 7, 0);
        p = aux(p, 9, read(src + 24));
        p = aux(p, 16, 3); // AArch64 FP and ASIMD
        p = aux(p, 17, 100);
        p = aux(p, 11, 1000);
        p = aux(p, 12, 1000);
        p = aux(p, 13, 1000);
        p = aux(p, 14, 1000);
        p = aux(p, 23, 0);
        if read(SEED) != 0 || read(SEED + 8) != 0 {
            copy(top_page + PAGE - 1040, SEED, 16);
            p = aux(p, 25, TOP - 1040);
        }
        aux(p, 31, TOP - 128);
    }
    true
}

// The kernel uses soft float. The context page stores both vector sets,
// including FPCR and FPSR. Restore them even after an IRQ or abort.
#[inline(always)]
unsafe fn exchange(save: u64, restore: u64) {
    asm!(
        ".arch_extension simd",
        "mrs x9,fpcr", "mrs x10,fpsr", "stp x9,x10,[{s}]",
        "stp q0,q1,[{s},#16]",     "stp q2,q3,[{s},#48]",
        "stp q4,q5,[{s},#80]",     "stp q6,q7,[{s},#112]",
        "stp q8,q9,[{s},#144]",    "stp q10,q11,[{s},#176]",
        "stp q12,q13,[{s},#208]",  "stp q14,q15,[{s},#240]",
        "stp q16,q17,[{s},#272]",  "stp q18,q19,[{s},#304]",
        "stp q20,q21,[{s},#336]",  "stp q22,q23,[{s},#368]",
        "stp q24,q25,[{s},#400]",  "stp q26,q27,[{s},#432]",
        "stp q28,q29,[{s},#464]",  "stp q30,q31,[{s},#496]",
        "ldp x9,x10,[{r}]", "msr fpcr,x9", "msr fpsr,x10",
        "ldp q0,q1,[{r},#16]",     "ldp q2,q3,[{r},#48]",
        "ldp q4,q5,[{r},#80]",     "ldp q6,q7,[{r},#112]",
        "ldp q8,q9,[{r},#144]",    "ldp q10,q11,[{r},#176]",
        "ldp q12,q13,[{r},#208]",  "ldp q14,q15,[{r},#240]",
        "ldp q16,q17,[{r},#272]",  "ldp q18,q19,[{r},#304]",
        "ldp q20,q21,[{r},#336]",  "ldp q22,q23,[{r},#368]",
        "ldp q24,q25,[{r},#400]",  "ldp q26,q27,[{r},#432]",
        "ldp q28,q29,[{r},#464]",  "ldp q30,q31,[{r},#496]",
        s=in(reg)save, r=in(reg)restore, out("x9") _, out("x10") _,
        options(nostack)
    );
}

fn enter(ctx: u64, deadline: u64) -> u64 {
    unsafe {
        let old: u64;
        asm!("mrs {},cpacr_el1",out(reg)old,options(nostack));
        exchange(ctx + 1536, ctx + 512);
        asm!("msr cpacr_el1, {}","isb",in(reg)(old | (3u64 << 20)),options(nostack));
        let start = now();
        let trap = run_user(ctx, deadline);
        crate::pulse_cpu::charge(0, crate::pulse::EXTERNAL, now() - start);
        asm!("msr cpacr_el1, {}","isb",in(reg)old,options(nostack));
        exchange(ctx + 512, ctx + 1536);
        trap
    }
}

fn execute(
    frames: &mut Frames,
    kernel: u64,
    root: u64,
    table: u64,
    ctx: u64,
    entry: u64,
    big: bool,
    managed: bool,
) -> u64 {
    let hz: u64;
    unsafe {
        write(ctx + 248, TOP - 3072);
        write(ctx + 256, entry);
        write(ctx + 264, 0x340);
        timer_init();
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    let active = super::session::active();
    let deadline = now()
        + if active {
            900 * hz
        } else if big {
            10 * hz
        } else {
            hz
        };
    let limit = if active {
        5000000u64
    } else if big {
        65536u64
    } else {
        4096u64
    };
    let mut calls = 0u64;
    if managed {
        say!(messages::PULSE_KEYS.ptr());
        crate::newline();
    }
    loop {
        if expired(deadline) {
            return TIMEOUT;
        }
        mmu::switch(root | (ASID << 48));
        let until = if active || managed {
            let slice = now() + (hz >> 7);
            if slice < deadline {
                slice
            } else {
                deadline
            }
        } else {
            deadline
        };
        let trap = enter(ctx, until);
        let esr: u64;
        let far: u64;
        unsafe {
            asm!("mrs {},esr_el1","mrs {},far_el1",out(reg)esr,out(reg)far,options(nostack));
            mmu::switch(kernel);
            timer_stop();
        }
        // Only a command explicitly started from the Luma terminal owns
        // these controls. Never read a batch or interactive CLI stream.
        if managed
            && (trap == 1 || (trap == 0 && esr >> 26 == 0x15 && esr & 65535 == 0 && calls < limit))
            && !expired(deadline)
        {
            let key = unsafe { crate::tasks::poll_uart() };
            if key == 24 {
                return super::MANUAL_STOP;
            }
            if key == 18 {
                return super::MANUAL_RESTART;
            }
            if key == 16 {
                crate::pulse_cpu::poll(frames);
                crate::agent::supervised(ctx + 3072);
            }
            if trap == 1 {
                continue;
            }
        }
        if trap == 1 && active && !expired(deadline) {
            if super::abi::schedule(ctx, table, deadline) != 0 {
                return DENIED;
            }
            continue;
        }
        if trap == 1 || expired(deadline) {
            return TIMEOUT;
        }
        if trap == 3 {
            continue;
        }
        let ec = esr >> 26;
        if trap == 0
            && (ec == 0 || ec == 0x18 || ec == 0x19)
            && calls < limit
            && super::abi::illegal(ctx, table)
        {
            calls = calls + 1;
            continue;
        }
        if trap != 0 || ec != 0x15 {
            if unsafe { read(DEBUG) } == 1 {
                say!(b"APP TRAP ESR=\0");
                crate::hex(esr);
                say!(b" ELR=\0");
                crate::hex(unsafe { read(ctx + 256) });
                say!(b" FAR=\0");
                crate::hex(far);
                crate::newline();
            }
            return TRAP;
        }
        if esr & 65535 != 0 || calls >= limit {
            return DENIED;
        }
        calls = calls + 1;
        // Registers x0..x30 occupy ctx[0..248].
        let result = super::syscall(ctx, table, deadline);
        if expired(deadline) {
            return TIMEOUT;
        }
        if result == 1 {
            return unsafe { read(ctx) & 255 };
        }
        if result != 0 {
            return DENIED;
        }
        if active && calls & 63 == 0 && super::abi::schedule(ctx, table, deadline) != 0 {
            return DENIED;
        }
        // run_user already set ELR to the instruction after SVC.
    }
}

fn release(frames: &mut Frames, table: u64) {
    unsafe {
        flush();
        let mut i = 0u64;
        while i < 512 {
            let item = read(table + i * 8);
            if (i < (end() >> 21) || i == 511) && item & 3 == TABLE {
                let l3 = item & MASK;
                let mut p = l3;
                while p < l3 + PAGE {
                    let pa = read(p) & MASK;
                    if pa != 0 {
                        if i == 511 {
                            frames.put(ASID, pa);
                        } else if !shared_page(pa) {
                            clear(pa);
                        }
                    }
                    p = p + 8;
                }
                frames.put(ASID, l3);
            }
            i = i + 1;
        }
    }
}

/// Return 0..255 for exit status, 256 for invalid data, 257 for busy or out of
/// space, 258 for timeout, 259 for an exception or 260 for a rejected call.
/// Supervised execution can additionally yield MANUAL_STOP or MANUAL_RESTART.
pub(super) fn run(
    frames: &mut Frames,
    kernel: u64,
    src: u64,
    argv: u64,
    n: u64,
    managed: bool,
) -> u64 {
    if n == 0 || n > 127 || argv == 0 || src == 0 {
        return BAD;
    }
    let count = unsafe { read(src + 56) & 65535 };
    let entry = unsafe { read(src + 24) };
    let needed = budget(src, count, entry);
    if needed == 0 {
        return BAD;
    }
    if crate::smp::id() != 0 || frames.free < needed || unsafe { __program_asids & BIT } != 0 {
        return BUSY;
    }
    unsafe {
        __program_asids = __program_asids | BIT;
    }
    let before = frames.free;
    let root = frames.need(ASID);
    let table = frames.need(ASID);
    let ctx = frames.need(ASID);
    unsafe {
        let mut i = 256u64;
        while i < (end() >> 21) {
            write(table + i * 8, frames.need(ASID) | TABLE);
            i = i + 1;
        }
        copy(root + 8, kernel + 8, 56);
        write(root, table | TABLE);
    }
    let mut va = STACK;
    let mut top = 0u64;
    while va < TOP {
        top = page(frames, table, va, USER_RW);
        va = va + PAGE;
    }
    let result = if stack(top, src, count, argv, n) && load(frames, table, src, count) {
        let mut ph = src + 64;
        let mut big = false;
        while ph < src + 64 + count * 56 {
            unsafe {
                let kind = read(ph) & 0xffffffff;
                if kind == 7 || (kind == 1 && read(ph + 40) > 16 << 20) {
                    big = true;
                }
            }
            ph = ph + 56;
        }
        // The separate ELF backing arena is not part of the frame pool.
        use crate::pulse;
        pulse::created(pulse::EXTERNAL, before - frames.free, 1);
        crate::pulse_ram::image(0);
        let start = pulse::now();
        let status = execute(frames, kernel, root, table, ctx, entry, big, managed);
        if managed && (status == super::MANUAL_STOP || status == super::MANUAL_RESTART) {
            pulse::interrupted(pulse::EXTERNAL, start);
        } else {
            pulse::completed(
                pulse::EXTERNAL,
                start,
                status != 0,
                status == TIMEOUT,
                status == TRAP,
            );
        }
        pulse::released(pulse::EXTERNAL);
        status
    } else {
        BAD
    };
    release(frames, table);
    frames.put(ASID, ctx);
    frames.put(ASID, table);
    frames.put(ASID, root);
    unsafe {
        __program_asids = __program_asids - BIT;
    }
    result
}
