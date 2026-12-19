//! CPU-Renderer. Die Higgsfield-Textur enthält das Panorama und die App-Symbole.
//! Fenster und eigene Bitmap-Schrift werden erst im Gast zusammengesetzt.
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
// Eigene 5x7-Schrift. Pro Zeile ein Byte, die fünf niederwertigen Bits leuchten.
fn glyph(c: u64) -> u64 {
    match c {
        65 => 0x0e11111f111111u64,
        66 => 0x1e11111e11111e,
        67 => 0x0f10101010100f,
        68 => 0x1e11111111111e,
        69 => 0x1f10101e10101f,
        70 => 0x1f10101e101010,
        71 => 0x0f10101711110f,
        72 => 0x1111111f111111,
        73 => 0x0e04040404040e,
        74 => 0x0702020202120c,
        75 => 0x11121418141211,
        76 => 0x1010101010101f,
        77 => 0x111b1515111111,
        78 => 0x11191515131111,
        79 => 0x0e11111111110e,
        80 => 0x1e11111e101010,
        81 => 0x0e11111115120d,
        82 => 0x1e11111e141211,
        83 => 0x0f10100e01011e,
        84 => 0x1f040404040404,
        85 => 0x1111111111110e,
        86 => 0x11111111110a04,
        87 => 0x1111111515150a,
        88 => 0x11110a040a1111,
        89 => 0x11110a04040404,
        90 => 0x1f01020408101f,
        97 => 0x00000e010f110f,
        98 => 0x10101e1111111e,
        99 => 0x00000f1010100f,
        100 => 0x01010f1111110f,
        101 => 0x00000e111f100e,
        102 => 0x0609081e080808,
        103 => 0x00000f110f010e,
        104 => 0x10101e11111111,
        105 => 0x04000c0404040e,
        106 => 0x0200060202120c,
        107 => 0x10101214181412,
        108 => 0x0c04040404040e,
        109 => 0x00001a15151515,
        110 => 0x00001e11111111,
        111 => 0x00000e1111110e,
        112 => 0x00001e111e1010,
        113 => 0x00000f110f0101,
        114 => 0x00001619101010,
        115 => 0x00000f100e011e,
        116 => 0x08081e08080906,
        117 => 0x0000111111130d,
        118 => 0x00001111110a04,
        119 => 0x0000111115150a,
        120 => 0x0000110a040a11,
        121 => 0x000011110f010e,
        122 => 0x00001f0204081f,
        48 => 0x0e11131519110e,
        49 => 0x040c040404040e,
        50 => 0x0e11010204081f,
        51 => 0x1e01010e01011e,
        52 => 0x02060a121f0202,
        53 => 0x1f10101e01011e,
        54 => 0x0e10101e11110e,
        55 => 0x1f010204080808,
        56 => 0x0e11110e11110e,
        57 => 0x0e11110f01010e,
        32 => 0,
        33 => 0x04040404040004,
        34 => 0x0a0a0000000000,
        35 => 0x0a0a1f0a1f0a0a,
        36 => 0x040f140e051e04,
        37 => 0x19190204081313,
        38 => 0x0c12140815120d,
        39 => 0x04040000000000,
        40 => 0x02040808080402,
        41 => 0x08040202020408,
        42 => 0x000a041f040a00,
        43 => 0x0004041f040400,
        44 => 0x00000000000408,
        45 => 0x0000001f000000,
        46 => 0x00000000000c0c,
        47 => 0x01010204081010,
        58 => 0x000c0c000c0c00,
        59 => 0x000c0c000c0408,
        60 => 0x01020408040201,
        61 => 0x00001f001f0000,
        62 => 0x10080402040810,
        63 => 0x0e110102040004,
        64 => 0x0e11171517100e,
        91 => 0x0e08080808080e,
        92 => 0x10100804020101,
        93 => 0x0e02020202020e,
        94 => 0x040a1100000000,
        95 => 0x0000000000001f,
        96 => 0x08040000000000,
        123 => 0x02040408040402,
        124 => 0x04040404040404,
        125 => 0x08040402040408,
        126 => 0x00000916000000,
        _ => 0x1f11151511111f,
    }
}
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
