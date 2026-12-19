//! Ein synchroner, kurzlebiger EL0-Prozess auf CPU 0. Der Aufrufer hat
//! ELF-Kopf, Segmentgrenzen und Länge der unveränderlichen Quelldatei geprüft.
//! Sämtliche Nutzerdaten werden in eigene, vorher gelöschte Frames kopiert.
//! Die Nummern für den Hilfsvektor folgen dem Linux-ABI.
//! <https://github.com/torvalds/linux/blob/master/include/uapi/linux/auxvec.h>
use crate::memory::{byte, put, read, write, Frames, PAGE};
use crate::mmu::{self, USER_RW, USER_RX};

const FIRST: u64 = 0x10000;
const END: u64 = 0x08000000; // Anschließend beginnt das GIC-MMIO.
const TOP: u64 = 0x40000000;
const STACK: u64 = TOP - 16 * PAGE;
const MASK: u64 = 0xfffff000; // Physische Frames liegen unterhalb 4 GiB.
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

// 'table' ist ausschließlich die private L2-Tabelle für das erste GiB.
// Die Rückgabe ist nur bis zur nächsten Seitengrenze gültig.
pub(super) fn resolve(table: u64, va: u64, writable: bool) -> u64 {
    if !((va >= FIRST && va < END) || (va >= STACK && va < TOP)) {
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

fn now() -> u64 {
    let n: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0",out(reg)n,options(nostack));
    }
    n
}

pub(super) fn expired(deadline: u64) -> bool {
    now() >= deadline
}

fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    unsafe {
        while i + 8 <= n {
            write(dst + i, read(src + i));
            i = i + 8;
        }
        while i < n {
            put(dst + i, byte(src + i));
            i = i + 1;
        }
    }
}

// Vor dem ersten Mapping die Zahl der L3-Tabellen und Nutzseiten ermitteln.
// Die 64 Bits von 'used' entsprechen den 64 zulässigen 2-MiB-Regionen.
fn budget(src: u64, count: u64, entry: u64) -> u64 {
    if count == 0 || count > 16 || entry & 3 != 0 {
        return 0;
    }
    let mut used = 0u64;
    let mut pages = 0u64;
    let mut tables = 0u64;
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
                        let bit = 1u64 << region;
                        if used & bit == 0 {
                            used = used | bit;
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
    // Root, L2, Kontext, L3 für den Stack und seine 16 Seiten.
    if executable && pages <= 4096 {
        20 + tables + pages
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
            return 0; // Zwei Segmente dürfen sich keine Seite teilen.
        }
        let pa = frames.need(ASID);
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
    // Daten über die EL1-Adresse geschrieben, Ausführung über andere VAs.
    // Auf der einzigen ausführenden CPU deshalb alle I-Cache-Aliase verwerfen.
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

// Der obere Stack-Frame enthält den 16-Byte-ausgerichteten Anfangs-SP,
// bis zu 64 Argumentzeiger, den Hilfsvektor, ggf. die PHDRs und die Zeichen.
fn stack(top_page: u64, src: u64, count: u64, argv: u64, n: u64) -> bool {
    let sp = top_page + PAGE - 2048;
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
        // Bei ELF ohne eingeblendete PHDRs gibt es eine eigene Kopie.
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
        // Nullseiten erzeugen argv[argc], envp[0] und das abschließende AT_NULL.
        p = sp + (argc + 3) * 8;
        p = aux(p, 3, phdr);
        p = aux(p, 4, 56);
        p = aux(p, 5, count);
        p = aux(p, 6, PAGE);
        p = aux(p, 7, 0);
        p = aux(p, 9, read(src + 24));
        p = aux(p, 16, 3); // AArch64 FP und ASIMD
        aux(p, 31, TOP - 128);
    }
    true
}

// Der Kernel ist Softfloat. Beide Vektorsätze bleiben in der Kontextseite,
// einschließlich FPCR und FPSR. Auch bei IRQ und Abbruch wird zurückgetauscht.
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
        let trap = run_user(ctx, deadline);
        asm!("msr cpacr_el1, {}","isb",in(reg)old,options(nostack));
        exchange(ctx + 512, ctx + 1536);
        trap
    }
}

fn execute(kernel: u64, root: u64, table: u64, ctx: u64, entry: u64) -> u64 {
    let hz: u64;
    unsafe {
        write(ctx + 248, TOP - 2048);
        write(ctx + 256, entry);
        write(ctx + 264, 0x340);
        timer_init();
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    let deadline = now() + hz;
    let mut calls = 0u64;
    loop {
        if expired(deadline) {
            return TIMEOUT;
        }
        mmu::switch(root | (ASID << 48));
        let trap = enter(ctx, deadline);
        let esr: u64;
        unsafe {
            asm!("mrs {},esr_el1",out(reg)esr,options(nostack));
            mmu::switch(kernel);
            timer_stop();
        }
        if trap == 1 || expired(deadline) {
            return TIMEOUT;
        }
        if trap == 3 {
            continue;
        }
        if trap != 0 || esr >> 26 != 0x15 {
            return TRAP;
        }
        if esr & 65535 != 0 || calls >= 4096 {
            return DENIED;
        }
        calls = calls + 1;
        // x0..x30 liegen in ctx[0..248].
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
        // run_user hat ELR bereits auf die Instruktion nach SVC gesetzt.
    }
}

fn release(frames: &mut Frames, table: u64) {
    unsafe {
        asm!("dsb ishst","tlbi aside1is, {}","dsb ish","isb",in(reg)(ASID << 48),options(nostack));
        let mut i = 0u64;
        while i < 512 {
            let item = read(table + i * 8);
            if (i < 64 || i == 511) && item & 3 == TABLE {
                let l3 = item & MASK;
                let mut p = l3;
                while p < l3 + PAGE {
                    let pa = read(p) & MASK;
                    if pa != 0 {
                        frames.put(ASID, pa);
                    }
                    p = p + 8;
                }
                frames.put(ASID, l3);
            }
            i = i + 1;
        }
    }
}

/// 0..255 Exitstatus, 256 ungültige Daten, 257 belegt/kein Platz,
/// 258 Zeit abgelaufen, 259 Ausnahme, 260 Aufruf abgewiesen.
pub(super) fn run(frames: &mut Frames, kernel: u64, src: u64, argv: u64, n: u64) -> u64 {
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
    let root = frames.need(ASID);
    let table = frames.need(ASID);
    let ctx = frames.need(ASID);
    unsafe {
        // Ausschließlich die unveränderlichen EL1-Blöcke für GIC, UART und
        // VirtIO übernehmen. Die zugehörigen L2-Einträge bleiben privilegiert.
        let devices = read(kernel) & MASK;
        let mut i = 64u64;
        while i <= 80 {
            write(table + i * 8, read(devices + i * 8));
            i = i + 8;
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
        execute(kernel, root, table, ctx, entry)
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
