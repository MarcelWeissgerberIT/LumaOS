//! ELF programs receive a two-letter preference through envp. The environment
//! comes from the kernel, never from the machine running the emulator.
extern "C" {
    static mut __luma_language: u8;
}

pub fn language_id() -> u64 {
    unsafe { __luma_language as u64 }
}

// Called once at process entry, before executing any application code.
pub fn init(mut envp: u64) {
    let name = b"LUMA_LANG=\0" as *const _ as u64;
    loop {
        let p = unsafe { *(envp as *const u64) };
        if p == 0 {
            return;
        }
        let mut i = 0u64;
        while i < 10 && super::byte(p + i) == super::byte(name + i) {
            i = i + 1;
        }
        if i == 10
            && super::byte(p + 10) != 0
            && super::byte(p + 11) != 0
            && super::byte(p + 12) == 0
        {
            let code = super::byte(p + 10) | (super::byte(p + 11) << 8);
            let mut id = 0u64;
            while id < crate::text::COUNT {
                if crate::text::code(id) == code {
                    unsafe {
                        __luma_language = id as u8;
                    }
                    return;
                }
                id = id + 1;
            }
        }
        envp = envp + 8;
    }
}
