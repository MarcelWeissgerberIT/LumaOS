//! ELF programs receive a two-letter preference through envp. The environment
//! comes from the kernel, never from the machine running the emulator.
extern "C" {
    static mut __luma_de: u8;
}

pub fn german() -> bool {
    unsafe { __luma_de as u64 == 1 }
}

// Called once at process entry, before executing any application code.
pub fn init(mut envp: u64) {
    let name = b"LUMA_LANG=de\0" as *const _ as u64;
    loop {
        let p = unsafe { *(envp as *const u64) };
        if p == 0 {
            return;
        }
        let mut i = 0u64;
        while i < 13 && super::byte(p + i) == super::byte(name + i) {
            i = i + 1;
        }
        if i == 13 {
            unsafe {
                __luma_de = 1;
            }
            return;
        }
        envp = envp + 8;
    }
}
