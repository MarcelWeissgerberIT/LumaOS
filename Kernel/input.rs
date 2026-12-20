//! Virtio-Input auf dem ARM64-Board. Alle Geräte werden nur von CPU 0 abgefragt.
//! Je Gerät drei Seiten für eventq und eine Seite für 64 Empfangspuffer und
//! den Treiberzustand. Die Deskriptoren zeigen ausschließlich auf die Puffer.
//! Protokoll https://docs.oasis-open.org/virtio/virtio/v1.3/virtio-v1.3.html
use crate::memory::{byte, read, write};
use crate::virtio;

const COUNT: u64 = 0xc2800000;
const TURN: u64 = COUNT + 8;
const N: u64 = 64;
const DEVICES: u64 = 4;
const DATA: u64 = 0x3000;
const STATE: u64 = DATA + N * 8;
const DEVICE: u64 = 0;
const MODE: u64 = 8;
const MODIFIERS: u64 = 16;
const EXTRA: u64 = 24;
const X: u64 = 32;
const Y: u64 = 40;
const LEFT: u64 = 48;
const DIRTY: u64 = 56;
// Modi entsprechen den Ereignistypen EV_KEY, EV_REL und EV_ABS.
const KEYBOARD: u64 = 1;
const MOUSE: u64 = 2;
const TABLET: u64 = 3;

fn queue(index: u64) -> u64 {
    COUNT + 0x1000 + index * 0x4000
}

// Nur select und subsel schreiben. Größe prüfen, bevor das Bitfeld gelesen wird.
fn supports(base: u64, event: u64, code: u64) -> bool {
    unsafe {
        asm!("strh {0:w}, [{1}]", "dsb sy",
             in(reg)(0x11 | (event << 8)), in(reg)(base + 0x100), options(nostack));
        let offset = code >> 3;
        byte(base + 0x102) > offset && byte(base + 0x108 + offset) & (1u64 << (code & 7)) != 0
    }
}

fn identify(base: u64) -> u64 {
    if supports(base, 1, 0x110) {
        if supports(base, TABLET, 0) && supports(base, TABLET, 1) {
            return TABLET;
        }
        if supports(base, MOUSE, 0) && supports(base, MOUSE, 1) {
            return MOUSE;
        }
    }
    if supports(base, 1, 30) {
        KEYBOARD
    } else {
        0
    }
}

pub fn init() -> u64 {
    let mut count = 0u64;
    let mut start = 0u64;
    while count < DEVICES {
        let base = virtio::find(18, start);
        if base == 0 {
            break;
        }
        start = base + 0x200;
        let mode = identify(base);
        let q = queue(count);
        if mode == 0 || !virtio::init(base, q, N, 0) {
            continue;
        }
        unsafe {
            let at = q + STATE;
            write(at + DEVICE, base);
            write(at + MODE, mode);
            write(at + MODIFIERS, 0);
            write(at + EXTRA, 0);
            write(at + X, 16384);
            write(at + Y, 16384);
            write(at + LEFT, 0);
            write(at + DIRTY, 0);
        }
        let mut id = 0u64;
        while id < N {
            virtio::desc(q, id, q + DATA + id * 8, 8, 2, 0);
            virtio::submit(q, id, N);
            id = id + 1;
        }
        virtio::kick(base);
        count = count + 1;
    }
    unsafe {
        write(COUNT, count);
        write(TURN, 0);
    }
    count
}

fn symbol(shift: bool, plain: u8, upper: u8) -> u64 {
    if shift {
        upper as u64
    } else {
        plain as u64
    }
}

// Die beiden Umschalt- und Steuerungstasten bleiben unabhängig voneinander.
// Bit 4 steht für die Feststelltaste, Bit 5 für AltGr.
fn key(at: u64, code: u64, value: u64) -> u64 {
    if value > 2 {
        return 0;
    }
    let bits = unsafe { read(at + MODIFIERS) };
    let mask = match code {
        42 => 1,
        54 => 2,
        29 => 4,
        97 => 8,
        100 => 32,
        _ => 0u64,
    };
    if mask != 0 {
        unsafe {
            write(
                at + MODIFIERS,
                if value == 0 {
                    (bits | mask) - mask
                } else {
                    bits | mask
                },
            );
        }
        return 0;
    }
    if code == 58 && value == 1 {
        unsafe {
            write(
                at + MODIFIERS,
                if bits & 16 != 0 { bits - 16 } else { bits + 16 },
            );
        }
        return 0;
    }
    if value == 0 {
        return 0;
    }
    let shift = bits & 3 != 0;
    let caps = bits & 16 != 0;
    if bits & 32 != 0 {
        return match code {
            8 => b'{' as u64,
            9 => b'[' as u64,
            10 => b']' as u64,
            11 => b'}' as u64,
            12 => b'\\' as u64,
            16 => b'@' as u64,
            27 => b'~' as u64,
            86 => b'|' as u64,
            _ => 0,
        };
    }

    // Deutsche Belegung. Umlaute in der ASCII-Konsole als ae, oe, ue und ss.
    let letter = unsafe {
        match code {
            16..=25 => byte((b"qwertzuiop" as *const _ as u64) + (code - 16)),
            30..=38 => byte((b"asdfghjkl" as *const _ as u64) + (code - 30)),
            44..=50 => byte((b"yxcvbnm" as *const _ as u64) + (code - 44)),
            26 => b'u' as u64,
            39 => b'o' as u64,
            40 => b'a' as u64,
            _ => 0,
        }
    };
    if letter != 0 {
        // Nur die vom Desktop benutzte Steuerkombination durchreichen.
        // Strg+M soll z. B. kein unbeabsichtigtes Enter auslösen.
        if bits & 12 != 0 {
            return match letter {
                115 => 19, // Speichern
                108 => 12, // Adresszeile
                116 => 20, // Neuer Tab
                119 => 23, // Tab schließen
                102 => 6,  // Suchen
                _ => 0,
            };
        }
        if code == 26 || code == 39 || code == 40 {
            unsafe {
                write(
                    at + EXTRA,
                    if caps && !shift {
                        b'E' as u64
                    } else {
                        b'e' as u64
                    },
                );
            }
        }
        return if (shift && !caps) || (!shift && caps) {
            letter - 32
        } else {
            letter
        };
    }
    match code {
        1 => 27,
        2..=11 => {
            let row = if shift { b"!\"#$%&/()=" } else { b"1234567890" };
            unsafe { byte((row as *const _ as u64) + (code - 2)) }
        }
        12 => {
            if shift {
                b'?' as u64
            } else {
                unsafe {
                    write(at + EXTRA, b's' as u64);
                }
                b's' as u64
            }
        }
        13 => symbol(shift, b'\'', b'`'),
        14 => 8,
        15 => 9,
        27 => symbol(shift, b'+', b'*'),
        28 | 96 => 13,
        41 => b'^' as u64,
        43 => symbol(shift, b'#', b'\''),
        51 => symbol(shift, b',', b';'),
        52 => symbol(shift, b'.', b':'),
        53 => symbol(shift, b'-', b'_'),
        57 => {
            if bits & 12 != 0 {
                150
            } else {
                b' ' as u64
            }
        }
        59..=68 => code + 69,
        86 => symbol(shift, b'<', b'>'),
        87 | 88 => code + 51,
        103 => 141,
        105 => 140,
        106 => 142,
        108 => 143,
        111 => 127,
        _ => 0,
    }
}

// QEMU liefert Absolutwerte von 0 bis 32767. Relative Bewegungen sind
// vorzeichenbehaftete 32-Bit-Differenzen. Beide Achsen am Rand begrenzen.
fn relative(old: u64, delta: u64) -> u64 {
    if delta >= 0x80000000 {
        let step = (0x100000000u64 - delta) * 20;
        if step >= old {
            0
        } else {
            old - step
        }
    } else {
        let pos = old + delta * 20;
        if pos > 32767 {
            32767
        } else {
            pos
        }
    }
}

fn decode(at: u64, raw: u64) -> u64 {
    let event = raw & 65535;
    let code = (raw >> 16) & 65535;
    let value = raw >> 32;
    unsafe {
        let mode = read(at + MODE);
        if mode == KEYBOARD {
            return if event == 1 { key(at, code, value) } else { 0 };
        }
        if event == mode && code < 2 {
            let axis = at + if code == 0 { X } else { Y };
            if mode == MOUSE {
                write(axis, relative(read(axis), value));
            } else if value <= 32767 {
                write(axis, value);
            } else {
                return 0;
            }
            write(at + DIRTY, 1);
        } else if event == 1 && code == 0x110 && value <= 1 {
            write(at + LEFT, value);
            write(at + DIRTY, 1);
        } else if event == 0 && code == 0 && read(at + DIRTY) != 0 {
            // SYN_REPORT fasst X, Y und den momentanen Tastenzustand zusammen.
            write(at + DIRTY, 0);
            return (1u64 << 63) | (read(at + LEFT) << 32) | (read(at + Y) << 16) | read(at + X);
        }
    }
    0
}

fn next(q: u64) -> u64 {
    let at = q + STATE;
    let base = unsafe { read(at + DEVICE) };
    let extra = unsafe { read(at + EXTRA) };
    if extra != 0 {
        unsafe {
            write(at + EXTRA, 0);
        }
        return extra;
    }
    // Pro Aufruf maximal einen Ring verarbeiten. So bleiben die anderen
    // Geräte und die Anzeige auch bei dauerndem Datenverkehr erreichbar.
    let mut count = 0u64;
    let mut result = 0u64;
    while count < N && result == 0 {
        let item = virtio::pop(base, q, N);
        if item == 0 {
            break;
        }
        let id = (item & 0xffffffff) - 1;
        if id >= N {
            break;
        }
        if item >> 32 == 8 {
            result = decode(at, unsafe { read(q + DATA + id * 8) });
        }
        virtio::submit(q, id, N);
        count = count + 1;
    }
    if count > 0 {
        virtio::kick(base);
    }
    result
}

/// 0 bei Leerlauf, ASCII, F1–F12 (128–139), links/oben/rechts/unten (140–143).
/// Bit 63 markiert Zeigerdaten. Bit 32 ist die linke Taste, Y und X je 16 Bit.
pub fn poll() -> u64 {
    unsafe {
        let count = read(COUNT);
        let mut index = read(TURN);
        let mut left = count;
        while left > 0 {
            let result = next(queue(index));
            index = if index + 1 == count { 0 } else { index + 1 };
            if result != 0 {
                write(TURN, index);
                return result;
            }
            left = left - 1;
        }
    }
    0
}
