//! One VirtIO block device on QEMU virt, MMIO v2, queue 0.
//! OASIS VirtIO 1.2 section 5.2. CPU 0 owns the ring. A foreground request
//! and one background transfer may coexist and complete in either order.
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
// Descriptors 0..2 are reserved for the synchronous path and 3..5 for
// compaction. Each chain has its own request header and DMA status.
const BG_HEAD: u64 = 3;
const BG_REQUEST: u64 = REQUEST + 128;
const BG_STATUS: u64 = BG_REQUEST + 16;
const BG_EXPECT: u64 = BG_REQUEST + 24;
const BG_START: u64 = BG_REQUEST + 32;
const BG_READY: u64 = BG_REQUEST + 40;
// Completion can be consumed by either path. For writes, VirtIO returns
// only the status byte, so retain the submitted length in EL1.
const BG_OP: u64 = BG_REQUEST + 48;
const BG_LENGTH: u64 = BG_REQUEST + 56;
// Peak synchronous device latencies while a maintenance job runs.
// Include queue notification time. An asynchronous background completion
// observed by io() does not end the foreground sample.
const TRACK: u64 = REQUEST + 192;
const PEAKS: u64 = TRACK + 8;

pub fn track_io(enable: bool) {
    unsafe {
        if enable {
            write(PEAKS + IN * 8, 0);
            write(PEAKS + OUT * 8, 0);
            write(PEAKS + FLUSH * 8, 0);
        }
        write(TRACK, if enable { 1 } else { 0 });
    }
}
pub fn peak_us(op: u64) -> u64 {
    if op != IN && op != OUT && op != FLUSH {
        return 0;
    }
    let ticks = unsafe { read(PEAKS + op * 8) };
    crate::paint::div(ticks * 3000000, timeout())
}
const BUFFER: u64 = QUEUE + 0x20000;
const CHUNK: u64 = 0x20000;
const SECTOR: u64 = 512;
pub const IN: u64 = 0;
pub const OUT: u64 = 1;
pub const FLUSH: u64 = 4;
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

fn enqueue(dev: u64, op: u64, offset: u64, length: u64, pa: u64, head: u64) -> bool {
    if dev == 0 || !capacity_ok(dev) || reg(dev, 0x70) != 15 {
        return false;
    }
    if op == FLUSH {
        if offset != 0 || length != 0 || pa != 0 {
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
    let header = if head == 0 { REQUEST } else { BG_REQUEST };
    // The first word contains the LE32 request type and 32 reserved zero bits.
    unsafe {
        write(header, op);
        write(header + 8, offset >> 9);
        put(header + 16, 0xff);
    }
    let next = if op == FLUSH { head + 2 } else { head + 1 };
    desc(QUEUE, head, header, 16, 1, next);
    if op != FLUSH {
        // VirtIO takes physical addresses. The database cache is mapped
        // above the GGUF virtual range, with a model-dependent RAM base.
        let dma = if pa >= crate::mmu::DB_WINDOW {
            let delta = pa - crate::mmu::DB_WINDOW;
            if !vault::expanded() || delta > crate::mmu::DB_BYTES - length {
                return false;
            }
            crate::mmu::db_physical() + delta
        } else {
            pa
        };
        desc(
            QUEUE,
            head + 1,
            dma,
            length,
            if op == IN { 3 } else { 1 },
            head + 2,
        );
    }
    desc(QUEUE, head + 2, header + 16, 1, 2, 0);
    submit(QUEUE, head, N);
    kick(dev);
    true
}

fn timeout() -> u64 {
    let hz: u64;
    unsafe {
        asm!("mrs {}, cntfrq_el0", out(reg)hz, options(nostack));
    }
    3 * hz
}

// pop() encodes the number of bytes written by the device in the high
// word and the descriptor head + 1 in the low word. Zero means pending.
fn expected(op: u64, length: u64, head: u64) -> u64 {
    let returned = if op == IN { length + 1 } else { 1 };
    (returned << 32) | (head + 1)
}

fn account(op: u64, length: u64) {
    use crate::pulse_io;
    if op == IN {
        pulse_io::completed(pulse_io::READ, length);
    } else if op == OUT {
        pulse_io::completed(pulse_io::WRITE, length);
    }
}

fn complete_background(result: u64) -> bool {
    unsafe {
        if result == 0 || result != read(BG_EXPECT) || read(BG_READY) != 0 || byte(BG_STATUS) != 0 {
            return false;
        }
        write(BG_READY, 1);
        // A foreground waiter can reap an unrelated LumaDB maintenance request.
        let previous = crate::pulse_resources::enter(0);
        account(read(BG_OP), read(BG_LENGTH));
        crate::pulse_resources::leave(previous);
    }
    true
}

// The caller owns a disjoint buffer until poll_background returns 1 or
// the device is reset. A completed request still reserves this slot until
// the background task consumes its result.
pub fn background(dev: u64, op: u64, offset: u64, length: u64, pa: u64) -> bool {
    if dev == 0 || dev != device() || unsafe { read(BG_EXPECT) } != 0 {
        return false;
    }
    if !enqueue(dev, op, offset, length, pa, BG_HEAD) {
        return false;
    }
    unsafe {
        write(BG_START, now());
        write(BG_OP, op);
        write(BG_LENGTH, length);
        write(BG_EXPECT, expected(op, length, BG_HEAD));
        write(BG_READY, 0);
    }
    true
}

// Return 0 while pending, 1 once complete, or 2 on error. Check for a
// completion before the timeout, even after a long scheduling delay.
pub fn poll_background(dev: u64) -> u64 {
    if dev == 0 || dev != device() || unsafe { read(BG_EXPECT) } == 0 {
        return 2;
    }
    if unsafe { read(BG_READY) } == 0 {
        let result = pop(dev, QUEUE, N);
        if result == 0 {
            return if now() - unsafe { read(BG_START) } > timeout() {
                2
            } else {
                0
            };
        }
        if !complete_background(result) {
            return 2;
        }
    }
    unsafe {
        write(BG_EXPECT, 0);
    }
    1
}

pub fn io(dev: u64, op: u64, offset: u64, length: u64, pa: u64) -> bool {
    let start = now();
    if !enqueue(dev, op, offset, length, pa, 0) {
        return false;
    }
    let limit = timeout();
    loop {
        let result = pop(dev, QUEUE, N);
        if result != 0 {
            if result == expected(op, length, 0) {
                if unsafe { read(TRACK) } != 0 {
                    let elapsed = now() - start;
                    let slot = PEAKS + op * 8;
                    unsafe {
                        if elapsed > read(slot) {
                            write(slot, elapsed);
                        }
                    }
                }
                if unsafe { byte(STATUS) } != 0 {
                    return false;
                }
                account(op, length);
                return true;
            }
            if !complete_background(result) {
                return false;
            }
            continue;
        }
        if now() - start > limit {
            return false;
        }
        unsafe {
            asm!("yield", options(nostack));
        }
    }
}

pub fn flush(dev: u64) -> bool {
    io(dev, FLUSH, 0, 0, 0)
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
    track_io(false);
    unsafe {
        write(DEVICE, 0);
    }
    // Stop requests and DMA buffer accesses after an error.
    set(dev, 0x70, 0);
    let mut limit = 100000u64;
    while reg(dev, 0x70) != 0 && limit > 0 {
        limit = limit - 1;
    }
    // Never reuse memory that a stalled device may still be writing.
    crate::ensure(reg(dev, 0x70) == 0, 0x72f);
    unsafe {
        asm!("dmb sy", options(nostack));
        write(BG_EXPECT, 0);
    }
    vault::wipe();
    say!(b"STORAGE DENIED image or device unavailable\r\n\0");
}

pub fn start(template: u64) {
    unsafe {
        write(DEVICE, 0);
        write(BG_EXPECT, 0);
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
