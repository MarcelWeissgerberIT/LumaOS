//! J713 first light. Only write visible pixels, never read the display surface.
//! All sizes and colors are derived from the validated firmware handoff.
use super::Video;
use crate::phys::{byte, put, read, write};
use crate::text::boot;
use crate::{profile, typeface, unifont, utf8};

const MARK: &[u8; 5184] = include_bytes!("../build/apple/mark.raw");
const MINT: u64 = 0x86efd2;
const WHITE: u64 = 0xf3fffc;
const MUTED: u64 = 0xb9d7de;

fn div(n: u64, d: u64) -> u64 {
    let q: u64;
    unsafe {
        asm!("udiv {},{},{}",out(reg)q,in(reg)n,in(reg)d,options(nostack));
    }
    q
}

fn lerp(a: u64, b: u64, t: u64) -> u64 {
    (a * (256 - t) + b * t + 128) >> 8
}

fn mix(a: u64, b: u64, t: u64) -> u64 {
    (lerp(a >> 16, b >> 16, t) << 16)
        | (lerp((a >> 8) & 255, (b >> 8) & 255, t) << 8)
        | lerp(a & 255, b & 255, t)
}

struct Glyph {
    data: u64,
    width: u64,
    height: u64,
    wide: bool,
}
impl Glyph {
    fn new(code: u64, style: u64) -> Self {
        if utf8::cells(code) == 2 {
            return Self {
                data: unifont::find(code),
                width: 16,
                height: 16,
                wide: true,
            };
        }
        let p = typeface::face(code + style);
        if p == 0 {
            return Self {
                data: 0,
                width: 5,
                height: 0,
                wide: false,
            };
        }
        unsafe {
            Self {
                data: p + 2,
                width: byte(p),
                height: byte(p + 1),
                wide: false,
            }
        }
    }
    fn coverage(&self, x: u64, y: u64) -> u64 {
        // Sample an extra clear pixel around each glyph for interpolation.
        if x == 0 || x > self.width || y == 0 || y > self.height {
            return 0;
        }
        if self.data == 0 {
            return unsafe { byte(MARK as *const _ as u64 + (y - 1) * 72 + x - 1) };
        }
        let i = (y - 1) * self.width + x - 1;
        if self.wide {
            let b = unsafe { byte(self.data + (i >> 3)) };
            ((b >> (7 - (i & 7))) & 1) * 255
        } else {
            let b = unsafe { byte(self.data + (i >> 1)) };
            ((b >> ((i & 1) * 4)) & 15) * 17
        }
    }
    fn sample(&self, u: u64, v: u64) -> u64 {
        let x = u >> 8;
        let y = v >> 8;
        let a = lerp(self.coverage(x, y), self.coverage(x + 1, y), u & 255);
        let b = lerp(
            self.coverage(x, y + 1),
            self.coverage(x + 1, y + 1),
            u & 255,
        );
        let c = lerp(a, b, v & 255);
        // Tighten the transition after bilinear scaling.
        if c <= 48 {
            0
        } else if c >= 208 {
            256
        } else {
            div((c - 48) * 256, 160)
        }
    }
}

impl Video {
    fn unit(&self) -> u64 {
        let x = div(self.width, 640);
        let y = div(self.height, 360);
        if x >= 4 && y >= 4 {
            4
        } else if x < y {
            x
        } else {
            y
        }
    }
    fn sky(&self, y: u64) -> u64 {
        let t = div(y * 256, self.height);
        mix(0x061325, 0x236279, t * t >> 8)
    }
    fn sky_rows(&self, top: u64, h: u64) {
        let mut y = top;
        while y < top + h {
            self.rect(0, y, self.width, 1, self.sky(y));
            y = y + 1;
        }
    }
    // Edges in 1/256 pixel units. Blend against the previous layer
    // analytically, without reading the framebuffer.
    fn ridge(&self, x: u64, edge: u64, ink: u64, under: u64) {
        let y = edge >> 8;
        if y >= self.height {
            return;
        }
        self.rect(x, y, 1, 1, mix(ink, under, edge & 255));
        self.rect(x, y + 1, 1, self.height - y - 1, ink);
    }
    fn horizon(&self) {
        let mut x = 0u64;
        while x < self.width {
            let t = div(x * 65536, self.width);
            let r = 65536 - t;
            let h = self.height;
            let a = 234 * h - ((h * t * t * 49) >> 32);
            let b = 247 * h - ((h * r * r * 54) >> 32);
            let c = 261 * h - ((h * t * t * 52) >> 32);
            let far = mix(0x21435e, 0x418c9b, t >> 8);
            let middle = mix(0x256574, 0x102c45, t >> 8);
            let near = mix(0x173e58, 0x0c243b, t >> 8);
            self.ridge(x, a, far, self.sky(a >> 8));
            self.ridge(x, b, middle, if b > a { far } else { self.sky(b >> 8) });
            self.ridge(x, c, near, if c > b { middle } else { far });
            x = x + 1;
        }
    }
    fn draw_glyph(&self, g: &Glyph, left: u64, top: u64, s: u64, ink: u64, background: u64) {
        let mut y = 0u64;
        while y < g.height * s {
            let bg = if background == 0 {
                self.sky(top + y)
            } else {
                background
            };
            let v = 128 + div(y * 256 + 128, s);
            let mut x = 0u64;
            while x < g.width * s {
                let a = g.sample(128 + div(x * 256 + 128, s), v);
                if a > 0 {
                    self.rect(left + x, top + y, 1, 1, mix(bg, ink, a));
                }
                x = x + 1;
            }
            y = y + 1;
        }
    }
    // A measurement pass keeps the wordmark and translated labels centered.
    fn label(&self, p: u64, y: u64, style: u64, ink: u64, badge: bool) {
        self.caption(p, y, style, ink, if badge { 0x283744 } else { 0 }, badge);
    }
    fn caption(&self, p: u64, y: u64, style: u64, ink: u64, bg: u64, badge: bool) {
        let s = self.unit();
        let mut end = p;
        while end < p + 160 && unsafe { byte(end) } != 0 {
            end = end + 1;
        }
        let mut pos = p;
        let mut width = 0u64;
        while pos < end {
            let c = utf8::decode(pos, end - pos);
            width = width + (Glyph::new(c.code, style).width + 1) * s;
            pos = pos + c.len;
        }
        if width == 0 || width + 40 * s > self.width {
            return;
        }
        let mut x = (self.width - width + s) >> 1;
        if badge {
            let radius = 17 * s;
            let mut i = 0u64;
            while i < radius {
                let mut dx = 0u64;
                while (dx + 1) * (dx + 1) + i * i <= radius * radius {
                    dx = dx + 1;
                }
                self.rect(x - dx, y + 11 * s - i, width + 2 * dx, 2 * i + 1, bg);
                i = i + 1;
            }
        }
        pos = p;
        while pos < end {
            let c = utf8::decode(pos, end - pos);
            let g = Glyph::new(c.code, style);
            if g.data != 0 {
                let top = if g.wide { y + 3 * s } else { y };
                self.draw_glyph(&g, x, top, s, ink, bg);
            }
            x = x + (g.width + 1) * s;
            pos = pos + c.len;
        }
    }
    pub fn first_frame(&self, report: u64, apple: bool) {
        let s = self.unit();
        let cy = self.height >> 1;
        self.sky_rows(0, self.height);
        self.horizon();
        let mode = if apple {
            boot::AIR_EARLY as *const _ as u64
        } else {
            boot::AIR_SIMULATED as *const _ as u64
        };
        // Keep the status clear of the upper camera area, even on a
        // full-height panel. No assumption about a firmware notch crop.
        self.label(mode, 31 * s, 0, 0xffd69a, true);
        let logo = Glyph {
            data: 0,
            width: 72,
            height: 72,
            wide: false,
        };
        self.draw_glyph(&logo, (self.width - 72 * s) >> 1, cy - 100 * s, s, MINT, 0);
        self.label(
            b"LumaOS\0" as *const _ as u64,
            cy - 18 * s,
            256,
            WHITE,
            false,
        );
        self.label(
            boot::AIR_DEVICE as *const _ as u64,
            cy + 27 * s,
            0,
            MUTED,
            false,
        );
        unsafe {
            write(report + 216, (profile::AIR_BOARD << 16) | profile::AIR_CHIP);
            write(report + 224, self.width);
            write(report + 232, self.height);
            write(report + 240, self.stride);
            write(report + 248, 0);
        }
        self.progress(report, 1);
    }
    pub fn progress(&self, report: u64, stage: u64) {
        let s = self.unit();
        let mut i = 0u64;
        while i < 4 {
            let x = (self.width >> 1) + i * 46 * s - 90 * s;
            let color = if i < stage { MINT } else { 0x345368 };
            self.rect(x, (self.height >> 1) + 65 * s, 42 * s, 3 * s, color);
            i = i + 1;
        }
        unsafe {
            // Record the actual MMU state after each completed draw. The
            // oldest byte comes first, with SCTLR_EL1.M in the high bit.
            let control: u64;
            asm!("dsb sy", "mrs {},sctlr_el1", out(reg)control, options(nostack));
            let sample = stage | ((control & 1) << 7);
            write(report + 248, (read(report + 248) << 8) | sample);
        }
    }
    fn subtitle(&self, text: u64, ink: u64) {
        let s = self.unit();
        let top = (self.height >> 1) + 27 * s;
        self.sky_rows(top, 22 * s);
        self.label(text, top, 0, ink, false);
    }
    #[cfg(system_image)]
    pub fn system_ready(&self, headline: u64) {
        self.subtitle(headline, MINT);
    }
    // Replace the boot progress indicator only after a frame from HOME.BIN.
    // Preserve row padding, the live clock area and the keyboard status.
    #[cfg(system_image)]
    pub fn home(&self, sizes: u64) {
        let s = self.unit();
        let top = (self.height >> 1) + 52 * s;
        self.sky_rows(top, 24 * s);
        // A bounded label beside the detected memory size. The text area
        // is separate from the clock and the directory reader's scratch page.
        crate::ensure(
            boot::AIR_HARDWARE_LEN <= 80 && boot::AIR_UNIT_LEN <= 24,
            0xb0e,
        );
        let buf = (&raw const crate::__test_page) as u64 + 4352;
        let pos = super::decimal(buf, sizes >> 32);
        let start = pos - boot::AIR_HARDWARE_LEN;
        unsafe {
            let mut i = 0u64;
            while i < boot::AIR_HARDWARE_LEN {
                put(start + i, byte(boot::AIR_HARDWARE as *const _ as u64 + i));
                i = i + 1;
            }
            i = 0;
            while i <= boot::AIR_UNIT_LEN {
                put(buf + 16 + i, byte(boot::AIR_UNIT as *const _ as u64 + i));
                i = i + 1;
            }
        }
        self.label(start, top, 0, WHITE, false);
    }
    pub fn details(&self, visible: bool) {
        if visible {
            self.subtitle(boot::AIR_DETAILS as *const _ as u64, MUTED);
        } else {
            #[cfg(system_image)]
            self.system_ready(crate::system::headline());
            #[cfg(not(system_image))]
            self.subtitle(boot::AIR_DEVICE as *const _ as u64, MUTED);
        }
    }
    pub fn keyboard(&self, status: u64, pressed: bool, details: bool) {
        let s = self.unit();
        let top = (self.height >> 1) + 112 * s;
        let tint = if pressed { 0x185650u64 } else { 0x132d40 };
        let ink = if status == 4 {
            0xffcd90u64
        } else if pressed || status == 3 {
            MINT
        } else {
            MUTED
        };
        let name = if status == 1 {
            boot::AIR_DETECTED as *const _ as u64
        } else if status == 2 {
            boot::AIR_WAIT as *const _ as u64
        } else if status == 4 {
            boot::AIR_STOP as *const _ as u64
        } else if pressed {
            boot::AIR_DOWN as *const _ as u64
        } else if details {
            boot::AIR_BACK as *const _ as u64
        } else {
            boot::AIR_READY as *const _ as u64
        };
        let left = (self.width - 340 * s) >> 1;
        let mut i = 0u64;
        while i < 16 * s {
            let mut dx = 0u64;
            while (dx + 1) * (dx + 1) + i * i <= 256 * s * s {
                dx = dx + 1;
            }
            self.rect(
                left - dx,
                top + 11 * s - i,
                340 * s + 2 * dx,
                2 * i + 1,
                tint,
            );
            i = i + 1;
        }
        self.caption(name, top, 0, ink, tint, false);
    }
    pub fn air_clock(&self, text: u64) {
        let s = self.unit();
        let top = (self.height >> 1) + 80 * s;
        let pos = (&raw const crate::__test_page) as u64 + 4160;
        unsafe {
            write(pos, text);
            put(pos + 8, 0);
        }
        let mut i = 0u64;
        while i < 22 * s {
            self.rect(
                (self.width >> 1) - 60 * s,
                top + i,
                120 * s,
                1,
                self.sky(top + i),
            );
            i = i + 1;
        }
        self.label(pos, top, 0, MINT, false);
    }
}
