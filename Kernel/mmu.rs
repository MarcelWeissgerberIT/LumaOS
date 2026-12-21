//! Shared EL1 identity mapping and private three-level TTBR0 trees per process.
//! 39-bit VAs, 4 KiB granule. EL1 never executes code from writable pages.
use crate::ensure;
use crate::memory::{read, write, Frames, BASE, END, PAGE, SYSTEM};
pub const CODE: u64 = 0x80000000;
const HEAP: u64 = 0x80010000;
const LIMIT: u64 = 0x80020000;
pub const THREADS: u64 = 4;
const MASK: u64 = 0xfffff000;
const TABLE: u64 = 3;
const AF_SH: u64 = 0x700;
const PXN: u64 = 1u64 << 53;
const UXN: u64 = 1u64 << 54;
const K_RW: u64 = AF_SH | PXN | UXN;
const K_RX: u64 = AF_SH | UXN | 0x80;
const K_RO: u64 = K_RW | 0x80;
const MMIO: u64 = NG | 0x604 | PXN | UXN | 1;
// Kernel-only virtual window, after all possible user GGUF mappings.
// The launcher provides two independent 2 GiB arenas above the GGUF.
pub const DB_WINDOW: u64 = 24 << 30;
pub const DB_BYTES: u64 = 4 << 30;
pub fn db_physical() -> u64 {
    let gib = 1u64 << 30;
    (8 + ((crate::program::gguf() + gib - 1) >> 30)) << 30
}
// All EL0 translations are non-global, including shared code.
const NG: u64 = 1u64 << 11;
pub(super) const USER_RW: u64 = AF_SH | PXN | UXN | NG | 0x40 | 3;
pub(super) const USER_RX: u64 = AF_SH | PXN | NG | 0xc0 | 3;
extern "C" {
    static __text_end: u8;
    static __programs_end: u8;
    static __ro_end: u8;
    static __stack_guard: u8;
    static __user_start: u8;
    static __user_end: u8;
}
pub fn entry_ok(addr: u64) -> bool {
    let length = (&raw const __user_end) as u64 - (&raw const __user_start) as u64;
    addr >= CODE && addr < CODE + length && (addr & 3) == 0
}
fn sync() {
    unsafe {
        asm!(
            "dsb ishst",
            "tlbi vmalle1is",
            "dsb ish",
            "isb",
            options(nostack)
        );
    }
}
pub fn switch(ttbr: u64) {
    // ASIDs use 0 for the kernel, 1..64 for processes and 128 onward for programs.
    // Changing ASIDs preserves other translations. Global EL1 mappings are identical.
    unsafe {
        asm!("dsb ishst","msr ttbr0_el1, {}","isb",in(reg)ttbr,options(nostack));
    }
}
pub fn init(frames: &mut Frames) -> u64 {
    let root = frames.need(SYSTEM);
    let devices = frames.need(SYSTEM);
    let ram = frames.need(SYSTEM);
    let first = frames.need(SYSTEM);
    let text_end = (&raw const __text_end) as u64;
    let ro_end = (&raw const __ro_end) as u64;
    let guard = (&raw const __stack_guard) as u64;
    unsafe {
        write(root, devices | TABLE);
        write(root + 8, ram | TABLE);
        // EL1 only. Holds the RAM volume and import flag.
        write(root + 24, 0xc0000000 | K_RW | 1);
        write(devices + 64 * 8, 0x08000000 | MMIO);
        write(devices + 72 * 8, 0x09000000 | MMIO);
        write(devices + 80 * 8, 0x0a000000 | MMIO);
        write(ram, first | TABLE);
        let mut pa = 0x40080000u64;
        while pa < BASE {
            let attr = if pa < text_end {
                K_RX
            } else if pa < ro_end {
                K_RO
            } else {
                K_RW
            };
            if pa != guard
                && pa != guard + 0x11000
                && pa != guard + 0x22000
                && pa != guard + 0x33000
            {
                write(first + ((pa - 0x40000000) >> 12) * 8, pa | attr | 3);
            }
            pa = pa + PAGE;
        }
        pa = BASE;
        while pa < END {
            write(ram + ((pa - 0x40000000) >> 21) * 8, pa | K_RW | 1);
            pa = pa + 0x200000;
        }
        // The embedded EL0 programs and weights follow the frame pool.
        // The direct EL1 mapping stays RO + PXN + UXN.
        while pa < (&raw const __programs_end) as u64 {
            write(ram + ((pa - 0x40000000) >> 21) * 8, pa | K_RO | 1);
            pa = pa + 0x200000;
        }
        // The small identity mapping for devices is local to each ASID.
        // For Linux ELF binaries, only user pages occupy the low address range.
        // The IRQ path still requires the GIC under every TTBR0.
        ensure(pa <= 0x4fc00000, 0x20f);
        write(ram + 126 * 8, 0x09000000 | MMIO);
        write(ram + 127 * 8, 0x08000000 | MMIO);
        pa = 0x50000000;
        while pa < 0x80000000 {
            write(ram + ((pa - 0x40000000) >> 21) * 8, pa | K_RW | 1);
            pa = pa + 0x200000;
        }
        // A separate 4 GiB for weights in four privileged 1 GiB blocks.
        // The regular pool remains limited to 126 MiB.
        let mut i = 4u64;
        while i < 8 {
            write(root + i * 8, (i << 30) | K_RW | 1);
            i = i + 1;
        }
        if crate::vault::expanded() {
            let pa = db_physical();
            let slot = root + (DB_WINDOW >> 30) * 8;
            let mut i = 0u64;
            while i < DB_BYTES >> 30 {
                write(slot + i * 8, (pa + (i << 30)) | NG | K_RW | 1);
                i = i + 1;
            }
        }
    }
    enable(root);
    say!(b"MMU PASS 4K TTBR0 EL1-RX WXN EL0-NX-data\r\n\0");
    root
}
pub fn enable(root: u64) {
    unsafe {
        // MAIR 0 = WB/WA, 1 = Device-nGnRE. T0SZ=25, TG0=4KiB,
        // IPS=36, EPD1=1, A1=0 and AS=0 (8-bit ASID from TTBR0).
        asm!("dsb sy","msr mair_el1, {mair}","msr tcr_el1, {tcr}",
             "msr ttbr1_el1, xzr","isb", mair=in(reg)0x04ffu64,
             tcr=in(reg)0x180993519u64,options(nostack));
        switch(root);
        sync();
        let old: u64;
        asm!("mrs {}, sctlr_el1",out(reg)old,options(nostack));
        let enabled = old | 0x8101d; // M, C, SA, SA0, I, WXN
        asm!("msr sctlr_el1, {}","isb",in(reg)enabled,options(nostack));
        let check: u64;
        asm!("mrs {}, sctlr_el1",out(reg)check,options(nostack));
        ensure(check & 0x8101d == 0x8101d, 0x201);
    }
}

// Each EL0 process has a 2 MiB region for code, data and stacks. The first page
// holds the shared immutable program. All other valid entries are private.
pub struct Space {
    pub owner: u64,
    root: u64,
    l2: u64,
    l3: u64,
}
impl Space {
    pub fn create(frames: &mut Frames, kernel: u64, owner: u64) -> Self {
        ensure(owner > 0 && owner <= 255, 0x206);
        let root = frames.need(owner);
        let l2 = frames.need(owner);
        let l3 = frames.need(owner);
        let data = frames.need(owner);
        unsafe {
            write(root, read(kernel));
            write(root + 8, read(kernel + 8));
            write(root + 16, l2 | TABLE);
            let mut slot = 3u64;
            while slot < 8 {
                write(root + slot * 8, read(kernel + slot * 8));
                slot = slot + 1;
            }
            write(l2, l3 | TABLE);
            write(l3, (&raw const __user_start) as u64 | USER_RX);
            write(l3 + 8, data | USER_RW);
        }
        Self {
            owner,
            root,
            l2,
            l3,
        }
    }
    pub fn root_pa(&self) -> u64 {
        self.root
    }
    pub fn activate(&self) {
        ensure(self.root != 0, 0x207);
        switch(self.root | (self.owner << 48));
    }
    fn invalidate(&self, va: u64) {
        let target = (self.owner << 48) | (va >> 12);
        unsafe {
            asm!("dsb ishst","tlbi vae1is, {}","dsb ish","isb",
                 in(reg)target, options(nostack));
        }
    }
    fn entry(&self, va: u64) -> u64 {
        ensure(
            va >= CODE + PAGE && va < CODE + 0x200000 && va & 4095 == 0,
            0x202,
        );
        self.l3 + ((va - CODE) >> 12) * 8
    }
    pub fn data_frame(&self) -> u64 {
        unsafe { read(self.l3 + 8) & MASK }
    }
    // The diagnostic monitor requests this on CPU 0 between dispatches.
    // Count the three translation pages and present data, heap and stack
    // pages. Entry zero maps shared code.
    pub fn private_pages(&self) -> u64 {
        let mut pages = 3u64;
        let mut i = 1u64;
        while i < 512 {
            if unsafe { read(self.l3 + i * 8) } & 1 != 0 {
                pages = pages + 1;
            }
            i = i + 1;
        }
        pages
    }
    fn map(&self, frames: &mut Frames, va: u64) -> bool {
        let slot = self.entry(va);
        if unsafe { read(slot) } != 0 {
            return false;
        }
        let pa = frames.take(self.owner);
        if pa == 0 {
            return false;
        }
        unsafe {
            write(slot, pa | USER_RW);
        }
        self.invalidate(va);
        true
    }
    fn unmap(&self, frames: &mut Frames, va: u64) -> bool {
        let slot = self.entry(va);
        let pte = unsafe { read(slot) };
        if pte == 0 {
            return false;
        }
        unsafe {
            write(slot, 0);
        }
        self.invalidate(va);
        frames.put(self.owner, pte & MASK);
        true
    }
    pub fn alloc(&self, frames: &mut Frames) -> u64 {
        let mut va = HEAP;
        while va < LIMIT {
            if self.map(frames, va) {
                return va;
            }
            va = va + PAGE;
        }
        0
    }
    pub fn free(&self, frames: &mut Frames, va: u64) -> bool {
        if va < HEAP || va >= LIMIT || va & 4095 != 0 {
            return false;
        }
        self.unmap(frames, va)
    }
    fn stack_top(tid: u64) -> u64 {
        ensure(tid < THREADS, 0x203);
        CODE + 0x200000 - tid * 8192
    }
    pub fn stack(&self, frames: &mut Frames, tid: u64) -> u64 {
        let top = Self::stack_top(tid);
        if self.map(frames, top - PAGE) {
            top
        } else {
            0
        }
    }
    pub fn drop_stack(&self, frames: &mut Frames, tid: u64) {
        ensure(self.unmap(frames, Self::stack_top(tid) - PAGE), 0x204);
    }
    // Run only with the kernel root active. The PID can be reused once this
    // function returns. Page 0 contains no process-owned RAM.
    pub fn destroy(&mut self, frames: &mut Frames) {
        let active: u64;
        unsafe {
            asm!("mrs {}, ttbr0_el1",out(reg)active,options(nostack));
        }
        ensure(
            self.root != 0 && active >> 48 == 0 && active != self.root,
            0x205,
        );
        unsafe {
            asm!("dsb ishst","tlbi aside1is, {}","dsb ish","isb",
                in(reg)(self.owner << 48),options(nostack));
        }
        // Release all model views and their references before teardown.
        let mut i = 64u64;
        while i < 72 {
            ensure(unsafe { read(self.root + i * 8) } == 0, 0x208);
            i = i + 1;
        }
        let mut slot = self.l3 + 8;
        while slot < self.l3 + PAGE {
            let pte = unsafe { read(slot) };
            if pte != 0 {
                frames.put(self.owner, pte & MASK);
            }
            slot = slot + 8;
        }
        frames.put(self.owner, self.l3);
        frames.put(self.owner, self.l2);
        frames.put(self.owner, self.root);
        self.owner = 0;
        self.l3 = 0;
        self.l2 = 0;
        self.root = 0;
    }
}
