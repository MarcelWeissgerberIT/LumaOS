//! Optional exchange at boot only. The guest receives a fixed buffer
//! and a LumaFS path. Host paths stay inaccessible.
use crate::{
    agent, lumafs as fs,
    memory::{put, read, write},
};
const VAULT: u64 = 0xc300c000;
const REQUEST: u64 = 0xc300e000;
const BUF: u64 = 0xe0000000;
const MAX: u64 = 120 * 1024 * 1024;
pub fn unlock() {
    // The launcher passes a 32-byte salt or key and session randomness through
    // an anonymous pipe, keeping them out of output and command arguments.
    if (unsafe { read(VAULT + 72) }) == 1 {
        crate::ensure((unsafe { read(VAULT) }) == 0x4c554d4156303601, 0xc10);
        if crate::desktop::login::active() {
            // Different handshake so older host tools can never mistake
            // the public salt for a volume encryption key.
            say!(b"SALT READY\r\n\0");
        } else {
            say!(b"KEY READY\r\n\0");
        }
        let mut i = 0u64;
        while i < 48 {
            unsafe {
                put(VAULT + 8 + i, crate::uart_get());
            }
            i = i + 1;
        }
        if crate::desktop::login::terminal_setup() {
            crate::desktop::login::terminal_name();
        }
    }
}
pub fn boot() {
    if (unsafe { read(VAULT + 72) }) == 1 {
        let mut i = 0u64;
        while i < 48 {
            unsafe {
                write(VAULT + 8 + i, 0);
            }
            i = i + 8;
        }
        if !fs::encrypted() || !fs::persistent() {
            if crate::desktop::login::active() {
                crate::desktop::login::failed();
            }
            say!(b"UNLOCK DENIED\r\n\0");
            unsafe {
                crate::park();
            }
        }
        say!(b"UNLOCK PASS\r\n\0");
    }
    let action = unsafe { read(REQUEST) };
    if action == 0 {
        return;
    }
    let n = unsafe { read(REQUEST + 8) };
    let len = unsafe { read(REQUEST + 16) };
    if n > 0
        && n <= 128
        && len <= if action == 3 { 384 << 20 } else { MAX }
        && fs::encrypted()
        && fs::persistent()
        && (unsafe { read(VAULT + 56) }) == 0
    {
        if action == 3 {
            crate::linux::install(REQUEST + 24, n, len);
            unsafe { crate::park() }
        }
        if action == 4 && crate::project::import(REQUEST + 24, n, BUF, len) != 0 {
            say!(b"TRANSFER IN \0");
            crate::hex(len);
            crate::newline();
            unsafe { crate::park() }
        }
        let path = agent::resolve(REQUEST + 24, n, REQUEST + 256);
        if action == 1
            && path.len != 0
            && path.id == 0
            && fs::import_file(path.folder, path.name, path.len, BUF, len) != 0
        {
            say!(b"TRANSFER IN \0");
            crate::hex(len);
            crate::newline();
            unsafe {
                crate::park();
            }
        }
        if action == 2 && path.id != 0 && !fs::is_dir(path.id) {
            let size = fs::size(path.id);
            if size <= crate::vault::max_file() {
                let mut pos = 0u64;
                while pos < size {
                    let amount = if size - pos > 65536 {
                        65536u64
                    } else {
                        size - pos
                    };
                    if fs::read_at(path.id, BUF + pos, amount, pos) != amount {
                        break;
                    }
                    pos = pos + amount;
                }
                if pos == size {
                    say!(b"TRANSFER OUT \0");
                    crate::hex(size);
                    crate::newline();
                    unsafe {
                        crate::park();
                    }
                }
            }
        }
    }
    say!(b"TRANSFER DENIED\r\n\0");
    unsafe {
        crate::park();
    }
}
