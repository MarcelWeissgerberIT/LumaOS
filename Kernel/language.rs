//! Ein neuer EL0-Adressraum für jede Tokenfolge. Die Laufzeit erhält weder
//! Adressen der anfragenden App noch deren übrigen Zustand.
use crate::app_abi::LM;
use crate::memory::{byte, put, write, Frames, SYSTEM};
use crate::program::Program;
pub fn generate(frames: &mut Frames, kernel: u64, input: u64, n: u64, out: u64) -> u64 {
    if n == 0 || n > 128 {
        return 0;
    }
    let mut i = 0u64;
    while i < n {
        let c = unsafe { byte(input + i) };
        if c < 32 || c > 126 {
            return 0;
        }
        i = i + 1;
    }
    let before = frames.free;
    let mut process = Program::create(frames, kernel, LM);
    let at = process.page(0);
    if at == 0 {
        return 0;
    }
    unsafe {
        write(at, n);
        i = 0;
        while i < n {
            put(at + 8 + i, byte(input + i));
            i = i + 1;
        }
    }
    let mut bytes = process.run();
    if bytes > 256 {
        bytes = 0;
    }
    i = 0;
    while i < bytes {
        let c = unsafe { byte(at + 136 + i) };
        if (c < 32 || c > 126) && c != 10 {
            bytes = 0;
            break;
        }
        i = i + 1;
    }
    i = 0;
    while i < bytes {
        unsafe {
            put(out + i, byte(at + 136 + i));
        }
        i = i + 1;
    }
    process.destroy(frames);
    crate::ensure(frames.free == before, 0xa45);
    bytes
}
pub fn console(frames: &mut Frames, kernel: u64) {
    let buf = frames.need(SYSTEM);
    let mut len = 0u64;
    let mut bad = false;
    say!(b"Luma LM > \0");
    loop {
        let c = unsafe { crate::uart_get() };
        if c == 10 || c == 13 {
            break;
        }
        if c == 8 || c == 127 {
            if len > 0 {
                len = len - 1;
                say!(b"\x08 \x08\0");
            }
        } else if c >= 32 && c < 127 && len < 128 {
            unsafe {
                put(buf + len, c);
                crate::uart_byte(c);
            }
            len = len + 1;
        } else {
            bad = true;
        }
    }
    crate::newline();
    let count = if bad {
        0u64
    } else {
        generate(frames, kernel, buf, len, buf + 256)
    };
    if count == 0 {
        say!(b"LM EMPTY\0");
    } else {
        say!(b"LM TEXT \0");
        let mut i = 0u64;
        while i < count {
            unsafe {
                crate::uart_byte(byte(buf + 256 + i));
            }
            i = i + 1;
        }
    }
    crate::newline();
    frames.put(SYSTEM, buf);
}
