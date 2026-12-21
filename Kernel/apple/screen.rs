//! Use the existing boot framebuffer without probing the DCP or GPU.
use crate::phys::{byte, read};
use crate::text::boot;
use crate::{unifont, utf8};
#[path = "air.rs"]
mod air;

// Lowercase vowels leave their top two rows available for accents.
fn latin(c: u64) -> u64 {
    match c {
        228 => crate::font::glyph(97) | 0x0a000000000000,
        233 => crate::font::glyph(101) | 0x02040000000000,
        246 => crate::font::glyph(111) | 0x0a000000000000,
        252 => crate::font::glyph(117) | 0x0a000000000000,
        _ => crate::font::glyph(c),
    }
}

pub struct Video {
    pub air: bool,
    pub pa: u64,
    pub depth: u64,
    width: u64,
    height: u64,
    stride: u64,
}
impl Video {
    pub fn load(v: u64, air: bool) -> Self {
        unsafe {
            Self {
                air,
                pa: read(v),
                stride: read(v + 16),
                width: read(v + 24),
                height: read(v + 32),
                depth: read(v + 40) & 255,
            }
        }
    }
    pub fn bytes(&self) -> u64 {
        self.stride * self.height
    }
    pub fn valid(&self, first: u64, stop: u64) -> bool {
        self.width >= 640
            && self.width <= 8192
            && self.height >= 360
            && self.height <= 8192
            && self.stride >= self.width * 4
            && self.stride <= 65536
            && self.stride & 3 == 0
            && (self.depth == 30 || self.depth == 32)
            && crate::aligned(self.pa)
            && crate::inside(
                self.pa,
                (self.bytes() + 16383) & 0xffffffffc000,
                first,
                stop,
            )
    }
    fn rect(&self, x: u64, y: u64, w: u64, h: u64, c: u64) {
        if x + w > self.width || y + h > self.height {
            return;
        }
        let color = if self.depth == 30 {
            ((c & 255) << 2) | ((c & 0xff00) << 4) | ((c & 0xff0000) << 6)
        } else {
            c
        };
        let mut row = y;
        while row < y + h {
            let mut addr = self.pa + row * self.stride + 4 * x;
            let limit = addr + 4 * w;
            while addr < limit {
                unsafe {
                    asm!("str {0:w},[{1}]",in(reg)color,in(reg)addr,options(nostack));
                }
                addr = addr + 4;
            }
            row = row + 1;
        }
    }
    fn text(&self, at: u64, row: u64, s: u64, color: u64, scale: u64) {
        let ox = (self.width - 304 * scale) >> 1;
        let oy = (self.height - 158 * scale) >> 1;
        // All callers provide NUL-terminated strings. Bound input in bytes
        // separately from the visible width in cells.
        let mut end = s;
        while end < s + 49 * 4 && unsafe { byte(end) } != 0 {
            end = end + 1;
        }
        let mut pos = s;
        let mut column = at;
        while pos < end {
            let ch = utf8::decode(pos, end - pos);
            let cells = utf8::cells(ch.code);
            if column + cells > 49 {
                break;
            }
            // A 16x16 glyph at half the pixel scale fits two 6x8 cells.
            let wide = if cells == 2 {
                unifont::find(ch.code)
            } else {
                0
            };
            let step = if wide != 0 { scale >> 1 } else { scale };
            let offset = if wide != 0 { 2 } else { 0 };
            let left = ox + (column * 6 + offset) * scale;
            let width = if wide != 0 { 16u64 } else { 5 };
            let height = if wide != 0 { 16u64 } else { 7 };
            let bits = latin(ch.code);
            let mut y = 0u64;
            while y < height {
                let dots = if wide != 0 {
                    let p = wide + 2 * y;
                    unsafe { (byte(p) << 8) | byte(p + 1) }
                } else {
                    bits >> ((6 - y) * 8)
                };
                let mut x = 0u64;
                while x < width {
                    if (dots >> (width - 1 - x)) & 1 != 0 {
                        self.rect(
                            left + x * step,
                            oy + row * scale + y * step,
                            step,
                            step,
                            color,
                        );
                    }
                    x = x + 1;
                }
                y = y + 1;
            }
            pos = pos + ch.len;
            column = column + cells;
        }
    }
    pub fn clock(&self, text: u64) {
        if self.air {
            self.air_clock(text);
            return;
        }
        let scale = self.scale();
        let pos = (&raw const crate::__test_page) as u64 + 4160;
        unsafe {
            crate::phys::write(pos, text);
            crate::phys::put(pos + 8, 0);
        }
        let ox = (self.width - 304 * scale) >> 1;
        let oy = (self.height - 158 * scale) >> 1;
        self.rect(
            ox + 35 * 6 * scale,
            oy + 143 * scale,
            48 * scale,
            7 * scale,
            0x10232b,
        );
        self.text(35, 143, pos, 0x7de2bb, scale);
    }
    fn scale(&self) -> u64 {
        if self.width >= 2000 && self.height >= 1200 {
            6
        } else if self.width >= 1280 && self.height >= 720 {
            4
        } else {
            2
        }
    }
    pub fn show(&self, el: u64, size: u64, count: u64, wlan: u64, apple: bool) {
        let scale = self.scale();
        let ox = (self.width - 304 * scale) >> 1;
        let oy = (self.height - 158 * scale) >> 1;
        let light = 0xf3f7f6u64;
        let mint = 0x7de2bbu64;
        let muted = 0xb3c6c8u64;
        self.rect(
            ox - 6 * scale,
            oy - 6 * scale,
            316 * scale,
            170 * scale,
            0x10232b,
        );
        let mut y = 0u64;
        while y < 24 {
            let mut x = 0u64;
            while x < 24 {
                let a = crate::mark::alpha(x, y);
                let c = (shade(16, a) << 16) | (shade(35, a) << 8) | shade(43, a);
                self.rect(ox + x * scale, oy + y * scale, scale, scale, c);
                x = x + 1;
            }
            y = y + 1;
        }
        self.rect(ox, oy + 32 * scale, 304 * scale, scale, 0x36545b);
        self.rect(ox, oy + 32 * scale, 55 * scale, scale, mint);
        self.text(6, 2, boot::TITLE as *const _ as u64, mint, scale);
        let mode = if apple {
            boot::EARLY_START as *const _ as u64
        } else {
            boot::SIMULATED_CPU as *const _ as u64
        };
        self.text(6, 16, mode, muted, scale);
        self.text(0, 44, boot::DEVICE_TREE as *const _ as u64, light, scale);
        let mode = if el == 2 {
            boot::START_EL2 as *const _ as u64
        } else {
            boot::START_EL1 as *const _ as u64
        };
        self.text(0, 61, mode, light, scale);
        self.text(
            12,
            61,
            boot::MEMORY_PROTECTION as *const _ as u64,
            light,
            scale,
        );
        self.text(0, 78, boot::MEMORY as *const _ as u64, light, scale);
        let place = (&raw const crate::__test_page) as u64 + 4096;
        self.text(6, 78, decimal(place, size >> 20), light, scale);
        self.text(14, 78, boot::MEMORY_UNIT as *const _ as u64, light, scale);
        self.text(27, 78, decimal(place, count), light, scale);
        self.text(34, 78, boot::NODE_COUNT as *const _ as u64, light, scale);
        self.text(0, 95, boot::IPC as *const _ as u64, light, scale);
        self.text(0, 112, boot::WIFI as *const _ as u64, muted, scale);
        self.text(6, 112, crate::wlan::label(wlan), muted, scale);
        self.text(0, 143, boot::SERVICES as *const _ as u64, mint, scale);
        unsafe {
            asm!("dsb sy", options(nostack));
        }
    }
}
fn decimal(p: u64, mut v: u64) -> u64 {
    let mut pos = p + 16;
    unsafe {
        crate::phys::put(pos, 0);
    }
    loop {
        let q: u64;
        unsafe {
            asm!("udiv {},{},{}",out(reg)q,in(reg)v,in(reg)10u64,options(nostack));
        }
        pos = pos - 1;
        unsafe {
            crate::phys::put(pos, 48 + v - q * 10);
        }
        v = q;
        if v == 0 {
            return pos;
        }
    }
}
fn shade(base: u64, a: u64) -> u64 {
    let v = base * (255 - a) + 255 * a + 128;
    (v + (v >> 8)) >> 8
}
