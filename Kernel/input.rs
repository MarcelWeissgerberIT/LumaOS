//! Virtio input on ARM64. Only CPU 0 polls the devices.
//! Each device uses three pages for eventq and one for 64 receive buffers
//! and driver state. Descriptors point only to the buffers.
//! Protocol https://docs.oasis-open.org/virtio/virtio/v1.3/virtio-v1.3.html
use crate::memory::{byte, read, write};
use crate::virtio;

const COUNT: u64 = 0xc2800000;
const TURN: u64 = COUNT + 8;
const LOGIN: u64 = COUNT + 16;
const POSITION: u64 = COUNT + 24;

// Keep only the last committed physical coordinates across modal views.
// Bit 63 distinguishes an event at the origin from an untouched device.
pub fn position() -> u64 {
    unsafe { read(POSITION) }
}

// Preserve Unicode in credential fields. Apps still receive their existing
// console transliterations. The mode cannot be set by an EL0 app.
pub fn login(enabled: bool) {
    unsafe {
        write(LOGIN, enabled as u64);
    }
}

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
const WHEEL: u64 = 64;
// Modes correspond to EV_KEY, EV_REL and EV_ABS event types.
const KEYBOARD: u64 = 1;
const MOUSE: u64 = 2;
const TABLET: u64 = 3;

fn queue(index: u64) -> u64 {
    COUNT + 0x1000 + index * 0x4000
}

// Write only select and subsel. Check the size before reading the bit field.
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
            write(at + WHEEL, 0);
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
        write(LOGIN, 0);
        write(POSITION, 0);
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

// Track left and right Shift and Ctrl independently.
// Bit 4 indicates Caps Lock and bit 5 indicates AltGr.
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
        56 => 64,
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
    let secure = unsafe { read(LOGIN) == 1 };
    if secure && bits & 96 != 0 && code == 38 {
        return b'@' as u64; // German Mac Option+L
    }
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

    if secure && bits & 12 == 0 {
        // Mark Latin-1 codepoints to keep them distinct from internal
        // shortcut values. The login form serializes them as UTF-8.
        if code == 12 && !shift {
            return 256 + 223;
        }
        let lower = match code {
            26 => 252u64,
            39 => 246,
            40 => 228,
            _ => 0,
        };
        if lower != 0 {
            return if (caps && !shift) || (!caps && shift) {
                256 + lower - 32
            } else {
                256 + lower
            };
        }
    }

    // German layout. The ASCII console represents special letters as ae, oe, ue and ss.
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
        // Pass only the control combinations used by the desktop.
        // For example, Ctrl+M must never trigger Enter by accident.
        if bits & 12 != 0 {
            return match letter {
                101 => 5,  // Luma Code
                115 => 19, // Save
                108 if shift && crate::desktop::login::active() => crate::desktop::login::LOCK,
                108 => 12,           // Address bar
                116 => 20,           // New tab
                119 => 23,           // Close tab
                102 => 6,            // Find
                107 => 11,           // Clear Zunder session cookies
                112 if shift => 152, // Passkey manager (handled by EL1)
                112 => 16,           // Luma Pulse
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
        15 if shift && !secure => 151, // Reverse Tab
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

// QEMU reports absolute positions from 0 to 32767 and relative motion
// as signed 32-bit deltas. Clamp both axes to the screen boundaries.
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
        } else if event == 2 && code == 8 && value != 0 {
            // Both VirtIO tablets and mice use signed EV_REL / REL_WHEEL.
            // Ignore REL_WHEEL_HI_RES to avoid counting the same detent twice.
            let down = value >> 31;
            let n = if down != 0 {
                (1u64 << 32) - value
            } else {
                value
            };
            let ticks = if n > 4 { 4 } else { n };
            write(at + WHEEL, ((1 + down) << 33) | (ticks << 35));
        } else if event == 0 && code == 0 {
            // Commit the final coordinates at SYN_REPORT. Never synthesize
            // a button transition for wheel input, or scroll while dragging.
            let pos = (1u64 << 63) | (read(at + Y) << 16) | read(at + X);
            let held = read(at + LEFT);
            let wheel = read(at + WHEEL);
            write(at + WHEEL, 0);
            if read(at + DIRTY) != 0 {
                write(at + DIRTY, 0);
                if wheel != 0 && held == 0 {
                    write(at + EXTRA, pos | wheel);
                }
                return pos | (held << 32);
            }
            if wheel != 0 && held == 0 {
                return pos | wheel;
            }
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
    // Process at most one ring per call so the display and other devices
    // stay responsive even under continuous traffic.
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
            let slot = q + DATA + id * 8;
            let raw = unsafe { read(slot) };
            unsafe {
                write(slot, 0);
            }
            result = decode(at, raw);
        }
        virtio::submit(q, id, N);
        count = count + 1;
    }
    if count > 0 {
        virtio::kick(base);
    }
    result
}

/// 0 when idle, ASCII, F1–F12 (128–139), left/up/right/down (140–143).
/// Bit 63 indicates pointer data. Bit 32 holds the left button, Y and X use 16 bits each.
pub fn poll() -> u64 {
    // Existing dialogs and account prompts must not interpret a wheel
    // impulse as a release, a key or a reason to extend a timeout.
    let mut n = 0u64;
    while n < N {
        let e = poll_ui();
        if wheel(e) == 0 {
            return e;
        }
        n = n + 1;
    }
    0
}

/// Only wheel-aware views opt in. 1 = up, 2 = down. Bits 35..37 hold 1..4 ticks.
pub fn wheel(e: u64) -> u64 {
    (e >> 33) & 3
}

pub fn ticks(e: u64) -> u64 {
    (e >> 35) & 7
}

pub fn poll_ui() -> u64 {
    unsafe {
        let count = read(COUNT);
        let mut index = read(TURN);
        let mut left = count;
        while left > 0 {
            let result = next(queue(index));
            index = if index + 1 == count { 0 } else { index + 1 };
            if result != 0 {
                write(TURN, index);
                if result >> 63 != 0 {
                    write(POSITION, result & 0x8000_0000_ffff_ffff);
                }
                return result;
            }
            left = left - 1;
        }
    }
    0
}
