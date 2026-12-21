//! First user process for the J713 RAM system. The only kernel interface here
//! is a sequence of register-only requests. The task has no device access.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]
#[path = "../lang.rs"]
pub mod lang;
#[rustc_builtin_macro]
macro_rules! asm {
    () => {};
}

// Use a fixed-width ABI. EL1 supplies the volume capacity and installed DRAM.
// Request the Markdown welcome page, then create the log and start the clock
// and display services. No user pointer crosses the exception boundary.
#[no_mangle]
pub extern "C" fn _start(capacity: u64, memory: u64) -> ! {
    if capacity == 32 << 20 && memory >= capacity {
        let bytes: u64;
        unsafe {
            asm!("svc #8",inout("x0") 1u64 => bytes, options(nostack));
        }
        if bytes > 0 && bytes <= 120 {
            let saved: u64;
            unsafe {
                asm!("svc #9", inout("x0") memory >> 30 => saved, options(nostack));
            }
            if saved == 1 {
                unsafe {
                    let services: u64;
                    asm!("svc #10", inout("x0") 3u64 => services, options(nostack));
                    if services == 2 {
                        // Only the built-in foreground application can be launched.
                        asm!("svc #11", in("x0") 4u64, options(nostack));
                    }
                }
            }
        }
    }
    unsafe {
        asm!("brk #0", options(noreturn, nostack));
    }
}
