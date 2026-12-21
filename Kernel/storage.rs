//! One VirtIO block device on QEMU virt, MMIO v2, queue 0.
//! OASIS VirtIO 1.2 section 5.2. CPU 0 issues one request at a time.
//! DMA destinations lie entirely in reserved EL1 RAM.
use crate::exfat::{put, SIZE};
use crate::memory::{byte, read, write};
use crate::vault;
use crate::virtio::{desc, features, find, init, kick, pop, reg, set, submit};

const QUEUE: u64 = 0xc300_0000;
const N: u64 = 8;
const REQUEST: u64 = QUEUE + 0x3000;
const STATUS: u64 = REQUEST + 16;
const DEVICE: u64 = REQUEST + 64;
const BUFFER: u64 = QUEUE + 0x20000;
const CHUNK: u64 = 0x20000;
const SECTOR: u64 = 512;
pub const IN: u64 = 0;
pub const OUT: u64 = 1;
const FLUSH: u64 = 4;
const F_RO: u64 = 1 << 5;
const F_FLUSH: u64 = 1 << 9;

// The cache holds the complete allocated region of the 0.5 profile.
// All other sectors must contain only zeros on every comparison.
pub const CACHE: u64 = 0xc340_0000;
pub const INDEX: u64 = 0x804000;
pub const PREFIX: u64 = 0x908000;
pub const PROBE: u64 = 0xc300_8000;

fn capacity() -> u64 {
    if vault::mode() {
        vault::device_size()
    } else {
        SIZE
    }
}

fn capacity_ok(dev: u64) -> bool {
    let generation = reg(dev, 0xfc);
    let sectors = reg(dev, 0x100) | (reg(dev, 0x104) << 32);
    generation == reg(dev, 0xfc) && sectors == capacity() >> 9
}

fn now() -> u64 {
    let ticks: u64;
    unsafe {
        asm!("isb", "mrs {}, cntpct_el0", out(reg)ticks, options(nostack));
    }
    ticks
}

// The classic profile can write only from its bounded cache.
// The encrypted profile supplies its own buffers for ciphertext.
fn request(dev: u64, op: u64, offset: u64, length: u64) -> bool {
    if op == OUT && (length > PREFIX || offset > PREFIX - length) {
        return false;
    }
    io(
        dev,
        op,
        offset,
        length,
        if op == IN { BUFFER } else { CACHE + offset },
    )
}

pub fn io(dev: u64, op: u64, offset: u64, length: u64, pa: u64) -> bool {
    if dev == 0 || !capacity_ok(dev) || reg(dev, 0x70) != 15 {
        return false;
    }
    if op == FLUSH {
        if offset != 0 || length != 0 {
            return false;
        }
    } else if (op != IN && op != OUT)
        || length == 0
        || length > CHUNK
        || (length | offset) & (SECTOR - 1) != 0
        || offset > capacity() - length
        || pa == 0
        || pa > 0xffff_ffff_ffff_ffff - length
    {
        return false;
    }
    // The first word contains the LE32 request type and 32 reserved zero bits.
    unsafe {
        write(REQUEST, op);
        write(REQUEST + 8, offset >> 9);
        put(STATUS, 0xff);
    }
    desc(QUEUE, 0, REQUEST, 16, 1, if op == FLUSH { 2 } else { 1 });
    if op != FLUSH {
        // VirtIO takes physical addresses. The database cache is mapped
        // above the GGUF virtual range, with a model-dependent RAM base.
        let dma = if pa >= crate::mmu::DB_WINDOW {
            let delta = pa - crate::mmu::DB_WINDOW;
            if !vault::expanded() || delta > (2 << 30) - length {
                return false;
            }
            crate::mmu::db_physical() + delta
        } else {
            pa
        };
        desc(QUEUE, 1, dma, length, if op == IN { 3 } else { 1 }, 2);
    }
    desc(QUEUE, 2, STATUS, 1, 2, 0);
    submit(QUEUE, 0, N);
    kick(dev);
    let start = now();
    let hz: u64;
    unsafe {
        asm!("mrs {}, cntfrq_el0", out(reg)hz, options(nostack));
    }
    loop {
        let result = pop(dev, QUEUE, N);
        if result != 0 {
            let returned = if op == IN { length + 1 } else { 1 };
            return result == ((returned << 32) | 1) && unsafe { byte(STATUS) } == 0;
        }
        if now() - start > 3 * hz {
            return false;
        }
        unsafe {
            asm!("yield", options(nostack));
        }
    }
}

pub fn flush(dev: u64) -> bool {
    request(dev, FLUSH, 0, 0)
}

// The driver may write only after successful validation of the entire medium.
// A failed read can never trigger formatting.
fn matches(dev: u64, blank: bool) -> bool {
    let mut offset = 0u64;
    while offset < SIZE {
        if !request(dev, IN, offset, CHUNK) {
            return false;
        }
        let mut i = 0u64;
        while i < CHUNK {
            let expected = if blank || offset + i >= PREFIX {
                0
            } else {
                unsafe { read(CACHE + offset + i) }
            };
            if unsafe { read(BUFFER + i) } != expected {
                return false;
            }
            i = i + 8;
        }
        offset = offset + CHUNK;
    }
    true
}

fn initialize(dev: u64) -> bool {
    transfer(dev, OUT, SECTOR) && flush(dev) && request(dev, OUT, 0, SECTOR) && flush(dev)
}

fn transfer(dev: u64, op: u64, start: u64) -> bool {
    let mut offset = start;
    while offset < PREFIX {
        let n = if PREFIX - offset > CHUNK {
            CHUNK
        } else {
            PREFIX - offset
        };
        if !request(dev, op, offset, n) {
            return false;
        }
        if op == IN {
            let mut i = 0u64;
            while i < n {
                unsafe {
                    write(CACHE + offset + i, read(BUFFER + i));
                }
                i = i + 8;
            }
        }
        offset = offset + n;
    }
    true
}

fn mount(dev: u64, template: u64) -> bool {
    if features(dev) & F_RO != 0 || !init(dev, QUEUE, N, F_FLUSH) || !capacity_ok(dev) {
        return false;
    }
    if vault::mode() {
        return vault::mount(dev, template);
    }
    if !vault::classic() {
        return false;
    }
    // The note header selects only the validation procedure to try.
    // Check lengths and all data independently, including unused space
    // and the final sector, before the first write.
    if !request(dev, IN, crate::lumafs::NOTE, 8192) {
        return false;
    }
    let blank = unsafe { read(BUFFER + 4096) } == 0;
    if !crate::lumafs::prepare_disk(template, BUFFER, blank)
        || !transfer(dev, IN, INDEX)
        || !crate::lumafs::restore()
        || !matches(dev, blank)
    {
        return false;
    }
    if blank {
        if !initialize(dev) || !matches(dev, false) {
            return false;
        }
        say!(b"STORAGE NEW exFAT=32MiB virtio-blk flush=on\r\n\0");
    } else {
        say!(b"STORAGE OPEN exFAT=32MiB virtio-blk flush=on\r\n\0");
    }
    true
}

fn disable(dev: u64) {
    unsafe {
        write(DEVICE, 0);
    }
    // Stop requests and DMA buffer accesses after an error.
    set(dev, 0x70, 0);
    let mut limit = 100000u64;
    while reg(dev, 0x70) != 0 && limit > 0 {
        limit = limit - 1;
    }
    vault::wipe();
    say!(b"STORAGE DENIED image or device unavailable\r\n\0");
}

pub fn start(template: u64) {
    unsafe {
        write(DEVICE, 0);
    }
    let external = crate::program::gguf() > 0;
    let dev = if external {
        crate::model_disk::select()
    } else {
        find(2, 0)
    };
    if dev == 0 {
        vault::wipe();
        return;
    }
    if (!external && find(2, dev + 0x200) != 0) || !mount(dev, template) {
        disable(dev);
        return;
    }
    unsafe {
        write(DEVICE, dev);
    }
}

pub fn online() -> bool {
    crate::smp::id() == 0 && unsafe { read(DEVICE) } != 0
}

pub fn device() -> u64 {
    if online() {
        unsafe { read(DEVICE) }
    } else {
        0
    }
}
pub fn abort() {
    if online() {
        disable(device());
    }
}

pub fn begin() -> bool {
    if !online() {
        return false;
    }
    let dev = unsafe { read(DEVICE) };
    if vault::mode() {
        if vault::unchanged(dev) {
            return true;
        }
        disable(dev);
        return false;
    }
    // Before each save, compare the entire medium against its last
    // validated state. Leave unrecognized media untouched.
    if !matches(dev, false) {
        disable(dev);
        return false;
    }
    true
}

pub fn commit(files: bool) -> bool {
    if !online() {
        return false;
    }
    let dev = unsafe { read(DEVICE) };
    if vault::mode() {
        if vault::commit(dev) {
            return true;
        }
        disable(dev);
        return false;
    }
    // The boot checksum excludes VolumeDirty and PercentInUse.
    unsafe {
        put(CACHE + 106, 2);
    }
    let persisted = request(dev, OUT, 0, SECTOR)
        && flush(dev)
        && request(dev, OUT, crate::lumafs::NOTE, 4096 + SECTOR)
        && if files {
            request(dev, OUT, crate::exfat::BITMAP, 3 * 4096) && transfer(dev, OUT, INDEX)
        } else {
            request(dev, OUT, crate::exfat::ROOT, SECTOR)
        }
        && flush(dev);
    if !persisted {
        disable(dev);
        return false;
    }
    unsafe {
        put(CACHE + 106, 0);
    }
    if !request(dev, OUT, 0, SECTOR) || !flush(dev) || !matches(dev, false) {
        disable(dev);
        return false;
    }
    true
}

pub fn save(src: u64, length: u64) -> bool {
    if !begin() || !crate::lumafs::update_note(src, length) || !commit(false) {
        return false;
    }
    say!(b"STORAGE SAVED note bytes=\0");
    crate::hex(length);
    crate::newline();
    true
}
