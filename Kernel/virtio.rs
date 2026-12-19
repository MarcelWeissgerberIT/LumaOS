//! VirtIO-MMIO v2 auf QEMUs virt-Board. Eine Queue, bei Netzwerken zwei.
//! CPU 0 besitzt die Ringe exklusiv. Drei Seiten pro Queue im EL1-RAM.
//! DMA und MMIO: OASIS VirtIO 1.2, Abschnitte 2.7 und 4.2.
use crate::memory::{read, write};

#[inline(always)]
fn fence() {
    unsafe {
        asm!("dmb sy", options(nostack));
    }
}
#[inline(always)]
pub fn reg(base: u64, off: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldr {0:w}, [{1}]",out(reg)v,in(reg)(base+off),options(nostack));
    }
    v
}
pub fn set(base: u64, off: u64, v: u64) {
    unsafe {
        asm!("str {0:w}, [{1}]", in(reg)v,in(reg)(base+off),options(nostack));
    }
}
fn half(a: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldrh {0:w}, [{1}]",out(reg)v,in(reg)a,options(nostack));
    }
    v
}
fn put(a: u64, v: u64) {
    unsafe {
        asm!("strh {0:w}, [{1}]",in(reg)v,in(reg)a,options(nostack));
    }
}
pub fn find(kind: u64, start: u64) -> u64 {
    let mut b = if start == 0 { 0x0a000000u64 } else { start };
    while b < 0x0a004000 {
        if reg(b, 0) == 0x74726976 && reg(b, 4) == 2 && reg(b, 8) == kind {
            return b;
        }
        b = b + 0x200;
    }
    0
}
pub fn features(b: u64) -> u64 {
    set(b, 0x14, 0);
    reg(b, 0x10)
}
pub fn init(b: u64, q: u64, n: u64, bits: u64) -> bool {
    init_queues(b, q, n, bits, false)
}

pub fn init_queues(b: u64, q: u64, n: u64, bits: u64, pair: bool) -> bool {
    if n == 0 || n > 128 || (n & (n - 1)) != 0 || q & 4095 != 0 || b == 0 {
        return false;
    }
    set(b, 0x70, 0);
    let mut ticks = 100000u64;
    while reg(b, 0x70) != 0 {
        if ticks == 0 {
            return false;
        }
        ticks = ticks - 1;
    }
    set(b, 0x70, 1);
    set(b, 0x70, 3);
    if features(b) & bits != bits {
        return false;
    }
    set(b, 0x14, 1);
    if reg(b, 0x10) & 1 == 0 {
        return false;
    }
    set(b, 0x24, 0);
    set(b, 0x20, bits);
    set(b, 0x24, 1);
    set(b, 0x20, 1);
    set(b, 0x70, 11);
    if reg(b, 0x70) != 11 {
        return false;
    }
    if !ring(b, 0, q, n) || (pair && !ring(b, 1, q + 12288, n)) {
        return false;
    }
    set(b, 0x70, 15);
    reg(b, 0x70) == 15
}
fn ring(b: u64, index: u64, q: u64, n: u64) -> bool {
    set(b, 0x30, index);
    if reg(b, 0x44) != 0 || reg(b, 0x34) < n {
        return false;
    }
    let mut p = q;
    while p < q + 12288 {
        unsafe {
            write(p, 0);
        }
        p = p + 8;
    }
    put(q + 4096, 1); // NO_INTERRUPT. Polling, kein EVENT_IDX.
    fence();
    set(b, 0x38, n);
    let mut i = 0u64;
    while i < 3 {
        let pa = q + (i << 12);
        set(b, 0x80 + 16 * i, pa);
        set(b, 0x84 + 16 * i, pa >> 32);
        i = i + 1;
    }
    set(b, 0x44, 1);
    reg(b, 0x44) == 1
}
pub fn desc(q: u64, id: u64, addr: u64, len: u64, flags: u64, next: u64) {
    unsafe {
        write(q + id * 16, addr);
        write(q + id * 16 + 8, len | (flags << 32) | (next << 48));
    }
}
pub fn submit(q: u64, id: u64, n: u64) {
    let idx = half(q + 4098);
    put(q + 4100 + 2 * (idx & (n - 1)), id);
    fence();
    put(q + 4098, idx + 1);
}
pub fn kick(b: u64) {
    notify(b, 0);
}
pub fn notify(b: u64, index: u64) {
    fence();
    set(b, 0x50, index);
}
// Leseposition am Ende der Treiberseite, außerhalb des normierten Rings.
// Länge in den oberen 32 Bits. Null bedeutet, dass kein Ergebnis vorliegt.
pub fn pop(b: u64, q: u64, n: u64) -> u64 {
    let at = q + 8184;
    let last = unsafe { read(at) };
    let used = half(q + 8194);
    if last == used {
        return 0;
    }
    fence();
    let row = 8196 + 8 * (last & (n - 1));
    let id = reg(q, row);
    let len = reg(q, row + 4);
    unsafe {
        write(at, (last + 1) & 65535);
    }
    let irq = reg(b, 0x60) & 3;
    if irq != 0 {
        set(b, 0x64, irq);
    }
    if id >= n {
        return 0;
    }
    (len << 32) | (id + 1)
}
