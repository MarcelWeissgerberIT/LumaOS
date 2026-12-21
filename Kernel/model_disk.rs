//! Dedicated read-only VirtIO block device for the GGUF file.
//! The queue stays in EL1. Only the model program gets a readable
//! mapping after the final DMA transfer completes.
use crate::{
    memory::{byte, put, read, write},
    program,
    virtio::*,
};
const QUEUE: u64 = 0xc3100000;
const REQUEST: u64 = QUEUE + 0x3000;
const STATUS: u64 = REQUEST + 16;
const N: u64 = 8;
const RO: u64 = 1 << 5;
const GIB: u64 = 1 << 30;
const START: u64 = 8 * GIB;
const STEP: u64 = 1024 * 1024;

fn now() -> u64 {
    let n: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0",out(reg)n,options(nostack));
    }
    n
}
fn load(dev: u64, bytes: u64) -> bool {
    if dev == 0 || bytes < 512 || bytes > 8 * GIB || !init(dev, QUEUE, N, RO) {
        return false;
    }
    let gen = reg(dev, 0xfc);
    let sectors = reg(dev, 0x100) | (reg(dev, 0x104) << 32);
    if sectors != bytes >> 9 || reg(dev, 0xfc) != gen {
        return false;
    }
    let limit = sectors << 9;
    let hz: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    let mut at = 0u64;
    while at < limit {
        let n = if limit - at > STEP { STEP } else { limit - at };
        if reg(dev, 0x70) != 15 || reg(dev, 0xfc) != gen {
            return false;
        }
        unsafe {
            write(REQUEST, 0);
            write(REQUEST + 8, at >> 9);
            put(STATUS, 255);
        }
        desc(QUEUE, 0, REQUEST, 16, 1, 1);
        desc(QUEUE, 1, START + at, n, 3, 2);
        desc(QUEUE, 2, STATUS, 1, 2, 0);
        submit(QUEUE, 0, N);
        kick(dev);
        let begin = now();
        loop {
            let item = pop(dev, QUEUE, N);
            if item != 0 {
                if item != (((n + 1) << 32) | 1) || unsafe { byte(STATUS) } != 0 {
                    return false;
                }
                // Only complete sectors use the block device. The boot
                // loader supplies any trailing partial sector separately.
                crate::pulse_io::completed(crate::pulse_io::READ, n);
                break;
            }
            if now() - begin > hz * 8 {
                return false;
            }
            unsafe {
                asm!("yield", options(nostack));
            }
        }
        at = at + n;
    }
    set(dev, 0x70, 0);
    unsafe {
        asm!("dsb sy", options(nostack));
    }
    reg(dev, 0x70) == 0
}
// Only for explicitly configured models. Test the original profile
// with exactly one data drive separately.
pub fn select() -> u64 {
    let mut dev = find(2, 0);
    let mut model = 0u64;
    let mut storage = 0u64;
    while dev != 0 {
        if features(dev) & RO != 0 {
            crate::ensure(model == 0, 0xc20);
            model = dev;
        } else {
            crate::ensure(storage == 0, 0xc21);
            storage = dev;
        }
        dev = find(2, dev + 0x200);
    }
    let bytes = program::gguf();
    crate::ensure(
        unsafe { read(0xc300d010) } == bytes & 511 && load(model, bytes),
        0xc22,
    );
    crate::pulse_io::model_loaded();
    say!(b"GGUF READY read-only bytes=\0");
    crate::hex(bytes);
    crate::newline();
    storage
}
