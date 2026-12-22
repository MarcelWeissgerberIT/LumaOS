//! CPU 0 owns the one network transport. Hand control back to the event loop
//! during DNS, socket waits and long TLS calculations. Each queued operation
//! owns copies of its URL and response, never a pointer into an EL0 process.
use super::*;
use crate::{pulse, pulse_resources, vault};

const DESKTOP: u64 = 0xcd02_0000;
const WORKER: u64 = DESKTOP + 8;
const ACTIVE: u64 = DESKTOP + 16;
const RUNNING: u64 = DESKTOP + 24;
const CANCEL: u64 = DESKTOP + 32;
const DEADLINE: u64 = DESKTOP + 40;
const SERIAL: u64 = DESKTOP + 48;
const FIRST: u64 = 0xcd03_0000;
const STRIDE: u64 = 0x11000;
const END: u64 = FIRST + 3 * STRIDE;
const STACK: u64 = 0xcd10_0000;
const TOP: u64 = STACK + 0x40000;

// A zero ticket marks an empty slot. ORDER is a monotonic FIFO sequence.
const ORDER: u64 = 8;
const SIZE: u64 = 16;
const HTTPS: u64 = 24;
const DONE: u64 = 32;
const STATUS: u64 = 40;
const COUNT: u64 = 48;
const URL: u64 = 64;
const BODY: u64 = 4096;

fn at(p: u64) -> u64 {
    unsafe { read(p) }
}
fn save(p: u64, v: u64) {
    unsafe { write(p, v) }
}

// Do not consume ESP-AT response bytes in the idle-status poll while
// a request owns the serial port.
pub fn busy() -> bool {
    at(ACTIVE) != 0
}

pub fn ram_bytes() -> u64 {
    4096 + (END - FIRST) + (TOP - STACK)
}

pub fn init() {
    vault::clear(DESKTOP, 64);
    vault::clear(FIRST, END - FIRST);
    vault::clear(STACK, TOP - STACK);
}

// The two private stacks obey the kernel's soft-float AAPCS64. Save all
// nonvolatile registers and an explicit continuation. No user-provided
// value is used as a PC or SP. Neither context migrates between CPUs.
#[inline(never)]
unsafe fn switch(from: u64, to: u64) {
    asm!(
        "sub sp, sp, #112",
        "stp x19,x20,[sp,#0]", "stp x21,x22,[sp,#16]",
        "stp x23,x24,[sp,#32]", "stp x25,x26,[sp,#48]",
        "stp x27,x28,[sp,#64]", "stp x29,x30,[sp,#80]",
        "adr x9, 2f", "str x9,[sp,#96]",
        "mov x9, sp", "str x9,[x0]", "ldr x9,[x1]", "mov sp,x9",
        "ldp x19,x20,[sp,#0]", "ldp x21,x22,[sp,#16]",
        "ldp x23,x24,[sp,#32]", "ldp x25,x26,[sp,#48]",
        "ldp x27,x28,[sp,#64]", "ldp x29,x30,[sp,#80]",
        "ldr x9,[sp,#96]", "add sp,sp,#112", "br x9", "2:",
        in("x0")from, in("x1")to, clobber_abi("C")
    );
}

// Terminal and boot-time calls use the same transport synchronously.
pub fn cooperate() -> bool {
    if at(RUNNING) == 0 {
        return false;
    }
    if at(CANCEL) == 0 && pulse::now() >= at(DEADLINE) {
        unsafe {
            switch(WORKER, DESKTOP);
        }
    }
    at(CANCEL) != 0
}

extern "C" fn work() -> ! {
    let slot = at(ACTIVE);
    let page = download(
        slot + URL,
        at(slot + SIZE),
        slot + BODY,
        at(slot + HTTPS) != 0,
    );
    save(slot + COUNT, page.n);
    save(slot + STATUS, page.status);
    save(slot + DONE, 1);
    unsafe {
        switch(WORKER, DESKTOP);
    }
    crate::fail(0x753)
}

fn step(slot: u64) {
    if at(ACTIVE) == 0 {
        save(ACTIVE, slot);
        save(WORKER, TOP - 112);
        save(TOP - 16, work as *const () as u64);
    }
    let previous = pulse_resources::enter(WEB_PROCESS);
    save(DEADLINE, pulse::now() + (pulse::hz() >> 9));
    save(RUNNING, 1);
    unsafe {
        switch(DESKTOP, WORKER);
    }
    save(RUNNING, 0);
    pulse_resources::leave(previous);
    if at(slot + DONE) != 0 {
        save(ACTIVE, 0);
        vault::clear(STACK, TOP - STACK);
    }
}

fn live(d: u64, t: u64) -> bool {
    d != 0 && (at(d + WEB_LIVE) == t || at(d + WEB_LIVE + 8) == t || at(d + WEB_LIVE + 16) == t)
}
fn prune(d: u64) {
    let mut slot = FIRST;
    while slot < END {
        let t = at(slot);
        if t != 0 && !live(d, t) {
            if at(ACTIVE) == slot {
                // Resume once for transport cleanup (including any pending
                // TX completion). While cancelled cooperate never suspends.
                save(CANCEL, 1);
                step(slot);
                save(CANCEL, 0);
            }
            vault::clear(slot, STRIDE);
            say!(b"ZUNDER CANCEL\r\n\0");
        }
        slot = slot + STRIDE;
    }
}
pub fn cancel() {
    prune(0);
}

pub fn enqueue(proc: &Program, t: u64, n: u64) -> u64 {
    let d = proc.page(0);
    let url = proc.page(2);
    if t == 0 || at(d + WEB_PENDING) != t || !live(d, t) || !valid(url, n) {
        return 2;
    }
    let secure = starts(url, n, b"https://\0" as *const _ as u64, false);
    if !secure && !starts(url, n, b"http://\0" as *const _ as u64, false) {
        return 2;
    }
    prune(d);
    let mut free = 0u64;
    let mut slot = FIRST;
    while slot < END {
        if at(slot) == t {
            return 7;
        }
        if at(slot) == 0 {
            free = slot;
        }
        slot = slot + STRIDE;
    }
    if free == 0 {
        return 7;
    }
    save(SERIAL, at(SERIAL) + 1);
    save(free, t);
    save(free + ORDER, at(SERIAL));
    save(free + SIZE, n);
    save(free + HTTPS, if secure { 1 } else { 0 });
    vault::copy(free + URL, url, n);
    say!(b"ZUNDER QUEUED\r\n\0");
    0
}

// Status zero is private to the broker and never sent to the app.
pub fn poll(proc: &Program) -> Page {
    let d = proc.page(0);
    prune(d);
    let mut next = at(ACTIVE);
    if next == 0 {
        let mut slot = FIRST;
        while slot < END {
            if at(slot) != 0
                && at(slot + DONE) == 0
                && (next == 0 || at(slot + ORDER) < at(next + ORDER))
            {
                next = slot;
            }
            slot = slot + STRIDE;
        }
    }
    if next != 0 {
        step(next);
    }
    let mut slot = FIRST;
    while slot < END {
        if at(slot) != 0 && at(slot + DONE) != 0 && at(slot) == at(d + WEB_PENDING) {
            let secure =
                at(slot + HTTPS) != 0 && at(slot + STATUS) >= 100 && at(slot + STATUS) <= 599;
            let status = at(slot + STATUS);
            let page = Page {
                n: at(slot + COUNT),
                status: if status == 0 { 4 } else { status },
            };
            vault::copy(proc.page(2), slot + URL, at(slot + SIZE));
            save(d + LEN, at(slot + SIZE));
            save(d + TLS_OK, if secure { 1 } else { 0 });
            deliver(proc, slot + BODY, page.n);
            vault::clear(slot, STRIDE);
            report(&page, secure);
            return page;
        }
        slot = slot + STRIDE;
    }
    Page { n: 0, status: 0 }
}
