//! LumaOS 0.10.13. A freestanding preemptive ARMv8-A kernel for four cores.
#![feature(no_core, lang_items, auto_traits, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![no_main]

pub mod lang;
#[path = "build/text/kernel.inc"]
pub mod text;
pub mod unifont;
pub mod utf8;
use crate::text::console;

// Use the assembler syntax built into rustc.
#[rustc_builtin_macro]
macro_rules! asm {
    () => {};
}

extern "C" {
    fn uart_puts(message: *const u8);
    fn uart_byte(value: u64);
    fn uart_get() -> u64;
    fn park() -> !;
}
macro_rules! say {
    ($message:expr) => {{
        // Static, NUL-terminated literal or catalog entry.
        unsafe { crate::uart_puts($message as *const _ as *const u8) }
    }};
}
// Reserved boot configuration word, set by the launcher and writable
// only by EL1. A raw boot and unknown values both select English.
const LANGUAGE_WORD: u64 = 0xc300d048;

fn language_id() -> u64 {
    let id = unsafe { memory::read(LANGUAGE_WORD) };
    if id < text::COUNT {
        id
    } else {
        0
    }
}

fn set_language(id: u64) {
    if id < text::COUNT {
        unsafe {
            memory::write(LANGUAGE_WORD, id);
            // The optional launcher listens for preferences on this boot only.
            let cookie = memory::read(LANGUAGE_WORD + 8);
            if cookie != 0 {
                uart_byte(30);
                hex(cookie);
                uart_byte(48 + id);
                uart_byte(31);
            }
        }
    }
}

fn hex(value: u64) {
    say!(b"0x\0");
    let mut width = 60u64;
    while width > 0 && (value >> width) == 0 {
        width = width - 4;
    }
    loop {
        let d = (value >> width) & 15;
        unsafe {
            uart_byte(if d < 10 { d + 48 } else { d + 87 });
        }
        if width == 0 {
            break;
        }
        width = width - 4;
    }
}
// Render one complete character from untrusted app output, never a control sequence.
fn uart_character(p: u64, n: u64, replacement: u64) -> u64 {
    let ch = utf8::decode(p, n);
    unsafe {
        if !utf8::printable(ch.code) {
            uart_byte(replacement);
        } else if ch.len == 1 {
            uart_byte(ch.code);
        } else {
            let mut i = 0u64;
            while i < ch.len {
                uart_byte(memory::byte(p + i));
                i = i + 1;
            }
        }
    }
    ch.len
}
fn newline() {
    say!(b"\r\n\0");
}
fn fail(code: u64) -> ! {
    say!(b"FAIL code=\0");
    hex(code);
    newline();
    unsafe { park() }
}
fn ensure(ok: bool, code: u64) {
    if !ok {
        fail(code);
    }
}

#[no_mangle]
pub extern "C" fn fatal_exception(esr: u64, far: u64, pc: u64, vector: u64) -> ! {
    say!(b"FATAL EL1 vector=\0");
    hex(vector);
    say!(b" esr=\0");
    hex(esr);
    say!(b" far=\0");
    hex(far);
    say!(b" pc=\0");
    hex(pc);
    newline();
    unsafe { park() }
}

mod agent;
mod app_abi;
mod browser;
mod crypto;
mod display;
mod input;
mod language;
mod linux;
mod net;
mod program;
pub mod script_abi;
mod storage;
mod transfer;
mod vault;
use self::vault::lumadb;
mod virtio;
mod wifi;
#[macro_use]
mod paint;
mod account_kdf;
mod desktop;
mod git_bundle;
mod project;
mod rust_compiler;
mod exfat;
mod ipc;
mod lumafs;
mod memory;
mod mmu;
mod model;
mod model_disk;
mod phys;
mod pulse;
mod pulse_accel;
mod pulse_ai;
mod pulse_cpu;
mod pulse_dtb;
mod pulse_history;
mod pulse_io;
mod pulse_opt;
mod pulse_ram;
mod pulse_resources;
mod pulse_watch;
mod smp;
mod tasks;

#[no_mangle]
pub extern "C" fn kernel_main() -> ! {
    if unsafe { memory::read(0xc300d070) } == 3 {
        say!(b"LumaOS 0.10.13 | AArch64 EL1 | virt GICv3 | 4 CPUs\r\n\0");
    } else {
        say!(b"LumaOS 0.10.13 | AArch64 EL1 | virt GICv2 | 4 CPUs\r\n\0");
    }
    let dtb = pulse_dtb::capacity();
    let mut frames = memory::Frames::init();
    let kernel = mmu::init(&mut frames);
    let ram = if dtb != 0 {
        say!(b"RAM DTB bytes=\0");
        dtb
    } else {
        say!(b"RAM boot bytes=\0");
        pulse_dtb::boot_capacity()
    };
    hex(ram);
    newline();
    pulse_io::init();
    crypto::test(&mut frames);
    let gui = display::init(&mut frames);
    pulse_ram::init(ram, gui);
    smp::init(kernel);
    ensure(
        desktop::login::valid_boot(gui, vault::mode() && unsafe { memory::read(0xc300c048) } == 1),
        0xc22,
    );
    net::start_clock();
    browser::init();
    transfer::unlock();
    lumafs::init();
    transfer::boot();
    net::init();
    wifi::init();
    frames.test(kernel, tasks::pressure);
    tasks::test(&mut frames, kernel);
    smp::test(&mut frames, kernel);
    tasks::weights(&mut frames, kernel);
    tasks::infer_test(&mut frames, kernel);
    program::test(&mut frames, kernel);
    language::test(&mut frames, kernel);
    pulse::init();
    frames.peak_used();
    linux::batch(&mut frames, kernel);
    agent::start_fly(&mut frames, kernel);
    if gui {
        desktop::run(&mut frames, kernel);
    }
    monitor(&mut frames, kernel)
}

// The manual page probe from 0.1 now uses a real frame from the pool.
fn monitor(frames: &mut memory::Frames, kernel: u64) -> ! {
    let mut pa = 0u64;
    let mut owner = 0u64;
    help();
    loop {
        let c = agent::wait_key(frames, kernel);
        if c >= 65 && c <= 90 {
            let mut id = 0u64;
            while id < text::COUNT && text::key(id) != c + 32 {
                id = id + 1;
            }
            if id < text::COUNT {
                set_language(id);
                say!(b"LANG \0");
                language_code(id);
                newline();
                continue;
            }
        }
        match c {
            104 => help(),
            65 => linux::console(frames, kernel),
            110 => language::stats(),
            102 => browser::console(frames, kernel),
            48 => wifi::disconnect(),
            107 => lumafs::probe_vault(),
            111 => agent::console(frames, kernel),
            122 => lumafs::probe_files(),
            101 => language::console(frames, kernel),
            112 => lumafs::probe_note(),
            103 => tasks::infer_test(frames, kernel),
            99 => classify(frames, kernel),
            108 => tasks::live(frames, kernel),
            105 => {
                say!(b"FREE FRAMES=\0");
                hex(frames.free);
                newline();
            }
            114 => tasks::test(frames, kernel),
            106 => smp::live(frames, kernel),
            100 => lumafs::test(),
            118 => tasks::weights(frames, kernel),
            117 => smp::test(frames, kernel),
            116 => tasks::capacity(frames, kernel),
            109 => frames.test(kernel, tasks::pressure),
            115 => {
                match owner {
                    0 => say!(b"FREE \0"),
                    97 => say!(b"A \0"),
                    _ => say!(b"B \0"),
                };
                if pa == 0 || memory::zero(pa) {
                    say!(b"ZERO\r\n\0");
                } else {
                    say!(b"DATA\r\n\0");
                }
            }
            97 | 98 => {
                let allowed = pa == 0;
                if allowed {
                    pa = frames.need(c);
                    owner = c;
                }
                result(allowed);
            }
            119 => {
                if owner == 97 {
                    memory::paint(pa);
                }
                result(owner == 97);
            }
            120 | 121 => {
                let ok = frames.release(c - 23, pa);
                if ok {
                    pa = 0;
                    owner = 0;
                }
                result(ok);
            }
            113 => {
                say!(b"PARKED\r\n\0");
                unsafe { park() }
            }
            10 | 13 => {}
            _ => say!(b"UNKNOWN\r\n\0"),
        }
    }
}
fn result(ok: bool) {
    if ok {
        say!(b"OK\r\n\0");
    } else {
        say!(b"DENIED\r\n\0");
    }
}
fn language_code(id: u64) {
    let code = text::code(id);
    unsafe {
        uart_byte(code & 255);
        uart_byte(code >> 8);
    }
}
fn help() {
    say!(b"READY h help | l live threads | i frames | m memory test | r EL0 tests | t 64 threads | u SMP+IPC | v model | d LumaFS | p disk | z files | k vault | o agent | e text | n LLM stats | f browser | 0 WLAN off | c Luma | g intent | j multicore | A apps\0");
    let mut id = 0u64;
    while id < text::COUNT {
        say!(b" | \0");
        unsafe {
            uart_byte(text::key(id) - 32);
            uart_byte(32);
        }
        language_code(id);
        id = id + 1;
    }
    say!(b" | q park\r\n\0");
    say!(b"s status | a/b claim | w write A | x/y release A/B\r\n\0");
}

// Consume one complete line per call, even on overflow, to prevent
// the monitor from interpreting any leftover bytes as commands.
fn classify(frames: &mut memory::Frames, kernel: u64) {
    let buf = frames.need(memory::SYSTEM);
    let mut n = 0u64;
    let mut bad = false;
    say!(console::AGENT_PROMPT.ptr());
    loop {
        let c = agent::wait_key(frames, kernel);
        if c == 13 || c == 10 {
            break;
        }
        if c == 8 || c == 127 {
            if n > 0 {
                n = n - 1;
                say!(b"\x08 \x08\0");
            }
        } else if c >= 32 && c < 127 && n < 64 {
            unsafe {
                memory::put(buf + n, c);
                uart_byte(c);
            }
            n = n + 1;
        } else {
            bad = true;
        }
    }
    newline();
    let result = if bad {
        0u64
    } else {
        tasks::infer(frames, kernel, buf, n)
    };
    frames.put(memory::SYSTEM, buf);
    match result {
        1 => say!(console::INTENT_NOTES.ptr()),
        2 => say!(console::INTENT_SYSTEM.ptr()),
        3 => say!(console::INTENT_HELP.ptr()),
        4 => say!(console::INTENT_FILES.ptr()),
        _ => say!(console::INTENT_UNKNOWN.ptr()),
    }
}
