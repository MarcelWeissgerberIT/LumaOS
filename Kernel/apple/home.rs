//! The first foreground application on J713. The kernel chooses the files
//! and checks every display operation. No pointers or drivers at EL0.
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

// Request the welcome page with the installed RAM and LumaFS capacity.
// Each subsequent resume delivers an uptime label from the display service.
// Return it to the compositor with a monotonically increasing frame number.
#[no_mangle]
pub extern "C" fn _start(memory: u64, capacity: u64) -> ! {
    if memory >= capacity && capacity == 32 << 20 {
        let mut frame = 0u64;
        let mut label = ((memory >> 30) << 32) | (capacity >> 20);
        unsafe {
            asm!("svc #12", inout("x0") label, out("x1") _, options(nostack));
        }
        loop {
            let mut i = 0u64;
            while i < 8 {
                let c = (label >> (8 * i)) & 255;
                let invalid = if i == 2 || i == 5 {
                    c != 58
                } else {
                    c < 48 || c > 57
                };
                if invalid {
                    unsafe {
                        asm!("brk #0", options(noreturn, nostack));
                    }
                }
                i = i + 1;
            }
            frame = frame + 1;
            unsafe {
                asm!("svc #13", inout("x0") label, inout("x1") frame => _, options(nostack));
            }
        }
    }
    unsafe {
        asm!("brk #0", options(noreturn, nostack));
    }
}
