//! CPU renderer. The boot texture supplies the Higgsfield landscape.
//! The guest composites windows and the custom bitmap font.
#[path = "mark.rs"]
mod mark;
#[path = "pulse_plot.rs"]
mod pulse_plot;
pub use self::pulse_plot::chart;
use crate::display::{layout, ATLAS, BACK, HEIGHT, SCREEN, WALL, WIDTH};
use crate::memory::{byte, write};
pub const INK: u64 = 0xffffff;
pub const CARD: u64 = 0xf7fbfc;
pub const LIT: u64 = 0xe5edf0;
pub const LINE: u64 = 0xd3e0e5;
pub const WHITE: u64 = 0x182f3c;
pub const SOFT: u64 = 0x506573;
pub const PEACH: u64 = 0x006e65;
pub const MINT: u64 = 0x00776d;

#[inline(always)]
pub fn div(a: u64, b: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("udiv {}, {}, {}",out(reg)v,in(reg)a,in(reg)b,options(nostack));
    }
    v
}
// Only CPU 0 can change the active composition target, between frames.
// The full-size target follows the 120 MiB staging area at 0xd1800000
// and ends before the vault test area at 0xda000000. No EL0 mappings.
const FULL_BUFFER: u64 = 0xd900_0000;
const TARGET: u64 = 0xc300_d0a0;
const THEME: u64 = TARGET + 8;
struct Surface {
    base: u64,
    width: u64,
    height: u64,
}
impl Surface {
    fn at(&self, x: u64, y: u64) -> u64 {
        self.base + (y * self.width + x) * 4
    }
}
fn surface() -> Surface {
    let size = unsafe { crate::memory::read(TARGET) };
    if size == 0 {
        Surface {
            base: BACK,
            width: WIDTH,
            height: HEIGHT,
        }
    } else {
        Surface {
            base: FULL_BUFFER,
            width: size >> 32,
            height: size & 0xffff_ffff,
        }
    }
}
fn pix(x: u64, y: u64) -> u64 {
    (y * WIDTH + x) * 4
}
fn rgb(a: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldr {0:w}, [{1}]",out(reg)v,in(reg)a,options(nostack));
    }
    v
}
fn set(a: u64, v: u64) {
    unsafe {
        asm!("str {0:w}, [{1}]",in(reg)v,in(reg)a,options(nostack));
    }
}
fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    while i < n {
        unsafe {
            asm!("ldp x9,x10,[{0}]","ldp x11,x12,[{0},#16]",
                 "stp x9,x10,[{1}]","stp x11,x12,[{1},#16]",
                 in(reg)(src+i),in(reg)(dst+i),out("x9") _,out("x10") _,out("x11") _,out("x12") _,options(nostack));
        }
        i = i + 32;
    }
}
// Filter on an 8-pixel grid and bilinearly scale to the screen.
// Process color channels separately. Only the landscape supplies texture
// data, so windows in the same position show the same landscape.
const FROST: u64 = 0xc7400000;
const GRID: u64 = 0xc7800000;
pub fn mix(a: u64, b: u64, t: u64) -> u64 {
    let v = 256 - t;
    ((((a & 0xff00ff) * v + (b & 0xff00ff) * t) >> 8) & 0xff00ff)
        | ((((a & 0xff00) * v + (b & 0xff00) * t) >> 8) & 0xff00)
}
fn sample(x: u64, y: u64) -> u64 {
    let col = if x >= 170 { 169 } else { x };
    let row = if y >= 96 { 95 } else { y };
    GRID + (row * 170 + col) * 4
}
pub(crate) fn reset_target() {
    unsafe { write(TARGET, 0) };
}
pub fn has_evening() -> bool {
    unsafe { crate::memory::read(0xc300d040) == 1 }
}
pub fn wallpaper(evening: bool) {
    unsafe { write(THEME, if evening { 1 } else { 0 }) };
    let source = if evening && has_evening() {
        0xc5000000
    } else {
        ATLAS
    };
    // Sample one continuous landscape for the scanout and the canvas.
    // The margins are static until the next wallpaper change. Only the
    // centered desktop is copied again when an application repaints.
    let frame = layout();
    let w = frame.width;
    let h = frame.height;
    let legacy = w == WIDTH && h == HEIGHT;
    let wide = w * 9 >= h * 16;
    let span_x = if legacy || wide {
        2720
    } else {
        div(1530 * w, h)
    };
    let span_y = if wide { div(2720 * h, w) } else { 1530 };
    let mut y = 0u64;
    while y < h {
        let sy = ((1530 - span_y) >> 1) + div(y * span_y, h);
        let row = source + (if sy > 1528 { 1528 } else { sy }) * 2720 * 4;
        let tint = if y < 172 {
            div((172 - y) * (172 - y) * 136, 172 * 172)
        } else {
            0
        };
        let mut x = 0u64;
        while x < w {
            let sx = ((2720 - span_x) >> 1) + div(x * span_x, w);
            let at = row + (if sx > 2718 { 2718 } else { sx }) * 4;
            let a = mix(rgb(at), rgb(at + 4), 128);
            let b = mix(rgb(at + 10880), rgb(at + 10884), 128);
            let c = mix(a, b, 128);
            let dst = if x >= frame.left
                && x < frame.left + WIDTH
                && y >= frame.top
                && y < frame.top + HEIGHT
            {
                WALL + pix(x - frame.left, y - frame.top)
            } else {
                SCREEN + (y * w + x) * 4
            };
            set(dst, mix(c, 0x042037, tint));
            x = x + 1;
        }
        y = y + 1;
    }
    y = 0;
    while y < 96 {
        let mut x = 0u64;
        while x < 170 {
            let mut k = 0u64;
            let mut rg = 0u64;
            let mut blue = 0u64;
            while k < 64 {
                let xx = x * 8 + (k & 7) * 6;
                let yy = y * 8 + (k >> 3) * 6;
                let sx = if xx < 18 {
                    0
                } else if xx >= WIDTH + 18 {
                    WIDTH - 1
                } else {
                    xx - 18
                };
                let sy = if yy < 18 {
                    0
                } else if yy >= HEIGHT + 18 {
                    HEIGHT - 1
                } else {
                    yy - 18
                };
                let c = rgb(WALL + pix(sx, sy));
                rg = rg + (c & 0xff00ff);
                blue = blue + (c & 0xff00);
                k = k + 1;
            }
            set(
                sample(x, y),
                ((rg >> 6) & 0xff00ff) | ((blue >> 6) & 0xff00),
            );
            x = x + 1;
        }
        y = y + 1;
    }
    y = 0;
    while y < HEIGHT {
        let mut x = 0u64;
        while x < WIDTH {
            let i = x >> 3;
            let j = y >> 3;
            let t = (y & 7) * 32;
            let a = mix(rgb(sample(i, j)), rgb(sample(i, j + 1)), t);
            let b = mix(rgb(sample(i + 1, j)), rgb(sample(i + 1, j + 1)), t);
            let mut u = 0u64;
            while u < 8 {
                set(FROST + pix(x + u, y), mix(a, b, u * 32));
                u = u + 1;
            }
            x = x + 8;
        }
        y = y + 1;
    }
}
// Edge pixel coverage for a quarter circle. Radial distances are
// in half-pixels. Skip division outside the edge band.
pub(crate) fn coverage(col: u64, row: u64, r: u64) -> u64 {
    if col >= r || row >= r {
        return 255;
    }
    let x = 2 * (r - col) - 1;
    let y = 2 * (r - row) - 1;
    let d = x * x + y * y;
    let inner = (2 * r - 1) * (2 * r - 1);
    let outer = inner + 8 * r;
    if d <= inner {
        255
    } else if d >= outer {
        0
    } else {
        div(255 * (outer - d), 8 * r)
    }
}
fn cutout(row: u64, h: u64, r: u64) -> u64 {
    let d = if row < r {
        r - row - 1
    } else if row + r >= h {
        row + r + 1 - h
    } else {
        return 0;
    };
    let mut n = 0u64;
    while (r - n) * (r - n) + d * d > r * r {
        n = n + 1;
    }
    n
}
// Small chrome controls sit on the current surface. Tint that surface
// directly so the landscape never shines through an opaque window.
pub fn lens(x: u64, y: u64, w: u64, h: u64, r: u64, tint: u64, alpha: u64) {
    let buf = surface();
    if x + w > buf.width || y + h > buf.height || r == 0 || w < 2 * r || h < 2 * r {
        return;
    }
    let mut j = 0u64;
    while j < h {
        let row = if j < r { j } else { h - 1 - j };
        let light = div(26 * (h - j) * (h - j), h * h);
        let rim = if j < h >> 1 { 122 } else { 42 };
        let mut p = buf.at(x, y + j);
        let mut i = 0u64;
        while i < w {
            let col = if i < r { i } else { w - 1 - i };
            let t = coverage(col, row, r);
            if t != 0 {
                let inner = if col == 0 || row == 0 {
                    0
                } else {
                    coverage(col - 1, row - 1, r - 1)
                };
                let base = rgb(p);
                let body = mix(base, tint, alpha);
                let color = mix(body, INK, light + ((rim * (255 - inner)) >> 8));
                set(p, if t == 255 { color } else { mix(base, color, t) });
            }
            p = p + 4;
            i = i + 1;
        }
        j = j + 1;
    }
}
// The border follows the curve. A bright upper edge catches the light.
pub fn glass(x: u64, y: u64, w: u64, h: u64, r: u64, c: u64, alpha: u64) {
    if surface().base == FULL_BUFFER {
        lens(x, y, w, h, r, c, alpha);
        return;
    }
    if x + w > WIDTH || y + h > HEIGHT || w < 2 * r || h < 2 * r {
        return;
    }
    let mut j = 0u64;
    while j < h {
        let row = if j < r { j } else { h - 1 - j };
        let mut cut = 0u64;
        while coverage(cut, row, r) == 0 {
            cut = cut + 1;
        }
        let mut i = cut;
        let opacity = alpha + div(14 * (h - j), h);
        let rim = 30 + div((h - j) * (h - j) * 144, h * h);
        let mut pos = pix(x + cut, y + j);
        while i < w - cut {
            let bg = mix(rgb(FROST + pos), c, opacity);
            let col = if i < r { i } else { w - 1 - i };
            let color = if row == 0 || col == 0 {
                mix(bg, INK, rim)
            } else if row < r && col < r {
                let inner = coverage(col - 1, row - 1, r - 1);
                mix(bg, INK, (rim * (255 - inner)) >> 8)
            } else {
                bg
            };
            let t = coverage(col, row, r);
            set(
                BACK + pos,
                if t == 255 {
                    color
                } else {
                    mix(rgb(BACK + pos), color, t)
                },
            );
            pos = pos + 4;
            i = i + 1;
        }
        j = j + 1;
    }
}
// A narrow wash catches the upper edge of a focused window. It ends
// above the first row of application content, including at minimum size.
pub fn sheen(x: u64, y: u64, w: u64, r: u64) {
    let mut row = 1u64;
    while row < 54 {
        let mut cut = 1u64;
        while coverage(cut, row, r) != 255 {
            cut = cut + 1;
        }
        shade(x + cut, y + row, w - 2 * cut, 1, INK, (54 - row) * 2);
        row = row + 1;
    }
}
pub fn shadow(x: u64, y: u64, w: u64, h: u64, r: u64) {
    // Soft offset border. Blend only the narrow outer strips.
    let mut spread = 20u64;
    while spread > 0 {
        let mut j = 0u64;
        let ww = w + 2 * spread;
        let hh = h + 2 * spread;
        while j < hh {
            let cut = cutout(j, hh, r + spread);
            let mut i = cut;
            while i < ww - cut {
                if j >= spread + r && j + spread + r < hh && i >= spread && i + spread < ww {
                    i = ww - spread;
                    continue;
                }
                let xx = x + i - spread;
                let yy = y + j + 7 - spread;
                if xx < WIDTH && yy < HEIGHT {
                    let p = BACK + pix(xx, yy);
                    set(
                        p,
                        mix(
                            rgb(p),
                            0x071e24,
                            if spread <= 4 {
                                11
                            } else {
                                2 + ((20 - spread) >> 1)
                            },
                        ),
                    );
                }
                i = i + 1;
            }
            j = j + 1;
        }
        spread = spread - 2;
    }
}
pub fn shade(x: u64, y: u64, w: u64, h: u64, c: u64, alpha: u64) {
    let buf = surface();
    if x + w > buf.width || y + h > buf.height {
        return;
    }
    let mut row = 0u64;
    while row < h {
        let mut p = buf.at(x, y + row);
        let end = p + w * 4;
        while p < end {
            set(p, mix(rgb(p), c, alpha));
            p = p + 4;
        }
        row = row + 1;
    }
}
// The Higgsfield artwork fades into the filtered window background.
// The texture stays in EL1, independent of application data.
pub fn highlight(x: u64, y: u64, w: u64) {
    if unsafe { crate::memory::read(0xc300d038) } != 1 {
        return;
    }
    let mut j = 1u64;
    while j < 226 {
        let v = if j < 24 {
            j * 10
        } else if j < 161 {
            240
        } else {
            div(240 * (226 - j), 65)
        };
        let mut i = 1u64;
        while i < w - 1 {
            let at = BACK + pix(x + i, y + j);
            let edge = if i < 22 { i } else { w - 1 - i };
            let t = coverage(edge, j, 22);
            if t == 255 {
                let sx = if i + 336 >= w { 4 * (i + 336 - w) } else { 0 };
                let sy = if j <= 15 {
                    0
                } else if j > 203 {
                    752
                } else {
                    4 * (j - 15)
                };
                let p = 0xc7900000 + (sy * 1344 + sx) * 3;
                let a = mix(rgb(p), rgb(p + 6), 128);
                let b = mix(rgb(p + 6 * 1344), rgb(p + 6 * 1344 + 6), 128);
                let c = mix(a, b, 128);
                let art = ((c & 255) << 16) | (c & 0xff00) | (c >> 16);
                let fade = if i + 336 <= w {
                    0
                } else if i + 260 < w {
                    div((i + 336 - w) * 256, 76)
                } else {
                    256
                };
                let left = mix(0xdff5f5, 0xf5fbfe, div(i * 255, w));
                set(at, mix(rgb(at), mix(left, art, fade), v));
            }
            i = i + 1;
        }
        j = j + 1;
    }
}
pub fn preview(x: u64, y: u64, w: u64, h: u64, blue: bool) {
    let src = if blue && has_evening() {
        0xc5000000
    } else {
        ATLAS
    };
    // Keep the landscape aspect ratio as the window widens.
    let wide = w * 9 >= h * 16;
    let span_x = if wide { 2720 } else { div(1530 * w, h) };
    let span_y = if wide { div(2720 * h, w) } else { 1530 };
    let mut j = 0u64;
    while j < h {
        let sy = ((1530 - span_y) >> 1) + div((j * 2 + 1) * span_y, h * 2);
        let mut i = 0u64;
        while i < w {
            let sx = ((2720 - span_x) >> 1) + div((i * 2 + 1) * span_x, w * 2);
            let at = src + (sy * 2720 + sx) * 4;
            let col = if i < 12 { i } else { w - 1 - i };
            let row = if j < 12 { j } else { h - 1 - j };
            blend(
                x + i,
                y + j,
                mix(rgb(at), rgb(at + 10884), 128),
                coverage(col, row, 12),
            );
            i = i + 1;
        }
        j = j + 1;
    }
}
pub fn begin_full() {
    let frame = layout();
    if surface().base != FULL_BUFFER {
        let bytes = frame.width * frame.height * 4;
        crate::ensure(bytes <= 16 * 1024 * 1024, 0x806);
        unsafe { write(TARGET, (frame.width << 32) | frame.height) };
        crate::pulse_ram::full_surface(bytes, true);
    }
    rect(0, 0, frame.width, frame.height, CARD);
}
pub fn begin() {
    let prev = surface();
    if prev.base == FULL_BUFFER {
        // Also runs when a lock or credential dialog interrupts the page.
        // Restore the outer margins before handing control to the dialog.
        unsafe { write(TARGET, 0) };
        let bytes = prev.width * prev.height * 4;
        crate::vault::clear(FULL_BUFFER, bytes);
        crate::pulse_ram::full_surface(bytes, false);
        if prev.width != WIDTH || prev.height != HEIGHT {
            wallpaper(unsafe { crate::memory::read(THEME) } != 0);
        }
    }
    copy(BACK, WALL, WIDTH * HEIGHT * 4);
}
pub fn present() {
    let frame = layout();
    let dst = SCREEN + (frame.top * frame.width + frame.left) * 4;
    if surface().base == FULL_BUFFER {
        let bytes = frame.width * frame.height * 4;
        let mut i = (bytes >> 5) << 5;
        copy(SCREEN, FULL_BUFFER, i);
        // Even dimensions do not imply a multiple of 32 bytes.
        while i < bytes {
            set(SCREEN + i, rgb(FULL_BUFFER + i));
            i = i + 4;
        }
    } else if frame.width == WIDTH {
        copy(dst, BACK, WIDTH * HEIGHT * 4);
    } else {
        let mut y = 0u64;
        while y < HEIGHT {
            copy(dst + y * frame.width * 4, BACK + pix(0, y), WIDTH * 4);
            y = y + 1;
        }
    }
    unsafe {
        asm!("dsb sy", options(nostack));
    }
}
pub fn pointer(x: u64, y: u64, show: bool) {
    let buf = surface();
    let frame = layout();
    let origin = if buf.base == FULL_BUFFER {
        SCREEN
    } else {
        SCREEN + (frame.top * frame.width + frame.left) * 4
    };
    let mut j = 0u64;
    while j < 21 && y + j < buf.height {
        let mut i = 0u64;
        while i < 16 && x + i < buf.width {
            let at = buf.at(x + i, y + j);
            let dst = origin + ((y + j) * frame.width + x + i) * 4;
            if !show {
                set(dst, rgb(at));
            } else {
                // Supersample the arrow outline to smooth diagonal edges.
                let mut n = 0u64;
                let mut outer = 0u64;
                let mut inner = 0u64;
                while n < 16 {
                    let u = i * 4 + (n & 3);
                    let v = j * 4 + (n >> 2);
                    if (u <= v && v + u <= 110 && (u + v <= 77 || v <= 53 || v + 3 * u <= 108))
                        || (u * 2 + 15 >= v && u * 2 <= v + 20 && v >= 46 && v + div(u, 2) < 99)
                    {
                        outer = outer + 1;
                        if (u >= 4 && u + 8 <= v && (v <= 49 || v + 3 * u <= 92))
                            || (u * 2 + 6 >= v && u * 2 <= v + 11 && v >= 44 && v + div(u, 2) < 93)
                        {
                            inner = inner + 1;
                        }
                    }
                    n = n + 1;
                }
                if outer != 0 {
                    set(
                        dst,
                        mix(
                            rgb(at),
                            mix(0xffffff, 0x142534, div(inner * 256, outer)),
                            outer * 16,
                        ),
                    );
                }
            }
            i = i + 1;
        }
        j = j + 1;
    }
}
pub fn rect(x: u64, y: u64, w: u64, h: u64, c: u64) {
    let buf = surface();
    if x >= buf.width || y >= buf.height {
        return;
    }
    let end = if x + w > buf.width { buf.width } else { x + w };
    let mut j = y;
    while j < y + h && j < buf.height {
        let mut at = buf.at(x, j);
        let stop = buf.at(end, j);
        while at + 8 <= stop {
            unsafe {
                write(at, c | (c << 32));
            }
            at = at + 8;
        }
        if at < stop {
            set(at, c);
        }
        j = j + 1;
    }
}
pub fn panel(x: u64, y: u64, w: u64, h: u64, r: u64, c: u64) {
    let mut k = 0u64;
    while k < r {
        let mut cut = 0u64;
        while cut < r {
            let a = coverage(cut, k, r);
            if a == 255 {
                break;
            }
            if a > 0 {
                blend(x + cut, y + k, c, a);
                blend(x + w - 1 - cut, y + k, c, a);
                blend(x + cut, y + h - 1 - k, c, a);
                blend(x + w - 1 - cut, y + h - 1 - k, c, a);
            }
            cut = cut + 1;
        }
        rect(x + cut, y + k, w - 2 * cut, 1, c);
        rect(x + cut, y + h - k - 1, w - 2 * cut, 1, c);
        k = k + 1;
    }
    rect(x, y + r, w, h - 2 * r, c);
}
#[path = "icons.rs"]
mod icons;
#[path = "typeface.rs"]
mod typeface;

fn blend(x: u64, y: u64, c: u64, a: u64) {
    let buf = surface();
    if x < buf.width && y < buf.height && a != 0 {
        let p = buf.at(x, y);
        set(p, if a >= 255 { c } else { mix(rgb(p), c, a) });
    }
}
pub fn emblem(x: u64, y: u64, id: u64, color: u64) {
    let source = icons::mask(id);
    let mut j = 0u64;
    while j < 24 {
        let mut i = 0u64;
        while i < 24 {
            let coverage = if source == 0 {
                mark::alpha(i, j)
            } else {
                unsafe { byte(source + j * 24 + i) }
            };
            blend(x + i, y + j, color, coverage);
            i = i + 1;
        }
        j = j + 1;
    }
}
#[path = "tiles.rs"]
mod tiles;
fn tile_sample(src: u64, x: u64, y: u64) -> u64 {
    let p = src + (y * 56 + x) * 3;
    unsafe { (byte(p) << 16) | (byte(p + 1) << 8) | byte(p + 2) }
}
pub fn tile(x: u64, y: u64, size: u64, id: u64) {
    let source = tiles::tile(id);
    if source == 0 || size < 16 || size > 56 {
        return;
    }
    let mut j = 0u64;
    let r = (size + 2) >> 2;
    while j < size {
        let v = div((2 * j + 1) * 56 * 128, size) - 128;
        let y0 = v >> 8;
        let y1 = if y0 < 55 { y0 + 1 } else { 55 };
        let row = if j < r { j } else { size - 1 - j };
        let mut i = 0u64;
        while i < size {
            let col = if i < r { i } else { size - 1 - i };
            let t = coverage(col, row, r);
            if t != 0 {
                let u = div((2 * i + 1) * 56 * 128, size) - 128;
                let x0 = u >> 8;
                let x1 = if x0 < 55 { x0 + 1 } else { 55 };
                let a = mix(
                    tile_sample(source, x0, y0),
                    tile_sample(source, x1, y0),
                    u & 255,
                );
                let b = mix(
                    tile_sample(source, x0, y1),
                    tile_sample(source, x1, y1),
                    u & 255,
                );
                blend(x + i, y + j, mix(a, b, v & 255), t);
            }
            i = i + 1;
        }
        j = j + 1;
    }
}
pub const REGULAR: u64 = 0;
pub const LARGE: u64 = 256;
pub const DETAIL: u64 = 512;
pub const BOLD: u64 = 768;
fn face(c: u64, style: u64) -> u64 {
    let p = typeface::face(if c < 256 { c + style } else { 63 + style });
    if p == 0 && c != 32 {
        typeface::face(63 + style)
    } else {
        p
    }
}
fn advance(p: u64, style: u64) -> u64 {
    if p == 0 {
        match style {
            LARGE => 7,
            DETAIL => 3,
            _ => 4,
        }
    } else {
        unsafe { byte(p) }
    }
}
fn ink(x: u64, y: u64, p: u64, color: u64, span: u64) {
    if p == 0 {
        return;
    }
    let w = unsafe { byte(p) };
    let h = unsafe { byte(p + 1) };
    let mut row = 0u64;
    while row < h {
        let mut i = 0u64;
        while i < span {
            let col = if w > span { div(i * w, span) } else { i };
            let k = row * w + col;
            let a = unsafe { byte(p + 2 + (k >> 1)) };
            blend(x + i, y + row, color, ((a >> ((k & 1) * 4)) & 15) * 17);
            i = i + 1;
        }
        row = row + 1;
    }
}
fn wide_step(style: u64) -> u64 {
    if style == LARGE {
        26
    } else {
        17
    }
}
fn wide(x: u64, y: u64, c: u64, color: u64, style: u64) {
    let p = crate::unifont::find(c);
    if p == 0 {
        let fallback = face(63, style);
        ink(x, y - 3, fallback, color, advance(fallback, style));
        return;
    }
    if style == LARGE {
        // A 24 px title covers a 16 px bitmap at 3:2. Sample the four
        // quadrants of each output pixel on a 48 px grid for even strokes.
        let mut row = 0u64;
        while row < 24 {
            let mut col = 0u64;
            while col < 24 {
                let mut coverage = 0u64;
                let mut k = 0u64;
                while k < 4 {
                    let at = p + 2 * div(row * 2 + (k >> 1), 3);
                    let bits = unsafe { (byte(at) << 8) | byte(at + 1) };
                    if bits & (32768 >> div(col * 2 + (k & 1), 3)) != 0 {
                        coverage = coverage + 1;
                    }
                    k = k + 1;
                }
                if coverage > 0 {
                    blend(x + col, y + row - 2, color, (coverage * 255 + 2) >> 2);
                }
                col = col + 1;
            }
            row = row + 1;
        }
        return;
    }
    let mut row = 0u64;
    while row < 16 {
        let at = p + 2 * row;
        let bits = unsafe { (byte(at) << 8) | byte(at + 1) };
        let mut col = 0u64;
        while col < 16 {
            if bits & (32768 >> col) != 0 {
                blend(x + col, y + row - 2, color, 255);
                if style == BOLD {
                    blend(x + col + 1, y + row - 2, color, 96);
                }
            }
            col = col + 1;
        }
        row = row + 1;
    }
}
pub fn fixed(mut x: u64, y: u64, p: u64, n: u64, color: u64, avail: u64) {
    if crate::utf8::fixed_width(p, n) > avail {
        return;
    }
    let mut i = 0u64;
    while i < n {
        let ch = crate::utf8::decode(p + i, n - i);
        if ch.code >= 256 {
            wide(x + 4, y, ch.code, color, REGULAR);
        } else {
            letter(x, y, ch.code, color, 2);
        }
        x = x + 12 * crate::utf8::cells(ch.code);
        i = i + ch.len;
    }
}
pub fn letter(x: u64, y: u64, c: u64, color: u64, _scale: u64) {
    let p = face(c, REGULAR);
    let w = advance(p, REGULAR);
    let size = if w > 12 { 12 } else { w };
    ink(x + ((12 - size) >> 1), y - 3, p, color, size);
}
pub fn width(p: u64, n: u64, big: bool) -> u64 {
    measure(p, n, if big { LARGE } else { REGULAR })
}
pub fn measure(p: u64, n: u64, style: u64) -> u64 {
    let mut i = 0u64;
    let mut w = 0u64;
    while i < n {
        let ch = crate::utf8::decode(p + i, n - i);
        if ch.code == 0 {
            break;
        }
        w = w + if ch.code >= 256 {
            wide_step(style)
        } else {
            advance(face(ch.code, style), style)
        };
        i = i + ch.len;
    }
    w
}
pub fn words(x: u64, y: u64, p: u64, n: u64, color: u64, big: bool) {
    styled(x, y, p, n, color, if big { LARGE } else { REGULAR });
}
pub fn styled(mut x: u64, y: u64, p: u64, n: u64, color: u64, style: u64) {
    let mut i = 0u64;
    while i < n {
        let ch = crate::utf8::decode(p + i, n - i);
        if ch.code == 0 {
            break;
        }
        if ch.code >= 256 {
            wide(x, y, ch.code, color, style);
            x = x + wide_step(style);
        } else {
            let glyph = face(ch.code, style);
            let step = advance(glyph, style);
            ink(
                x,
                y - if style == LARGE { 5 } else { 3 },
                glyph,
                color,
                step,
            );
            x = x + step;
        }
        i = i + ch.len;
    }
}
pub fn text(x: u64, y: u64, p: u64, color: u64, s: u64) {
    words(x, y, p, 80, color, s == 3);
}
pub fn centered(x: u64, y: u64, w: u64, p: u64, c: u64) {
    let n = width(p, 80, false);
    if n <= w {
        words(x + ((w - n) >> 1), y, p, 80, c, false);
    }
}
pub fn number(x: u64, y: u64, n: u64, color: u64) {
    let mut d = 1u64;
    while d <= div(n, 10) {
        d = d * 10;
    }
    let mut i = 0u64;
    let mut value = n;
    while d > 0 {
        let c = div(value, d);
        letter(x + i * 12, y, 48 + c, color, 2);
        value = value - c * d;
        d = div(d, 10);
        i = i + 1;
    }
}
macro_rules! label {
    ($x:expr,$y:expr,$color:expr,$msg:expr) => {
        crate::paint::text($x, $y, $msg as *const _ as u64, $color, 2)
    };
}

// Display precomposited RGB from bounded Zunder frames, even if an image
// row crosses into a non-contiguous page. The caller validates the range.
pub fn bitmap(
    proc: &crate::program::Program,
    first: u64,
    offset: u64,
    x: u64,
    y: u64,
    w: u64,
    h: u64,
) {
    let buf = surface();
    if x + w > buf.width || y + h > buf.height {
        return;
    }
    let mut at = offset;
    let mut base = proc.page(first + (at >> 10));
    let mut j = 0u64;
    while j < h {
        let mut dst = buf.at(x, y + j);
        let mut i = 0u64;
        while i < w {
            if at & 1023 == 0 {
                base = proc.page(first + (at >> 10));
            }
            let pair = unsafe { crate::memory::read(base + ((at & 1022) << 2)) };
            set(dst, (pair >> ((at & 1) << 5)) & 0xffffff);
            dst = dst + 4;
            i = i + 1;
            at = at + 1;
        }
        j = j + 1;
    }
}
