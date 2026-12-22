//! Manage physical memory in 4 KiB pages. Reserve the first 2 MiB.
//! Metadata lives in kernel memory mapped only for privileged access.
//! Each record stores the owner and the next free physical address.
use crate::ensure;
pub const BASE: u64 = 0x40200000;
pub const END: u64 = 0x48000000;
pub const PAGE: u64 = 4096;
const COUNT: u64 = 32256;
const UNTOUCHED: u64 = 0xffffffffffffffff;
pub const SYSTEM: u64 = 0xffff;
extern "C" {
    static __frame_records: u8;
    fn fill_frame(pa: u64, value: u64);
    fn check_zero(pa: u64) -> u64;
}
pub fn paint(pa: u64) {
    unsafe {
        fill_frame(pa, 0x5a5a5a5a5a5a5a5a);
    }
}
pub fn zero(pa: u64) -> bool {
    unsafe { check_zero(pa) == 1 }
}

pub use crate::phys::{byte, put, read, write};

// Shared by the ELF loader and the desktop restart checkpoint. Only for
// prevalidated, disjoint normal RAM. Keep the kernel's FP/SIMD state untouched.
pub(crate) fn copy_region(dst: u64, src: u64, n: u64) {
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

pub(crate) fn clear_page(pa: u64) {
    unsafe {
        asm!("2:", "stp xzr,xzr,[{p}]", "stp xzr,xzr,[{p},#16]",
            "stp xzr,xzr,[{p},#32]", "stp xzr,xzr,[{p},#48]",
            "add {p},{p},#64","subs {n},{n},#1","b.ne 2b",
            p=inout(reg)pa=>_, n=inout(reg)64u64=>_, options(nostack));
    }
}

pub struct Frames {
    head: u64,
    pub free: u64,
    minimum_free: u64,
}
fn valid(pa: u64) -> bool {
    pa >= BASE && pa < END && (pa & 4095) == 0
}
fn record(pa: u64) -> u64 {
    ensure(valid(pa), 0x101);
    (&raw const __frame_records) as u64 + ((pa - BASE) >> 12) * 16
}
impl Frames {
    // A restart reclaims only the old instance's scrubbed pages. Never
    // splice this temporary pool into the general allocator.
    pub fn empty() -> Self {
        Self {
            head: 0,
            free: 0,
            minimum_free: 0,
        }
    }

    // Sample only the main pool. Borrowed CPU pools and the restart
    // allocator have independent counters, so no page is counted twice.
    pub fn peak_used(&mut self) -> u64 {
        let used = COUNT - self.minimum_free;
        self.minimum_free = self.free;
        used
    }
    fn account(&mut self, n: u64) {
        self.free = self.free - n;
        if self.free < self.minimum_free {
            self.minimum_free = self.free;
        }
    }

    pub fn init() -> Self {
        let mut pa = BASE;
        while pa < END {
            let at = record(pa);
            unsafe {
                write(at, UNTOUCHED);
                write(at + 8, if pa + PAGE == END { 0 } else { pa + PAGE });
            }
            pa = pa + PAGE;
        }
        Self {
            head: BASE,
            free: COUNT,
            minimum_free: COUNT,
        }
    }

    pub fn take(&mut self, owner: u64) -> u64 {
        if owner == 0 || owner == UNTOUCHED || self.head == 0 {
            return 0;
        }
        let pa = self.head;
        let at = record(pa);
        unsafe {
            let state = read(at);
            ensure((state == 0 || state == UNTOUCHED) && self.free > 0, 0x102);
            self.head = read(at + 8);
            write(at, owner);
            write(at + 8, 0);
            // Initial RAM contents are unknown. All subsequent frees clear
            // the data before linking a frame into the free list.
            if state == UNTOUCHED {
                fill_frame(pa, 0);
            }
        }
        self.account(1);
        pa
    }

    pub fn need(&mut self, owner: u64) -> u64 {
        let pa = self.take(owner);
        ensure(pa != 0, 0x103);
        pa
    }

    pub fn release(&mut self, owner: u64, pa: u64) -> bool {
        if owner == 0 || owner == UNTOUCHED || !valid(pa) {
            return false;
        }
        let at = record(pa);
        unsafe {
            if read(at) != owner {
                return false;
            }
            // The VM removes all user mappings before releasing the frame.
            fill_frame(pa, 0);
            write(at, 0);
            write(at + 8, self.head);
        }
        self.free = self.free + 1;
        self.head = pa;
        true
    }
    pub fn put(&mut self, owner: u64, pa: u64) {
        ensure(self.release(owner, pa), 0x104);
    }

    pub fn test(&mut self, kernel: u64, pressure: fn(&mut Frames, u64)) {
        let start = self.free;
        let a = self.need(100);
        paint(a);
        ensure(!self.release(101, a) && !self.release(100, a + 1), 0x105);
        ensure(
            !self.release(100, BASE - 4096) && !self.release(100, END),
            0x106,
        );
        ensure(!zero(a), 0x107);
        self.put(100, a);
        ensure(!self.release(100, a) && zero(a), 0x108);
        let b = self.need(101);
        ensure(a == b && zero(b), 0x109);
        self.put(101, b);

        // Drain the free list. The allocated pages hold the test chain.
        let mut head = 0u64;
        let mut n = 0u64;
        while n < start {
            let p = self.need(102);
            unsafe {
                write(p, head);
            }
            head = p;
            n = n + 1;
        }
        ensure(self.free == 0 && self.take(102) == 0, 0x10a);
        while head != 0 {
            let next = unsafe { read(head) };
            self.put(102, head);
            head = next;
            if self.free == 8 {
                pressure(self, kernel);
                ensure(self.free == 8, 0x10c);
            }
        }
        ensure(self.free == start, 0x10b);
        // A sample must see the transient peak, even after every test
        // allocation has already returned to the free list.
        ensure(
            self.peak_used() == COUNT && self.peak_used() == COUNT - start,
            0x112,
        );
        say!(b"FRAMES PASS owner double-free bounds scrub exhausted pressure restored=\0");
        crate::hex(start);
        crate::newline();
    }
}
// The control page gives each CPU a disjoint free list.
impl Frames {
    pub fn lend(&mut self, n: u64) -> u64 {
        ensure(n > 0 && self.free >= n, 0x10d);
        let head = self.head;
        let mut tail = head;
        let mut i = 1u64;
        unsafe {
            while i < n {
                tail = read(record(tail) + 8);
                i = i + 1;
            }
            self.head = read(record(tail) + 8);
            write(record(tail) + 8, 0);
        }
        self.account(n);
        head
    }
    pub unsafe fn borrowed(head: u64, n: u64) -> Self {
        ensure(valid(head), 0x10e);
        Self {
            head,
            free: n,
            minimum_free: n,
        }
    }
    pub fn finish(self, n: u64) -> u64 {
        ensure(self.free == n, 0x10f);
        self.head
    }
    pub fn reclaim(&mut self, head: u64, n: u64) {
        let mut tail = head;
        let mut i = 0u64;
        unsafe {
            loop {
                let rec = record(tail);
                ensure(read(rec) == 0, 0x110);
                i = i + 1;
                let next = read(rec + 8);
                if i == n {
                    ensure(next == 0, 0x111);
                    write(rec + 8, self.head);
                    break;
                }
                tail = next;
            }
        }
        self.head = head;
        self.free = self.free + n;
    }
}
