//! Each token sequence gets a fresh EL0 address space. The runtime
//! receives no addresses or other state from the requesting app.
use crate::memory::{byte, put, write, Frames, SYSTEM};
use crate::program::Program;
use crate::pulse_ai;
use crate::text::fixtures;
pub fn generate(frames: &mut Frames, kernel: u64, input: u64, n: u64, out: u64) -> u64 {
    generate_for(frames, kernel, input, n, out, crate::language_id())
}

pub fn generate_for(
    frames: &mut Frames,
    kernel: u64,
    input: u64,
    n: u64,
    out: u64,
    lang: u64,
) -> u64 {
    request(frames, kernel, input, n, out, 0, lang)
}

// The small classifier is always available, including when ordinary chat
// uses GGUF. The optional second pass accepts only a one-byte verdict.
pub fn classify(frames: &mut Frames, kernel: u64, input: u64, n: u64, out: u64) -> u64 {
    request(frames, kernel, input, n, out, 1, crate::program::FLY_MODEL)
}
pub fn relevant(frames: &mut Frames, kernel: u64, input: u64, n: u64, out: u64) -> bool {
    crate::program::gguf() != 0
        && request(frames, kernel, input, n, out, 0, crate::program::FLY_VOTE) == 1
        && unsafe { byte(out) } == 89
}

// Neither path has a filesystem handle. An explicitly requested GGUF
// must be present. Never silently substitute the bundled planner.
pub fn script(
    frames: &mut Frames,
    kernel: u64,
    input: u64,
    n: u64,
    out: u64,
    external: bool,
) -> u64 {
    if external {
        if crate::program::gguf() == 0 {
            return 0;
        }
        request(
            frames,
            kernel,
            input,
            n,
            out,
            0,
            crate::program::SCRIPT_GGUF,
        )
    } else {
        request(
            frames,
            kernel,
            input,
            n,
            out,
            1,
            crate::program::SCRIPT_MODEL,
        )
    }
}

fn request(
    frames: &mut Frames,
    kernel: u64,
    input: u64,
    n: u64,
    out: u64,
    embedded: u64,
    lang: u64,
) -> u64 {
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
    let count = if embedded == 0 {
        crate::program::cores()
    } else {
        embedded
    };
    pulse_ai::begin(lang, embedded != 0, count);
    let mut process = Program::model(frames, kernel, count, embedded != 0, lang);
    let at = process.page(0);
    if at == 0 {
        pulse_ai::finish(0, 0, 0, true, false);
        return 0;
    }
    unsafe {
        write(at, n);
        write(at + 408, 0);
        i = 0;
        while i < n {
            put(at + 8 + i, byte(input + i));
            i = i + 1;
        }
    }
    let start = now();
    let mut bytes = if lang == crate::program::FLY_VOTE || lang == crate::program::SCRIPT_GGUF {
        process.constrained(lang)
    } else {
        process.run()
    };
    let elapsed = now() - start;
    unsafe {
        write(log(), count);
        write(log() + 8, elapsed);
        i = 0;
        while i < 4 {
            write(log() + 16 + 8 * i, process.rows(i));
            i = i + 1;
        }
    }
    let dispatch_failed = process.fault() != 0;
    let mut failed = dispatch_failed || bytes > 256;
    if failed {
        bytes = 0;
    }
    i = 0;
    while i < bytes {
        let c = unsafe { byte(at + 136 + i) };
        if (c < 32 || c > 126) && c != 10 {
            failed = true;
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
    let generated = if bytes == 0 {
        0
    } else {
        unsafe { crate::memory::read(at + 408) }
    };
    pulse_ai::finish(
        elapsed,
        hz(),
        generated,
        failed || (bytes > 0 && generated == 0),
        dispatch_failed,
    );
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
        let c = crate::agent::wait_key(frames, kernel);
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

// Measurements live in the EL1-only area of the SMP control page.
// Only the boot core starts requests and reads results after the join.
extern "C" {
    static __smp_state: u8;
}
fn log() -> u64 {
    (&raw const __smp_state) as u64 + 1152
}
fn now() -> u64 {
    let ticks: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0",out(reg)ticks,options(nostack));
    }
    ticks
}
fn hz() -> u64 {
    let n: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)n,options(nostack));
    }
    n
}
fn last(offset: u64) -> u64 {
    unsafe { crate::memory::read(log() + offset) }
}
pub(crate) fn rows(cpu: u64) -> u64 {
    last(16 + 8 * cpu)
}
fn print_rows() {
    let mut i = 0u64;
    while i < 4 {
        if i != 0 {
            say!(b",\0");
        }
        crate::hex(rows(i));
        i = i + 1;
    }
}
pub fn stats() {
    say!(b"LM STATS cores=\0");
    crate::hex(last(0));
    say!(b" rows=\0");
    print_rows();
    say!(b" ticks=\0");
    crate::hex(last(8));
    say!(b" hz=\0");
    crate::hex(hz());
    crate::newline();
}
pub fn test(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    let page = frames.need(SYSTEM);
    let lang = crate::language_id();
    let text = if lang == 1 {
        fixtures::MODEL_PROMPT_RAW as *const _ as u64
    } else {
        fixtures::MODEL_PROMPT_EN_RAW as *const _ as u64
    };
    let len = if lang == 1 {
        fixtures::MODEL_PROMPT_LEN
    } else {
        fixtures::MODEL_PROMPT_EN_LEN
    };
    // All three threads must return for an empty token sequence even
    // before the first projection. The next request reuses the same
    // ASID in a fresh address space.
    crate::ensure(
        request(frames, kernel, b"!!!" as *const _ as u64, 3, page, 4, lang) == 0,
        0xa4b,
    );
    let n = request(frames, kernel, text, len, page, 1, lang);
    let generated = pulse_ai::tokens();
    let time = last(8);
    let total = rows(0);
    crate::ensure(
        n > 0 && n <= 256 && total > 0 && rows(1) == 0 && rows(2) == 0 && rows(3) == 0,
        0xa46,
    );
    let m = request(frames, kernel, text, len, page + 256, 4, lang);
    crate::ensure(
        generated > 0
            && generated <= n
            && pulse_ai::tokens() == generated
            && pulse_ai::workers() == 4
            && pulse_ai::active() == 0
            && pulse_ai::rows(3) == rows(3)
            && pulse_ai::elapsed_us() > 0,
        0xa4c,
    );
    crate::ensure(
        m == n && last(0) == 4 && rows(0) + rows(1) + rows(2) + rows(3) == total,
        0xa47,
    );
    crate::ensure(
        rows(0) > 0 && rows(1) > 0 && rows(2) > 0 && rows(3) > 0,
        0xa48,
    );
    let mut i = 0u64;
    while i < n {
        crate::ensure(unsafe { byte(page + i) == byte(page + 256 + i) }, 0xa49);
        i = i + 1;
    }
    frames.put(SYSTEM, page);
    crate::ensure(before == frames.free, 0xa4a);
    say!(b"LM SMP PASS cores=4 same=1 rows=\0");
    print_rows();
    say!(b" single=\0");
    crate::hex(time);
    say!(b" multi=\0");
    crate::hex(last(8));
    say!(b" hz=\0");
    crate::hex(hz());
    say!(b" restored=\0");
    crate::hex(frames.free);
    crate::newline();
}
