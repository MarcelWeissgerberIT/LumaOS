//! CPU 0 manages fixed EL0 images. Each instance has its own address
//! space, private data pages and a 64 KiB stack with a guard page.
//! Calls are synchronous. Only svc #0 with x8=0 returns normally.
//! EL1 never dereferences guest paths or guest addresses.
use crate::app_abi::{SCRIPT_A_PROCESS, SCRIPT_B_PROCESS, WEB_BASE, WEB_EXTRA, WEB_TABLES};
use crate::ensure;
use crate::memory::{read, write, Frames, PAGE};
use crate::mmu::{self, CODE, USER_RW, USER_RX};

extern "C" {
    static __apps_start: u8;
    static __apps_end: u8;
    static __llm_start: u8;
    static __llm_end: u8;
    static __probe_start: u8;
    static __probe_end: u8;
    static __weights_fly_start: u8;
    static __weights_fly_end: u8;
    static __weights_script_start: u8;
    static __weights_script_end: u8;
    static __weights_en_start: u8;
    static __weights_en_end: u8;
    static __weights_start: u8;
    static __weights_end: u8;
    fn timer_init();
    fn timer_stop();
    fn run_user(ctx: u64, deadline: u64) -> u64;
    fn run_model(ctx: u64, deadline: u64) -> u64;
    fn model_registers_clean() -> u64;
}

const DATA: u64 = crate::app_abi::APP_DATA;
const TOP: u64 = 0x80200000;
const STACK: u64 = 16;
const MODEL: u64 = crate::app_abi::LM;
pub const AGENT: u64 = 9;
pub const BROWSER: u64 = 10;
pub fn cores() -> u64 {
    match unsafe { read(CONFIG + 24) } {
        1 => 1,
        4 => 4,
        _ => {
            if gguf() == 0 {
                1
            } else {
                4
            }
        }
    }
}
// The loader places GGUF weights above the test pool. These physical
// pages are absent from the shared EL1 translation table.
const EXTERNAL: u64 = 0x200000000;
const LIMIT: u64 = 0x200000000;
const CONFIG: u64 = 0xc300d000;
const GIB: u64 = 0x40000000;
pub fn gguf() -> u64 {
    let n = unsafe { read(CONFIG) };
    if n >= 24 && n <= LIMIT {
        n
    } else {
        0
    }
}
fn tokens() -> u64 {
    let n = unsafe { read(CONFIG + 8) };
    if n >= 1 && n <= 64 {
        n
    } else {
        8
    }
}
const TEST_APP: u64 = 7;
const TEST_MODEL: u64 = 8;
const WEIGHTS: u64 = 0x90000000;
const SCRATCH: u64 = 0x81000000;
const MAX_SCRATCH: u64 = 64 * 1024 * 1024;
const BLOCK: u64 = 0x200000;
const MASK: u64 = 0xfffff000;
const TABLE: u64 = 3;
const USER_RO: u64 = USER_RX | (1u64 << 54);
const FAILED: u64 = 0xffffffffffffffff;
const TIMEOUT: u64 = 1u64 << 32;
const DENIED: u64 = 2u64 << 32;
const INTERRUPT: u64 = 3u64 << 32;

// CPU 0 manages ASIDs 128..137 and 139..140. ASID 138 belongs to the
// external application runtime, never to a Program. The scheduler
// uses 1..64. Clear each bit only after invalidating the entire ASID.
extern "C" {
    static mut __program_asids: u64;
}

// These selectors are internal to the inference service, never locale IDs.
pub const FLY_MODEL: u64 = 0x464c59;
pub const FLY_VOTE: u64 = 0x594c46;
pub const SCRIPT_MODEL: u64 = 0x4c534d;
pub const SCRIPT_GGUF: u64 = 0x4c5347;
fn weight_base(lang: u64) -> u64 {
    if lang == SCRIPT_MODEL {
        (&raw const __weights_script_start) as u64
    } else if lang == FLY_MODEL {
        (&raw const __weights_fly_start) as u64
    } else if lang == 1 {
        (&raw const __weights_start) as u64
    } else {
        (&raw const __weights_en_start) as u64
    }
}
pub(crate) fn weight_bytes(lang: u64) -> u64 {
    let end = if lang == SCRIPT_MODEL {
        (&raw const __weights_script_end) as u64
    } else if lang == FLY_MODEL {
        (&raw const __weights_fly_end) as u64
    } else if lang == 1 {
        (&raw const __weights_end) as u64
    } else {
        (&raw const __weights_en_end) as u64
    };
    end - weight_base(lang)
}
fn script_window(mode: u64) -> bool {
    mode == SCRIPT_A_PROCESS || mode == SCRIPT_B_PROCESS
}
fn runnable(mode: u64) -> bool {
    (mode >= 1 && mode <= MODEL) || mode == AGENT || mode == BROWSER || script_window(mode)
}
fn has_model(mode: u64) -> bool {
    mode == MODEL || mode == TEST_MODEL
}
// Translate only checked browser page numbers. Table entries contain
// EL1-owned frame addresses, independent of EL0-supplied values.
fn web_entry(l2: u64, index: u64) -> u64 {
    let table = unsafe { read(l2 + 8 + (index >> 9) * 8) } & MASK;
    table + (index & 511) * 8
}
fn pages(mode: u64) -> u64 {
    // For language models, page() exposes only the input and output page.
    if has_model(mode) {
        1
    } else if mode == BROWSER {
        crate::app_abi::WEB_PAGES
    } else {
        8
    }
}

// Only embedded LumaLM headers are read in EL1. Check fixed limits
// before multiplication. Return 4 KiB pages, including the KV cache.
fn scratch_pages(source: u64, bytes: u64) -> u64 {
    if bytes < 64 {
        return 0;
    }
    unsafe {
        if read(source) != 0x31304d4c414d554c || read(source + 48) != 32 || read(source + 56) != 0 {
            return 0;
        }
        let words = read(source + 8);
        let d = read(source + 16);
        let hidden = read(source + 24);
        let layers = read(source + 32);
        let context = read(source + 40);
        if words < 4
            || words > 131072
            || d == 0
            || d > 4096
            || hidden == 0
            || hidden > 16384
            || layers == 0
            || layers > 64
            || context < 3
            || context > 8192
        {
            return 0;
        }
        let params = (2 * words + context + layers * (4 * d + 2 * hidden)) * d;
        let need = 4 * (4 * d + hidden + context + 2 * layers * context * d);
        if bytes != 64 + 32 * words + 4 * params || need > MAX_SCRATCH {
            return 0;
        }
        (need + PAGE - 1) >> 12
    }
}

// Allocate L3 tables on demand. The region begins on a 2 MiB boundary
// with unmapped pages on either side.
fn scratch_entry(l2: u64, page: u64) -> u64 {
    l2 + (((SCRATCH - CODE) >> 21) + (page >> 9)) * 8
}

fn map_scratch(frames: &mut Frames, asid: u64, l2: u64, count: u64) {
    let mut i = 0u64;
    let mut table = 0u64;
    while i < count {
        unsafe {
            if i & 511 == 0 {
                table = frames.need(asid);
                write(scratch_entry(l2, i), table | TABLE);
            }
            write(table + (i & 511) * 8, frames.need(asid) | USER_RW);
        }
        i = i + 1;
    }
}

fn release_scratch(frames: &mut Frames, asid: u64, l2: u64, count: u64) {
    // Release in reverse order after ASID invalidation. Free each table
    // after its last page. frames.put clears the contents.
    let mut i = count;
    while i > 0 {
        i = i - 1;
        unsafe {
            let table = read(scratch_entry(l2, i)) & MASK;
            frames.put(asid, read(table + (i & 511) * 8) & MASK);
            if i & 511 == 0 {
                frames.put(asid, table);
            }
        }
    }
}

fn map_rx(l3: u64, start: u64, end: u64) {
    ensure(
        start & (PAGE - 1) == 0 && end > start && end - start <= DATA - CODE,
        0xb01,
    );
    let mut at = start;
    while at < end {
        unsafe {
            write(l3 + ((at - start) >> 12) * 8, at | USER_RX);
        }
        at = at + PAGE;
    }
}

// Map each whole GiB at L1. The remainder uses 2 MiB blocks followed by
// at most one L3 table. A short page-aligned model needs only that table.
// Unused entries stay invalid.
fn region(l2: u64, tail: u64, index: u64, source: u64, size: u64) {
    ensure(
        source & (PAGE - 1) == 0
            && (size < BLOCK || source & (BLOCK - 1) == 0)
            && size != 0
            && index * BLOCK + size <= GIB,
        0xb02,
    );
    let mut pos = 0u64;
    let mut slot = l2 + index * 8;
    unsafe {
        while pos + BLOCK <= size {
            write(slot, (source + pos) | (USER_RO - 2));
            slot = slot + 8;
            pos = pos + BLOCK;
        }
        if pos < size {
            ensure(tail != 0, 0xb30);
            write(slot, tail | TABLE);
            let mut pte = tail;
            while pos < size {
                write(pte, (source + pos) | USER_RO);
                pte = pte + 8;
                pos = pos + PAGE;
            }
        }
    }
}

fn external(root: u64, partial: u64, tail: u64, size: u64) {
    let mut n = 0u64;
    while n + GIB <= size {
        let pa = EXTERNAL + n;
        unsafe {
            write(root + (pa >> 30) * 8, pa | (USER_RO - 2));
        }
        n = n + GIB;
    }
    if n < size {
        let pa = EXTERNAL + n;
        unsafe {
            write(root + (pa >> 30) * 8, partial | TABLE);
        }
        region(partial, tail, 0, pa, size - n);
    }
}

// The first 288 bytes of each frame belong to run_user. EL1 keeps
// private state after that and a small handle for each instance.
pub struct Program {
    ctx: u64,
}

impl Program {
    pub(crate) fn mode(&self) -> u64 {
        unsafe { read(self.ctx + 288) }
    }
    fn kernel(&self) -> u64 {
        unsafe { read(self.ctx + 296) }
    }
    fn root(&self) -> u64 {
        unsafe { read(self.ctx + 304) }
    }
    fn l2(&self) -> u64 {
        unsafe { read(self.ctx + 312) }
    }
    fn l3(&self) -> u64 {
        unsafe { read(self.ctx + 320) }
    }
    fn tail(&self) -> u64 {
        unsafe { read(self.ctx + 328) }
    }
    pub(crate) fn fault(&self) -> u64 {
        unsafe { read(self.ctx + 336) }
    }
    fn address(&self) -> u64 {
        unsafe { read(self.ctx + 344) }
    }
    fn scratch(&self) -> u64 {
        unsafe { read(self.ctx + 352) }
    }

    fn threads(&self) -> u64 {
        unsafe { read(self.ctx + 376) }
    }

    pub fn rows(&self, cpu: u64) -> u64 {
        // After an abort, x0 may hold an intermediate value. Publish the
        // count only after a normal SVC.
        if self.ctx == 0 || self.mode() != MODEL || self.fault() != 0 || cpu >= self.threads() {
            return 0;
        }
        unsafe {
            // The main thread returns output length in x0. Each worker returns
            // its own row count via SVC.
            if cpu == 0 {
                read(self.page(0) + 512 + 128 + 24)
            } else {
                read(self.ctx + cpu * 512)
            }
        }
    }

    /// An unopened script window owns no frames or ASID.
    pub fn empty() -> Self {
        Self { ctx: 0 }
    }

    /// One instance per ID. Browser and script renderers use the app image.
    pub fn create(frames: &mut Frames, kernel: u64, mode: u64) -> Self {
        ensure(runnable(mode), 0xb03);
        Self::load(frames, kernel, mode)
    }

    fn load(frames: &mut Frames, kernel: u64, mode: u64) -> Self {
        let n = if mode == MODEL { cores() } else { 1 };
        Self::configured(frames, kernel, mode, n, false, crate::language_id())
    }

    pub fn model(
        frames: &mut Frames,
        kernel: u64,
        threads: u64,
        embedded: bool,
        lang: u64,
    ) -> Self {
        Self::configured(frames, kernel, MODEL, threads, embedded, lang)
    }

    fn configured(
        frames: &mut Frames,
        kernel: u64,
        mode: u64,
        threads: u64,
        embedded: bool,
        lang: u64,
    ) -> Self {
        ensure(
            crate::smp::id() == 0 && (runnable(mode) || mode == TEST_APP || mode == TEST_MODEL),
            0xb04,
        );
        ensure(threads == 1 || (mode == MODEL && threads == 4), 0xb42);
        let count = pages(mode);
        let model = has_model(mode);
        let asid = 127 + mode;
        let bit = 1u64 << mode;
        let ext = if mode == MODEL && !embedded {
            gguf()
        } else {
            0u64
        };
        let weights = if ext > 0 { ext } else { weight_bytes(lang) };
        let extra_table = if ext & (GIB - 1) != 0 { 1u64 } else { 0 };
        let scratch = if ext > 0 {
            48 * 256
        } else {
            match mode {
                MODEL => scratch_pages(weight_base(lang), weights),
                TEST_MODEL => 2,
                _ => 0u64,
            }
        };
        let extra = if mode == BROWSER {
            WEB_TABLES
        } else if model && weights & (BLOCK - 1) != 0 {
            1u64
        } else {
            0
        };
        // Check all resource needs before reserving frames on CPU 0 so a
        // rejected request leaves no partial address space to unwind.
        let needed =
            4 + STACK * threads + count + extra + extra_table + scratch + ((scratch + 511) >> 9);
        unsafe {
            let available = __program_asids & bit == 0 && frames.free >= needed;
            if (mode == MODEL && (!available || scratch == 0))
                || (script_window(mode) && !available)
            {
                return Self { ctx: 0 };
            }
            ensure(available, 0xb05);
            __program_asids = __program_asids | bit;
        }
        let before = frames.free;
        let root = frames.need(asid);
        let l2 = frames.need(asid);
        let l3 = frames.need(asid);
        let ctx = frames.need(asid);
        let tail = if extra != 0 { frames.need(asid) } else { 0 };
        unsafe {
            // Global EL1 entries are identical. Slot 2 (0x80000000..0xbfffffff)
            // contains only private, non-global guest translations.
            let mut offset = 0u64;
            while offset < 64 {
                write(
                    root + offset,
                    if offset == 16 {
                        l2 | TABLE
                    } else {
                        read(kernel + offset)
                    },
                );
                offset = offset + 8;
            }
            write(l2, l3 | TABLE);
            if mode == BROWSER {
                ensure(
                    WEB_BASE == TOP
                        && DATA + (WEB_EXTRA + 1 + STACK) * PAGE <= TOP
                        && WEB_TABLES <= 3
                        && count - WEB_EXTRA <= 512 * WEB_TABLES,
                    0xb49,
                );
                write(l2 + 8, tail | TABLE);
                let mut table = 2u64;
                while table <= WEB_TABLES {
                    write(l2 + table * 8, frames.need(asid) | TABLE);
                    table = table + 1;
                }
            }
            let mut i = 0u64;
            while i < count {
                let entry = if i < WEB_EXTRA {
                    l3 + (((DATA - CODE) >> 12) + i) * 8
                } else {
                    web_entry(l2, i - WEB_EXTRA)
                };
                write(entry, frames.need(asid) | USER_RW);
                i = i + 1;
            }
            let mut cpu = 0u64;
            while cpu < threads {
                i = 1;
                while i <= STACK {
                    // A missing L3 entry separates adjacent stacks.
                    write(
                        l3 + PAGE - (cpu * (STACK + 1) + i) * 8,
                        frames.need(asid) | USER_RW,
                    );
                    i = i + 1;
                }
                cpu = cpu + 1;
            }
        }
        if mode == TEST_APP || mode == TEST_MODEL {
            map_rx(
                l3,
                (&raw const __probe_start) as u64,
                (&raw const __probe_end) as u64,
            );
        } else if model {
            map_rx(
                l3,
                (&raw const __llm_start) as u64,
                (&raw const __llm_end) as u64,
            );
        } else {
            map_rx(
                l3,
                (&raw const __apps_start) as u64,
                (&raw const __apps_end) as u64,
            );
        }
        if model {
            if ext > 0 {
                let partial = if extra_table > 0 {
                    frames.need(asid)
                } else {
                    0u64
                };
                external(root, partial, tail, ext);
                unsafe {
                    write(ctx + 360, partial);
                    write(ctx + 368, ext);
                }
            } else {
                region(l2, tail, (WEIGHTS - CODE) >> 21, weight_base(lang), weights);
            }
            map_scratch(frames, asid, l2, scratch);
        }
        unsafe {
            write(ctx + 288, mode);
            write(ctx + 296, kernel);
            write(ctx + 304, root);
            write(ctx + 312, l2);
            write(ctx + 320, l3);
            write(ctx + 328, tail);
            write(ctx + 352, scratch);
            write(ctx + 376, threads);
            write(ctx + 384, weights);
        }
        if runnable(mode) {
            crate::pulse::created(mode, before - frames.free, threads);
        }
        Self { ctx }
    }

    pub fn page(&self, n: u64) -> u64 {
        if self.ctx == 0 || n >= pages(self.mode()) {
            return 0;
        }
        if n >= WEB_EXTRA {
            return unsafe { read(web_entry(self.l2(), n - WEB_EXTRA)) & MASK };
        }
        unsafe { read(self.l3() + (((DATA - CODE) >> 12) + n) * 8) & MASK }
    }

    /// Private pages survive across calls. A faulted instance must be
    /// destroyed before a replacement can run.
    pub fn run(&mut self) -> u64 {
        self.run_inner(0)
    }

    pub fn constrained(&mut self, task: u64) -> u64 {
        if self.ctx == 0
            || self.mode() != MODEL
            || unsafe { read(self.ctx + 368) } == 0
            || (task != FLY_VOTE && task != SCRIPT_GGUF)
        {
            return FAILED;
        }
        self.run_inner(task)
    }

    fn run_inner(&mut self, task: u64) -> u64 {
        if self.ctx == 0 || self.fault() != 0 || !runnable(self.mode()) {
            return FAILED;
        }
        let started = crate::pulse::now();
        let result = if self.mode() == MODEL {
            let ext = unsafe { read(self.ctx + 368) };
            unsafe {
                let data = self.page(0);
                write(
                    data + 392,
                    if task != 0 {
                        task
                    } else if ext > 0 {
                        tokens()
                    } else {
                        0
                    },
                );
                write(data + 400, self.threads());
                let mut offset = 512u64;
                while offset < 1152 {
                    write(data + offset, 0);
                    offset = offset + 8;
                }
            }
            self.dispatch(
                if ext > 0 { EXTERNAL } else { WEIGHTS },
                unsafe { read(self.ctx + 384) },
                DATA,
                SCRATCH,
                self.scratch() * PAGE,
            )
        } else {
            self.dispatch(self.mode(), DATA, 0, 0, 0)
        };
        let fault = self.fault();
        crate::pulse::completed(
            self.mode(),
            started,
            fault != 0,
            fault == TIMEOUT,
            fault != 0 && fault != TIMEOUT,
        );
        result
    }

    fn dispatch(&mut self, a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 {
        ensure(crate::smp::id() == 0 && self.ctx != 0, 0xb06);
        let model = has_model(self.mode());
        let ctx = self.ctx;

        unsafe {
            let mut i = 0u64;
            write(ctx + 336, 0);
            write(ctx + 344, 0);
            while i < 288 {
                write(ctx + i, 0);
                i = i + 8;
            }
            write(ctx, a);
            write(ctx + 8, b);
            write(ctx + 16, c);
            write(ctx + 24, d);
            write(ctx + 32, e);
            write(ctx + 248, TOP);
            write(ctx + 256, CODE);
            write(ctx + 264, 0x340);
            timer_init();
            mmu::switch(self.root() | ((127 + self.mode()) << 48));
            let hz: u64;
            let now: u64;
            asm!("isb","mrs {}, cntfrq_el0","mrs {}, cntpct_el0",out(reg)hz,out(reg)now,options(nostack));
            // A hard deadline. System calls cannot extend it.
            let ticks = if self.mode() == TEST_APP && a == 6 {
                hz >> 8
            } else if model && read(ctx + 368) > 0 {
                hz * 600
            } else if model {
                hz * 8
            } else {
                hz >> 1
            };
            let deadline = now + ticks;
            let team = self.threads() == 4;
            if team {
                crate::smp::start_model(
                    ctx,
                    self.root() | ((127 + MODEL) << 48),
                    deadline,
                    self.page(0),
                );
            }
            let entered = crate::pulse::now();
            let trap = if model {
                run_model(ctx, deadline)
            } else {
                run_user(ctx, deadline)
            };
            let esr: u64;
            let far: u64;
            asm!("mrs {}, esr_el1","mrs {}, far_el1",out(reg)esr,out(reg)far,options(nostack));
            crate::pulse_cpu::charge(0, self.mode(), crate::pulse::now() - entered);
            mmu::switch(self.kernel());
            timer_stop();
            let joined = !team || crate::smp::finish_model(self.page(0));
            if model {
                ensure(model_registers_clean() == 1, 0xb43);
            }
            if !joined {
                write(ctx + 336, INTERRUPT);
                return FAILED;
            }
            if trap == 1 {
                write(ctx + 336, TIMEOUT);
            } else if trap != 0 {
                write(ctx + 336, INTERRUPT);
            } else if esr >> 26 != 0x15 {
                write(ctx + 336, (1u64 << 34) | esr);
                write(ctx + 344, far);
            } else if esr & 65535 != 0
                || read(ctx + 64) != 0
                // PC after svc in the fixed EL0 entry point in build_program.sh.
                || (runnable(self.mode()) && read(ctx + 256) != CODE + 12)
            {
                write(ctx + 336, DENIED);
            } else {
                return read(ctx);
            }
        }
        FAILED
    }

    pub fn timed_out(&self) -> bool {
        self.ctx != 0 && self.fault() == TIMEOUT
    }

    // Persistent desktop roles have fixed layouts. Recreate all EL0
    // mappings, stack and registers using this instance's frames alone.
    // No spare pages or raw pointer to the global allocator are required.
    pub fn restart(&mut self) -> bool {
        self.timed_out() && self.replace_desktop()
    }

    // Called after a deadline, or directly from the window manager after
    // it has validated an explicit restart of one particular instance.
    pub(crate) fn replace_desktop(&mut self) -> bool {
        if self.ctx == 0 {
            return false;
        }
        let mode = self.mode();
        if !crate::pulse_watch::desktop_role(mode) {
            return false;
        }
        let kernel = self.kernel();
        let data = self.page(0);
        let mut pool = Frames::empty();
        self.destroy(&mut pool);
        *self = Self::create(&mut pool, kernel, mode);
        ensure(pool.free == 0 && self.page(0) == data, 0xb48);
        true
    }

    pub fn destroy(&mut self, frames: &mut Frames) {
        if self.ctx == 0 {
            return;
        }
        let active: u64;
        let asid = 127 + self.mode();
        let bit = 1u64 << self.mode();
        unsafe {
            asm!("mrs {}, ttbr0_el1",out(reg)active,options(nostack));
            ensure(
                crate::smp::id() == 0 && active == self.kernel() && __program_asids & bit != 0,
                0xb07,
            );
            asm!("dsb ishst","tlbi aside1is, {}","dsb ish","isb",in(reg)(asid<<48),options(nostack));
        }
        let mut cpu = 0u64;
        while cpu < self.threads() {
            let mut i = STACK;
            while i != 0 {
                frames.put(
                    asid,
                    unsafe { read(self.l3() + PAGE - (cpu * (STACK + 1) + i) * 8) } & MASK,
                );
                i = i - 1;
            }
            cpu = cpu + 1;
        }
        // Release desktop frames in reverse allocation order so that
        // synchronous EL1 callers keep valid data page addresses.
        let mut i = pages(self.mode());
        while i > 0 {
            i = i - 1;
            frames.put(asid, self.page(i));
        }
        release_scratch(frames, asid, self.l2(), self.scratch());
        let partial = unsafe { read(self.ctx + 360) };
        if partial != 0 {
            frames.put(asid, partial);
        }
        if self.mode() == BROWSER {
            let mut table = WEB_TABLES;
            while table > 1 {
                frames.put(asid, unsafe { read(self.l2() + table * 8) } & MASK);
                table = table - 1;
            }
        }
        if self.tail() != 0 {
            frames.put(asid, self.tail());
        }
        let l3 = self.l3();
        let l2 = self.l2();
        let root = self.root();
        if runnable(self.mode()) {
            crate::pulse::released(self.mode());
        }
        frames.put(asid, self.ctx);
        frames.put(asid, l3);
        frames.put(asid, l2);
        frames.put(asid, root);
        self.ctx = 0;
        unsafe {
            __program_asids = __program_asids - bit;
        }
    }

    fn probe(&mut self, action: u64, target: u64) -> u64 {
        ensure(self.mode() == TEST_APP || self.mode() == TEST_MODEL, 0xb08);
        self.dispatch(action, target, 0, 0, 0)
    }
    fn denied(&mut self, action: u64, target: u64, class: u64) {
        let reply = self.probe(action, target);
        let esr = self.fault() & 0xffffffff;
        let fsc = esr & 63;
        // Data and instruction aborts must come from page permissions
        // on existing mappings.
        let permission = (fsc == 14 || fsc == 15)
            && self.address() == target
            && (class != 0x24
                || (if action == 2 {
                    esr & 64 != 0
                } else {
                    esr & 64 == 0
                }));
        ensure(
            reply == FAILED && esr >> 26 == class && (class == 7 || permission),
            0xb10 + action,
        );
    }
}

fn checked_app(frames: &mut Frames, kernel: u64, id: u64) -> Program {
    let mut app = Program::create(frames, kernel, id);
    ensure(
        app.page(pages(id)) == 0
            && app.page(pages(id) - 1) != 0
            && unsafe { read(app.l2() + ((WEIGHTS - CODE) >> 21) * 8) } == 0
            && app.run() == 0
            && app.fault() == 0,
        0xb20 + id,
    );
    unsafe {
        write(app.page(pages(id) - 1), id);
    }
    app
}
fn finish_app(app: &mut Program, frames: &mut Frames) {
    ensure(
        unsafe { read(app.page(pages(app.mode()) - 1)) } == app.mode(),
        0xb26,
    );
    app.destroy(frames);
    ensure(app.page(0) == 0 && app.run() == FAILED, 0xb27);
}

pub fn test(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    let mut a = checked_app(frames, kernel, 1);
    let mut b = checked_app(frames, kernel, 2);
    let mut c = checked_app(frames, kernel, 3);
    let mut d = checked_app(frames, kernel, 4);
    let mut e = checked_app(frames, kernel, 5);
    let mut browser = checked_app(frames, kernel, BROWSER);
    let mut right = checked_app(frames, kernel, SCRIPT_A_PROCESS);
    let mut left = checked_app(frames, kernel, SCRIPT_B_PROCESS);
    ensure(
        right.page(3) != left.page(3) && right.root() != left.root(),
        0xb44,
    );
    let mut guest = Program::load(frames, kernel, TEST_APP);
    let mut model = Program::load(frames, kernel, TEST_MODEL);
    ensure(
        guest.probe(0, DATA) == 1
            && guest.probe(0, DATA) == 2
            && model.probe(0, DATA) == 1
            && model.probe(0, SCRATCH) == 1
            && model.probe(0, SCRATCH + PAGE) == 1
            && model.probe(0, SCRATCH) == 2
            && guest.probe(0, DATA) == 3,
        0xb28,
    );
    // Seven expected denials and a separate timeout.
    guest.denied(1, a.page(7), 0x24);
    guest.denied(2, CODE, 0x24);
    guest.denied(3, DATA, 0x20);
    guest.denied(4, 0, 7);
    ensure(
        guest.probe(5, 0) == FAILED && guest.fault() == DENIED,
        0xb29,
    );
    ensure(
        guest.probe(6, 0) == FAILED && guest.fault() == TIMEOUT,
        0xb2a,
    );
    ensure(
        model.probe(4, 0) == 0 && unsafe { model_registers_clean() } == 1,
        0xb2b,
    );
    ensure(
        model.probe(1, WEIGHTS) == unsafe { read(weight_base(crate::language_id())) }
            && model.probe(1, WEIGHTS + 8)
                == unsafe { read(weight_base(crate::language_id()) + 8) }
            && model.fault() == 0,
        0xb2c,
    );
    model.denied(2, WEIGHTS, 0x24);
    model.denied(3, WEIGHTS, 0x20);
    ensure(unsafe { model_registers_clean() } == 1, 0xb2d);
    guest.destroy(frames);
    model.destroy(frames);
    finish_app(&mut a, frames);
    finish_app(&mut b, frames);
    finish_app(&mut c, frames);
    finish_app(&mut d, frames);
    finish_app(&mut e, frames);
    finish_app(&mut browser, frames);
    finish_app(&mut right, frames);
    finish_app(&mut left, frames);
    ensure(frames.free == before, 0xb2e);
    say!(b"PROGRAM PASS apps=6 isolated=6 fp=clean weights=RO-NX timeout=1 denied=7 restored=\0");
    crate::hex(before);
    crate::newline();
}

// Secondary cores enter the same EL0 image as CPU 0 with distinct
// roles and stacks. All four cores share one absolute timer deadline.
pub fn worker(cpu: u64, kernel: u64, ctx: u64, ttbr: u64, deadline: u64) -> bool {
    ensure(cpu == crate::smp::id() && cpu > 0 && cpu < 4, 0xb40);
    unsafe {
        let mut i = 0u64;
        while i < 288 {
            write(ctx + i, 0);
            i = i + 8;
        }
        write(ctx + 8, cpu);
        write(ctx + 16, DATA);
        write(ctx + 248, TOP - cpu * (STACK + 1) * PAGE);
        write(ctx + 256, CODE);
        write(ctx + 264, 0x340);
        timer_init();
        mmu::switch(ttbr);
        let entered = crate::pulse::now();
        let trap = run_model(ctx, deadline);
        let esr: u64;
        asm!("mrs {},esr_el1",out(reg)esr,options(nostack));
        crate::pulse_cpu::charge(cpu, MODEL, crate::pulse::now() - entered);
        mmu::switch(kernel);
        timer_stop();
        ensure(model_registers_clean() == 1, 0xb41);
        trap == 0
            && esr >> 26 == 0x15
            && esr & 65535 == 0
            && read(ctx + 64) == 0
            && read(ctx + 256) == CODE + 12
    }
}
