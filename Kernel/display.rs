//! The VM loads the Higgsfield texture. EL1 draws to its own display.
//! The guest locates ramfb in the fw_cfg directory and configures it.
//! All registers and descriptors in this interface are big-endian.
use crate::ensure;
use crate::memory::byte;
use crate::memory::{write, Frames, SYSTEM};
const IO: u64 = 0x0902_0000;
const REQUEST: u64 = 0xc200_0010;
const HOST_SIZE: u64 = 0xc300_d088;
pub const ATLAS: u64 = 0xc400_0000;
pub const SCREEN: u64 = 0xc600_0000;
pub const WALL: u64 = 0xc700_0000;
// Preview RGB data ends at 0xc7be8300. The compositor occupies
// [0xc7c00000, 0xc7ffc000) before the network region at 0xc8000000.
pub const BACK: u64 = 0xc7c0_0000;
// All desktop layout and application coordinates remain logical pixels.
pub const WIDTH: u64 = 1360;
pub const HEIGHT: u64 = 768;

// A size hint is sent only for full-screen launches. Give the logical
// desktop a little room inside the physical raster on *both* axes, even
// on a 16:9 panel. The 1440 x 810 minimum leaves 40 columns and 21 rows
// per side for the same continuous wallpaper. No UI pixels are resampled.
// Fixed-size launches and diagnostics without a hint stay pixel-identical.
const FULL_WIDTH: u64 = 1440;
const FULL_HEIGHT: u64 = 810;

pub struct Layout {
    pub width: u64,
    pub height: u64,
    pub left: u64,
    pub top: u64,
}

// Extend one axis to the nearest even pixel count, so both margins have
// the same size. Bound the calculation by the reserved 16 MiB scanout.
fn extent(span: u64, ratio: u64, other: u64) -> u64 {
    let pixels = crate::paint::div(span * ratio + other, other * 2);
    let limit = crate::paint::div(WALL - SCREEN, span * 8);
    if pixels > limit {
        limit * 2
    } else {
        pixels * 2
    }
}

pub fn layout() -> Layout {
    let hint = unsafe { crate::memory::read(HOST_SIZE) };
    let w = hint >> 32;
    let h = hint & 0xffff_ffff;
    let mut width = WIDTH;
    let mut height = HEIGHT;
    if w != 0 && h != 0 {
        width = FULL_WIDTH;
        height = FULL_HEIGHT;
        if w * FULL_HEIGHT > h * FULL_WIDTH {
            width = extent(FULL_HEIGHT, w, h);
        } else {
            height = extent(FULL_WIDTH, h, w);
        }
    }
    Layout {
        width,
        height,
        left: (width - WIDTH) >> 1,
        top: (height - HEIGHT) >> 1,
    }
}

pub struct Cursor {
    pub x: u64,
    pub y: u64,
    pub inside: bool,
}

// VirtIO tablet reports span the whole framebuffer, including wallpaper.
// Outside coordinates are deliberately not clamped onto a live control.
pub fn cursor(event: u64) -> Cursor {
    project(event, false)
}

// Never reinterpret the outside-desktop sentinel as a physical pixel.
pub fn last_cursor(full: bool, x: u64, y: u64) -> Cursor {
    let pos = crate::input::position();
    if pos != 0 {
        return project(pos, full);
    }
    let frame = layout();
    Cursor {
        x: if full { x + frame.left } else { x },
        y: if full { y + frame.top } else { y },
        inside: true,
    }
}

pub fn project(event: u64, full: bool) -> Cursor {
    let frame = layout();
    let x = ((event & 65535) * frame.width) >> 15;
    let y = (((event >> 16) & 65535) * frame.height) >> 15;
    if full {
        return Cursor {
            x,
            y,
            inside: x < frame.width && y < frame.height,
        };
    }
    if x < frame.left || y < frame.top || x >= frame.left + WIDTH || y >= frame.top + HEIGHT {
        return Cursor {
            x: WIDTH,
            y: HEIGHT,
            inside: false,
        };
    }
    Cursor {
        x: x - frame.left,
        y: y - frame.top,
        inside: true,
    }
}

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
        // NUL-terminated "etc/ramfb".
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
    crate::paint::reset_target();
    let fb = layout();
    ensure(
        fb.width >= WIDTH && fb.height >= HEIGHT && fb.width * fb.height * 4 <= WALL - SCREEN,
        0x802,
    );
    let dma = frames.need(SYSTEM);
    let info = dma + 64;
    unsafe {
        // Address, XR24, flags, dimensions and stride in bytes.
        write(info, big(SCREEN));
        write(info + 8, big(0x34325258u64 << 32));
        write(info + 16, big((fb.width << 32) | fb.height));
        write(info + 24, big((fb.width * 4) << 32));
        // fw_cfg SELECT + WRITE. Length 28 bytes, physical address.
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
    if fb.width == WIDTH && fb.height == HEIGHT {
        say!(b"DISPLAY PASS ramfb 1360x768 XR24 desktop\r\n\0");
    } else {
        say!(b"DISPLAY PASS ramfb XR24 desktop width=\0");
        crate::hex(fb.width);
        say!(b" height=\0");
        crate::hex(fb.height);
        crate::newline();
    }
    true
}
