//! CPU-Renderer. Die Higgsfield-Textur enthält das Panorama und die App-Symbole.
//! Fenster und eigene Bitmap-Schrift werden erst im Gast zusammengesetzt.
#[path = "mark.rs"]
mod mark;
use crate::display::{ATLAS, HEIGHT, SCREEN, WIDTH};
use crate::memory::{byte, write};
const BACK: u64 = 0xc6800000;
const WALL: u64 = 0xc7000000;
pub const INK: u64 = 0x10232b;
pub const CARD: u64 = 0x162d36;
pub const LIT: u64 = 0x22414a;
pub const LINE: u64 = 0x36545b;
pub const WHITE: u64 = 0xf3f7f6;
pub const SOFT: u64 = 0xaac6c8;
pub const PEACH: u64 = 0xffac7b;
pub const MINT: u64 = 0x7de2bb;

#[inline(always)]
pub fn div(a: u64, b: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("udiv {}, {}, {}",out(reg)v,in(reg)a,in(reg)b,options(nostack));
    }
    v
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
fn copy(dst: u64, src: u64) {
    let mut i = 0u64;
    while i < WIDTH * HEIGHT * 4 {
        unsafe {
            asm!("ldp x9,x10,[{0}]","ldp x11,x12,[{0},#16]",
                 "stp x9,x10,[{1}]","stp x11,x12,[{1},#16]",
                 in(reg)(src+i),in(reg)(dst+i),out("x9") _,out("x10") _,out("x11") _,out("x12") _,options(nostack));
        }
        i = i + 32;
    }
}
pub fn wallpaper() {
    // Freier Landschaftsausschnitt aus dem Entwurf von 0.3.
    let mut y = 0u64;
    while y < HEIGHT {
        let row = ATLAS + (132 + ((y * 343) >> 8)) * 2720 * 4;
        let mut x = 0u64;
        while x < WIDTH {
            let v = rgb(row + (198 + ((x * 343) >> 8)) * 4);
            set(WALL + pix(x, y), v);
            x = x + 1;
        }
        y = y + 1;
    }
}
pub fn begin() {
    copy(BACK, WALL);
}
pub fn present() {
    copy(SCREEN, BACK);
    unsafe {
        asm!("dsb sy", options(nostack));
    }
}
pub fn pointer(x: u64, y: u64, show: bool) {
    let mut j = 0u64;
    while j < 21 && y + j < HEIGHT {
        let mut i = 0u64;
        while i < 16 && x + i < WIDTH {
            let at = pix(x + i, y + j);
            let arrow = i * 4 <= j * 3 && j <= 15 && i + j <= 23;
            let stem = j >= 10 && i * 2 + 4 >= j && i * 2 <= j + 4;
            if !show {
                set(SCREEN + at, rgb(BACK + at));
            } else if arrow || stem {
                let edge = if arrow {
                    i == 0 || i * 4 + 4 > j * 3 || j == 15 || i + j == 23
                } else {
                    i * 2 + 3 < j || i * 2 > j + 3 || j == 20
                };
                set(SCREEN + at, if edge { INK } else { WHITE });
            }
            i = i + 1;
        }
        j = j + 1;
    }
}
pub fn rect(x: u64, y: u64, w: u64, h: u64, c: u64) {
    if x >= WIDTH || y >= HEIGHT {
        return;
    }
    let end = if x + w > WIDTH { WIDTH } else { x + w };
    let mut j = y;
    while j < y + h && j < HEIGHT {
        let mut at = BACK + pix(x, j);
        let stop = BACK + pix(end, j);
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
        let d = r - k - 1;
        let mut cut = 0u64;
        while (r - cut) * (r - cut) + d * d > r * r {
            cut = cut + 1;
        }
        rect(x + cut, y + k, w - 2 * cut, 1, c);
        rect(x + cut, y + h - k - 1, w - 2 * cut, 1, c);
        k = k + 1;
    }
    rect(x, y + r, w, h - 2 * r, c);
}
// Deckung der weißen Marke auf dem bereits gezeichneten Hintergrund.
// Der Gast benötigt dafür weder das SVG noch einen Vektor-Rasterizer.
pub fn brand(x: u64, y: u64) {
    if x > WIDTH - 24 || y > HEIGHT - 24 {
        return;
    }
    let mut j = 0u64;
    while j < 24 {
        let mut i = 0u64;
        while i < 24 {
            let alpha = mark::alpha(i, j);
            if alpha > 0 {
                let at = BACK + pix(x + i, y + j);
                let bg = rgb(at);
                let mut color = 0u64;
                let mut shift = 0u64;
                while shift < 24 {
                    let c = (bg >> shift) & 255;
                    color = color | ((c + div((255 - c) * alpha + 127, 255)) << shift);
                    shift = shift + 8;
                }
                set(at, color);
            }
            i = i + 1;
        }
        j = j + 1;
    }
}
// Freigestellte Helligkeitsmaske aus den Symbolen des Higgsfield-Entwurfs.
pub fn symbol(x: u64, y: u64, id: u64) {
    let cy = match id {
        1 => 876u64,
        2 => 954,
        3 => 801,
        4 => 651,
        _ => 575,
    };
    let mut j = 0u64;
    while j < 24 {
        let mut i = 0u64;
        while i < 24 {
            let at = ATLAS + ((cy - 24 + 2 * j) * 2720 + 47 + 2 * i) * 4;
            let level = ((rgb(at) & 255)
                + (rgb(at + 4) & 255)
                + (rgb(at + 10880) & 255)
                + (rgb(at + 10884) & 255))
                >> 2;
            if level > 119 {
                set(BACK + pix(x + i, y + j), level * 0x010101);
            }
            i = i + 1;
        }
        j = j + 1;
    }
}
use crate::font::glyph;
pub fn letter(x: u64, y: u64, c: u64, color: u64, s: u64) {
    let bits = glyph(c);
    let mut j = 0u64;
    while j < 7 {
        let mut i = 0u64;
        while i < 5 {
            if (bits >> ((6 - j) * 8 + 4 - i)) & 1 != 0 {
                rect(x + s * i, y + s * j, s, s, color);
            }
            i = i + 1;
        }
        j = j + 1;
    }
}
pub fn text(x: u64, y: u64, p: u64, color: u64, s: u64) {
    let mut i = 0u64;
    while i < 80 {
        let c = unsafe { byte(p + i) };
        if c == 0 {
            break;
        }
        letter(x + i * 6 * s, y, c, color, s);
        i = i + 1;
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
    ($x:expr,$y:expr,$color:expr,$msg:literal) => {
        crate::paint::text($x, $y, $msg as *const _ as u64, $color, 2)
    };
}
