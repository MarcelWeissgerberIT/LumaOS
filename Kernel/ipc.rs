//! Unidirektionaler lokaler Kanal. Nur der Kernel kennt die Seitennummer.
//! Ein Prozess besitzt genau einen oder keinen Endpunkt. Die vom Benutzer
//! genannte Nummer allein verleiht keine Rechte. Kein Zugriff auf Nutzerzeiger.
use crate::ensure;
use crate::memory::{read, write};
const CAP: u64 = 16;
const GENERATION: u64 = 8;
const TX: u64 = 16;
const RX: u64 = 24;
const HEAD: u64 = 32;
const TAIL: u64 = 40;
const DATA: u64 = 64;
pub struct Endpoint {
    page: u64,
    handle: u64,
}

// Kritische Abschnitte enthalten nur EL1-Operationen mit fester oberer Grenze.
// Der Kanal bleibt bis nach der letzten Rückgabe aller zugehörigen CPUs belegt.
fn lock(page: u64) {
    unsafe {
        asm!("2:","ldaxr {temp}, [{addr}]","cbnz {temp}, 2b",
             "stxr {temp:w}, {one}, [{addr}]","cbnz {temp:w}, 2b",
             temp=out(reg)_, addr=in(reg)page, one=in(reg)1u64, options(nostack));
    }
}
fn unlock(page: u64) {
    unsafe {
        asm!("stlr xzr, [{}]",in(reg)page,options(nostack));
    }
}
impl Endpoint {
    pub fn grant(page: u64, handle: u64) -> Self {
        Self { page, handle }
    }
    pub fn call(&self, pid: u64, op: u64, handle: u64, input: u64, output: &mut u64) -> u64 {
        *output = 0;
        if self.page == 0 || self.handle != handle || handle < 2 {
            return 0;
        }
        let p = self.page;
        lock(p);
        let mut ok = 0u64;
        unsafe {
            let generation = read(p + GENERATION);
            let head = read(p + HEAD);
            let tail = read(p + TAIL);
            if generation != 0 && tail >= head && tail - head <= CAP {
                if op == 6
                    && handle == generation
                    && pid == read(p + TX)
                    && tail - head < CAP
                    && tail < 0xffffffffffffffff
                {
                    write(p + DATA + (tail & 15) * 8, input);
                    write(p + TAIL, tail + 1);
                    ok = 1;
                } else if op == 7 && handle == generation + 1 && pid == read(p + RX) && head < tail
                {
                    let slot = p + DATA + (head & 15) * 8;
                    *output = read(slot);
                    write(slot, 0);
                    write(p + HEAD, head + 1);
                    ok = 1;
                }
            }
        }
        unlock(p);
        ok
    }
}
fn reset(p: u64, epoch: u64, tx: u64, rx: u64) {
    lock(p);
    unsafe {
        write(p + GENERATION, 0);
        let mut i = TX;
        while i < DATA + CAP * 8 {
            write(p + i, 0);
            i = i + 8;
        }
        if epoch != 0 {
            write(p + TX, tx);
            write(p + RX, rx);
            write(p + GENERATION, epoch);
        }
    }
    unlock(p);
}
pub fn preflight(p: u64, epoch: u64) {
    // Gleiches Postfach, selbe Prozessnummer, andere Generation.
    let old = epoch + 0x8000000000000000;
    reset(p, old, 1, 17);
    let tx = Endpoint::grant(p, old);
    let rx = Endpoint::grant(p, old + 1);
    let mut out = 0u64;
    ensure(
        rx.call(17, 7, old + 1, 0, &mut out) == 0 && tx.call(2, 6, old, 5, &mut out) == 0,
        0x500,
    );
    let mut i = 0u64;
    while i < CAP {
        ensure(tx.call(1, 6, old, i, &mut out) == 1, 0x501);
        i = i + 1;
    }
    ensure(tx.call(1, 6, old, 42, &mut out) == 0, 0x502);
    reset(p, 0, 0, 0);
    ensure(rx.call(17, 7, old + 1, 0, &mut out) == 0 && out == 0, 0x503);
    reset(p, epoch, 1, 17);
    ensure(tx.call(1, 6, old, 42, &mut out) == 0, 0x504);
    ensure(unsafe { read(p + DATA + 120) } == 0, 0x505);
}
pub fn finish(p: u64, epoch: u64) {
    ensure(
        unsafe { read(p + HEAD) == 1024 && read(p + TAIL) == 1024 },
        0x506,
    );
    reset(p, 0, 0, 0);
    let mut out = 1u64;
    ensure(
        Endpoint::grant(p, epoch).call(1, 6, epoch, 1, &mut out) == 0 && out == 0,
        0x507,
    );
    say!(b"IPC PASS messages=1024 capacity=16 denied=1 revoked=1 fifo=1\r\n\0");
}
