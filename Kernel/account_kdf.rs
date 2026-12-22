//! LumaFS account keys, compatible with launch.derive. RFC 8018 §5.2,
//! PBKDF2-HMAC-SHA256 with a 32-byte salt and a single 32-byte output block.
//! Only the account and passkey services call this in EL1. No user pointer crosses here.
use crate::memory::{byte, put, read, write};
use crate::net::sha256;

const ROUNDS: u64 = 600_000;
const SPACE: u64 = 864;
// One independent workspace per CPU, outside the TLS scratch region.
// The kernel is non-preemptible in EL1. A CPU runs one derivation at a time.
#[rustc_builtin_macro]
macro_rules! global_asm {
    () => {};
}
global_asm!(
    ".pushsection .bss",
    ".balign 16",
    ".global __account_work",
    "__account_work: .skip 3456",
    ".popsection"
);
extern "C" {
    static mut __account_work: u64;
}

fn clear(start: u64, size: u64) {
    let mut i = 0u64;
    while i < size {
        // phys::write uses an inline str with a memory clobber.
        unsafe { write(start + i, 0) }
        i = i + 8;
    }
}

fn copy(dst: u64, src: u64, size: u64) {
    let mut i = 0u64;
    while i < size {
        unsafe { put(dst + i, byte(src + i)) }
        i = i + 1;
    }
}

// One 64-byte block has already been processed. The remaining message has
// at most 36 bytes. Its final bit count fits in the last two bytes.
fn pad(buf: u64, n: u64) {
    let bits = (64 + n) << 3;
    unsafe {
        put(buf + n, 128);
        put(buf + 62, bits >> 8);
        put(buf + 63, bits);
    }
}

fn encode(state: u64, dst: u64) {
    let mut i = 0u64;
    while i < 32 {
        unsafe {
            let word = read(state + i * 2);
            put(dst + i, word >> 24);
            put(dst + i + 1, word >> 16);
            put(dst + i + 2, word >> 8);
            put(dst + i + 3, word);
        }
        i = i + 4;
    }
}

fn prefix(state: u64, key: u64, mask: u64, buf: u64, schedule: u64) {
    let mut i = 0u64;
    while i < 64 {
        unsafe { put(buf + i, byte(key + i) ^ mask) }
        i = i + 1;
    }
    sha256::initialize(state);
    sha256::block(buf, state, schedule);
}

fn has_sha2() -> bool {
    let isa: u64;
    unsafe { asm!("mrs {}, id_aa64isar0_el1", out(reg)isa, options(nostack)) }
    let field = (isa >> 12) & 15;
    field == 1 || field == 2
}

// FEAT_SHA256. The kernel enables EL1 SIMD in vectors_init. Pack the TLS
// compressor's eight zero-extended words into two native vectors, run the
// standard 64 rounds and replace just the first 32 message bytes.
fn sha2(prefix: u64, buf: u64, constants: u64) {
    unsafe {
        asm!(
            ".arch_extension sha2",
            "ldp q16, q17, [{state}]",
            "ldp q18, q19, [{state}, #32]",
            "uzp1 v16.4s, v16.4s, v17.4s",
            "uzp1 v17.4s, v18.4s, v19.4s",
            "mov v0.16b, v16.16b",
            "mov v1.16b, v17.16b",
            "ldp q2, q3, [{msg}]",
            "ldp q4, q5, [{msg}, #32]",
            "rev32 v2.16b, v2.16b",
            "rev32 v3.16b, v3.16b",
            "rev32 v4.16b, v4.16b",
            "rev32 v5.16b, v5.16b",
            ".macro account_round a,b,c,d,more",
            "ldr q6, [{k}], #16",
            "add v6.4s, v6.4s, v\\a\\().4s",
            "mov v7.16b, v0.16b",
            ".if \\more",
            "sha256su0 v\\a\\().4s, v\\b\\().4s",
            ".endif",
            "sha256h q0, q1, v6.4s",
            "sha256h2 q1, q7, v6.4s",
            ".if \\more",
            "sha256su1 v\\a\\().4s, v\\c\\().4s, v\\d\\().4s",
            ".endif",
            ".endm",
            ".rept 3",
            "account_round 2,3,4,5,1",
            "account_round 3,4,5,2,1",
            "account_round 4,5,2,3,1",
            "account_round 5,2,3,4,1",
            ".endr",
            "account_round 2,3,4,5,0",
            "account_round 3,4,5,2,0",
            "account_round 4,5,2,3,0",
            "account_round 5,2,3,4,0",
            ".purgem account_round",
            "add v0.4s, v0.4s, v16.4s",
            "add v1.4s, v1.4s, v17.4s",
            "rev32 v0.16b, v0.16b",
            "rev32 v1.16b, v1.16b",
            "stp q0, q1, [{msg}]",
            ".irp r,0,1,2,3,4,5,6,7,16,17,18,19",
            "movi v\\r\\().16b, #0",
            ".endr",
            ".arch_extension nosha2",
            k = inout(reg) constants => _,
            msg = in(reg) buf, state = in(reg) prefix,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _,
            out("v4") _, out("v5") _, out("v6") _, out("v7") _,
            out("v16") _, out("v17") _, out("v18") _, out("v19") _,
            options(nostack, preserves_flags)
        );
    }
}

fn finish(prefix: u64, buf: u64, work: u64, hardware: bool) {
    if hardware {
        sha2(prefix, buf, work);
    } else {
        let state = work + 512;
        let mut i = 0u64;
        while i < 64 {
            unsafe { write(state + i, read(prefix + i)) }
            i = i + 8;
        }
        sha256::block(buf, state, work);
        encode(state, buf);
    }
}

/// Password bytes are UTF-8. All buffers belong to the EL1 caller, who
/// clears the original password and consumes the derived key after return.
pub fn derive(password: u64, len: u64, salt: u64, out: u64) {
    let cpu = crate::smp::id();
    crate::ensure(cpu < 4 && len != 0 && len <= 96, 0x6d0);
    let work = (&raw mut __account_work) as u64 + cpu * SPACE;
    let state = work + 512;
    let inner = state + 64;
    let outer = inner + 64;
    let key = outer + 64;
    let msg = key + 64;
    let sum = msg + 64;
    clear(work, SPACE);
    // RFC 2104 §2. Long keys must be hashed before padding to 64 bytes.
    if len > 64 {
        sha256::initialize(state);
        sha256::block(password, state, work);
        copy(msg, password + 64, len - 64);
        pad(msg, len - 64);
        sha256::block(msg, state, work);
        encode(state, key);
    } else {
        copy(key, password, len);
    }
    prefix(inner, key, 0x36, msg, work);
    prefix(outer, key, 0x5c, msg, work);
    clear(key, 64);
    clear(msg, 64);
    copy(msg, salt, 32);
    unsafe { put(msg + 35, 1) } // INT_32_BE(1)
    pad(msg, 36);
    let hardware = has_sha2();
    if hardware {
        // Reuse the now-idle scalar message schedule for the aligned
        // native-endian round constants. The byte literal may be unaligned.
        let k = sha256::constants();
        let mut i = 0u64;
        while i < 256 {
            unsafe { put(work + i, byte(k + (i ^ 3))) }
            i = i + 1;
        }
    }
    finish(inner, msg, work, hardware);
    // All subsequent inputs are exactly 32 bytes, with identical padding.
    clear(msg + 32, 32);
    pad(msg, 32);
    finish(outer, msg, work, hardware);
    copy(sum, msg, 32);
    let mut round = 1u64;
    while round < ROUNDS {
        finish(inner, msg, work, hardware);
        finish(outer, msg, work, hardware);
        let mut i = 0u64;
        while i < 32 {
            unsafe { write(sum + i, read(sum + i) ^ read(msg + i)) }
            i = i + 8;
        }
        round = round + 1;
    }
    copy(out, sum, 32);
    clear(work, SPACE);
}
