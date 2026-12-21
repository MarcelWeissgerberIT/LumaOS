//! Host test for the original parser. A single test thread calls check_elf
//! synchronously. An empty test buffer must never be dereferenced.
#![feature(no_core, lang_items, auto_traits)]
#![allow(internal_features)]
#![no_core]
#![no_main]
mod elf;
#[path = "../lang.rs"]
pub mod lang;

// no_core requires this language item for static test data. The test adapter
// stores only integers and booleans.
#[lang = "drop_in_place"]
unsafe fn drop_in_place<T: ?lang::Sized>(_: *mut T) {}

mod memory {
    static mut BASE: u64 = 0;
    static mut LEN: u64 = 0;
    static mut INVALID: bool = false;

    pub unsafe fn byte(addr: u64) -> u64 {
        if addr < BASE || addr - BASE >= LEN {
            INVALID = true;
            return 0;
        }
        *(addr as *const u8) as u64
    }

    /// Overflow test cases have no readable input data.
    #[no_mangle]
    pub unsafe extern "C" fn check_elf(src: u64, n: u64, available: u64) -> u64 {
        BASE = src;
        LEN = available;
        INVALID = false;
        let result = super::elf::check(src, n);
        if INVALID {
            255
        } else {
            result
        }
    }
}
