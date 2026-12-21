//! Sum decimal arguments from argv. Check for overflow before multiplying by ten
//! and before adding each operand.
#![feature(no_core, lang_items, auto_traits)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../../../lang.rs"]
pub mod lang;
#[path = "../../locale.rs"]
mod locale;
#[path = "../../../build/text/summe.inc"]
pub mod text;
use crate::text::summe;
use locale::language_id;

extern "C" {
    fn div10(n: u64) -> u64;
    fn write_all(fd: u64, buf: u64, len: u64) -> u64;
}

const MAX: u64 = 18446744073709551615;
const INVALID: u64 = 2;
const OVERFLOW: u64 = 3;

fn byte(p: u64) -> u64 {
    unsafe { *(p as *const u8) as u64 }
}

fn error(code: u64) -> u64 {
    let msg = if code == INVALID {
        summe::INVALID_ARGUMENT.addr()
    } else {
        summe::OVERFLOW.addr()
    };
    let mut n = 0u64;
    while byte(msg + n) != 0 {
        n = n + 1;
    }
    let status = unsafe { write_all(2, msg, n) };
    if status == 0 {
        code
    } else {
        status
    }
}

// start.S provides argc, the Linux pointer vector and 32 output bytes. Even
// u64::MAX fits in 20 decimal digits followed by LF.
#[no_mangle]
pub extern "C" fn summe(argc: u64, argv: u64, buf: u64) -> u64 {
    locale::init(argv + (argc + 1) * 8);
    if argc < 2 {
        return error(INVALID);
    }
    let mut total = 0u64;
    let mut i = 1u64;
    while i < argc {
        let mut p = unsafe { *((argv + 8 * i) as *const u64) };
        if byte(p) == 0 {
            return error(INVALID);
        }
        let mut value = 0u64;
        while byte(p) != 0 {
            let c = byte(p);
            if c < 48 || c > 57 {
                return error(INVALID);
            }
            let digit = c - 48;
            if value > 1844674407370955161 || (value == 1844674407370955161 && digit > 5) {
                return error(OVERFLOW);
            }
            value = value * 10 + digit;
            p = p + 1;
        }
        if total > MAX - value {
            return error(OVERFLOW);
        }
        total = total + value;
        i = i + 1;
    }
    let mut p = buf + 20;
    unsafe {
        *(p as *mut u8) = 10;
    }
    loop {
        let q = unsafe { div10(total) };
        p = p - 1;
        unsafe {
            *(p as *mut u8) = (48 + (total - q * 10)) as u8;
        }
        total = q;
        if total == 0 {
            break;
        }
    }
    unsafe { write_all(1, p, buf + 21 - p) }
}
