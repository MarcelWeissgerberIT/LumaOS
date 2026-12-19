//! Die VM lädt die Higgsfield-Textur. EL1 zeichnet auf einen eigenen Bildschirm.
//! Der Gast sucht das ramfb-Gerät im fw_cfg-Verzeichnis und richtet es ein.
//! Alle Register und Deskriptoren dieser Schnittstelle sind big-endian.
use crate::ensure;
use crate::memory::byte;
use crate::memory::{write, Frames, SYSTEM};
const IO: u64 = 0x0902_0000;
const REQUEST: u64 = 0xc200_0010;
pub const ATLAS: u64 = 0xc400_0000;
pub const SCREEN: u64 = 0xc600_0000;
pub const WIDTH: u64 = 1360;
pub const HEIGHT: u64 = 768;

fn select(key: u64) {
    unsafe {
        asm!("strh {0:w}, [{1}]","dsb sy",in(reg)(key<<8),in(reg)(IO+8),options(nostack));
    }
}
fn next(n: u64) -> u64 {
    let mut value = 0u64;
    let mut i = 0u64;
    while i < n {
        value = (value << 8) | unsafe { byte(IO) };
        i = i + 1;
    }
    value
}
fn directory() -> u64 {
    select(0);
    if next(4) != 0x51454d55 {
        return 0;
    }
    select(1);
    if next(1) & 2 == 0 {
        return 0;
    }
    select(0x19);
    let count = next(4);
    if count > 512 {
        return 0;
    }
    let mut i = 0u64;
    while i < count {
        let size = next(4);
        let key = next(2);
        next(2);
        let prefix = next(8);
        let suffix = next(2);
        // "etc/ramfb" mit Nullterminator.
        if prefix == 0x6574632f72616d66 && suffix == 0x6200 && size == 28 {
            return key;
        }
        next(8);
        next(8);
        next(8);
        next(8);
        next(8);
        next(6);
        i = i + 1;
    }
    0
}
fn big(value: u64) -> u64 {
    let out: u64;
    unsafe {
        asm!("rev {}, {}",out(reg)out,in(reg)value,options(nostack));
    }
    out
}
pub fn init(frames: &mut Frames) -> bool {
    if unsafe { crate::memory::read(REQUEST) } != 0x4c554d41 {
        return false;
    }
    let key = directory();
    ensure(key >= 32, 0x800);
    let dma = frames.need(SYSTEM);
    let info = dma + 64;
    unsafe {
        // Adresse, XR24, Flags, Abmessungen und Zeilenlänge in Bytes.
        write(info, big(SCREEN));
        write(info + 8, big(0x34325258u64 << 32));
        write(info + 16, big((WIDTH << 32) | HEIGHT));
        write(info + 24, big((WIDTH * 4) << 32));
        // fw_cfg SELECT + WRITE. Länge 28 Byte, Adresse physisch.
        write(dma, big((key << 48) | (0x18u64 << 32) | 28));
        write(dma + 8, big(info));
        asm!("dsb sy", options(nostack));
        write(IO + 16, big(dma));
        asm!("dsb sy", options(nostack));
        let mut budget = 1000000u64;
        loop {
            let status: u64;
            asm!("ldr {0:w}, [{1}]",out(reg)status,in(reg)dma,options(nostack));
            if status == 0 {
                break;
            }
            ensure(status & 0x01000000 == 0 && budget > 0, 0x801);
            budget = budget - 1;
        }
        asm!("dsb sy", options(nostack));
    }
    frames.put(SYSTEM, dma);
    say!(b"DISPLAY PASS ramfb 1360x768 XR24 desktop\r\n\0");
    true
}
