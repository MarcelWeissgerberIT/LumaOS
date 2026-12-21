//! A small, closed Rust subset for Luma Code. Only compiler-produced
//! bytecode runs. Programs cannot address kernel memory or issue syscalls.
//! See Rust.md for the grammar, limits and diagnostics.
use crate::memory::{byte, put, read, write};
use crate::paint::div;
use crate::vault::{clear, copy};

mod lex;
use self::lex::*;
mod compile;
mod vm;

const STRIDE: u64 = 4224;
const FILE_BYTES: u64 = 4096;
const WORK_BYTES: u64 = 131072;
const MAX: u64 = 0xffff_ffff_ffff_ffff;
const SIGN: u64 = 0x8000_0000_0000_0000;

// Offsets in the caller's private 128 KiB scratch space. There are no
// persistent compiler globals. Counts, not user bytes, select every slot.
const FUNCTIONS: u64 = 64; // 64 bytes each, starting at offset 0
const LOCALS: u64 = 4096; // 60 lexical bindings, 32 bytes each
const LOCAL_COUNT: u64 = 60;
const CODE: u64 = 8192; // 5632 pairs of (location/opcode, operand)
const FRAMES: u64 = 98304; // 32 frames, 512 bytes each
const STACK: u64 = 114688; // 2048 operands
const MAX_DEPTH: u64 = 20;
const MAX_STEPS: u64 = 50000;

// Types appear in both function signatures and bytecode. Integer pairs
// have an even signed tag followed by the corresponding unsigned tag.
const UNIT: u64 = 0;
const BOOL: u64 = 1;
const I32: u64 = 6;
const NEVER: u64 = 12;

// Single-byte arithmetic operators retain their ASCII token numbers.
const CONST: u64 = 1;
const LOAD: u64 = 2;
const STORE: u64 = 3;
const DROP: u64 = 4;
const CALL: u64 = 5;
const RET: u64 = 6;
const JUMP: u64 = 7;
const JZ: u64 = 8;
const NEG: u64 = 9;
const TEXT: u64 = 10;
const CHAR: u64 = 11;
const PRINT: u64 = 12;

fn get(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn word(p: u64) -> u64 {
    unsafe { read(p) }
}
fn set(p: u64, v: u64) {
    unsafe { write(p, v) }
}
fn ch(p: u64, v: u64) {
    unsafe { put(p, v) }
}
fn equal(a: u64, b: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(a + i) != get(b + i) {
            return false;
        }
        i = i + 1;
    }
    true
}
fn name_len(p: u64) -> u64 {
    let mut n = 0u64;
    while n < 16 && get(p + n) != 0 {
        n = n + 1;
    }
    n
}
fn signed(ty: u64) -> bool {
    ty >= 2 && ty < NEVER && ty & 1 == 0
}
fn limit(ty: u64, negative: bool) -> u64 {
    let bits = if ty < 4 {
        8u64
    } else if ty < 6 {
        16
    } else if ty < 8 {
        32
    } else {
        64
    };
    let mask = MAX >> (64 - bits);
    if negative {
        if signed(ty) {
            (mask >> 1) + 1
        } else {
            0
        }
    } else if signed(ty) {
        mask >> 1
    } else {
        mask
    }
}
fn negate(x: u64) -> u64 {
    if x == 0 {
        0
    } else {
        (x ^ MAX) + 1
    }
}

struct Compiler {
    records: u64,
    count: u64,
    root: u64,
    work: u64,
    modules: u64,
    functions: u64,
    entry: u64,
    file: u64,
    end: u64,
    token: Token,
    locals: u64,
    result: u64,
    pc: u64,
    error: u64,
    line: u64,
}

impl Compiler {
    fn fail_at(&mut self, code: u64, line: u64) -> u64 {
        if self.error == 0 {
            self.error = code;
            self.line = line;
        }
        UNIT
    }
    fn fail(&mut self, code: u64) -> u64 {
        self.fail_at(code, self.token.line)
    }
    fn record(&self, index: u64) -> u64 {
        self.records + index * STRIDE
    }
    fn function(&self, index: u64) -> u64 {
        self.work + index * 64
    }
    fn instruction(&self, pc: u64) -> u64 {
        self.work + CODE + pc * 16
    }
    fn validate(&mut self) -> bool {
        let mut i = 0u64;
        while i < self.count {
            let r = self.record(i);
            let name = r + 32;
            let len = name_len(name);
            let size = word(r + 16);
            if len == 0 || len > 15 || size > FILE_BYTES {
                return false;
            }
            let mut j = 0u64;
            while j < len {
                let c = get(name + j);
                if c < 32 || c > 126 || c == 47 || c == 92 {
                    return false;
                }
                j = j + 1;
            }
            j = 0;
            while j < i {
                let prev = self.record(j) + 32;
                if name_len(prev) == len && equal(name, prev, len) {
                    return false;
                }
                j = j + 1;
            }
            i = i + 1;
        }
        true
    }
    fn diagnostic(&self, out: u64) {
        clear(out, 640);
        let mut p = out;
        if self.error != 13 {
            let name = self.record(self.file) + 32;
            let n = name_len(name);
            copy(p, name, n);
            p = p + n;
            ch(p, 58);
            p = p + 1;
            let mut place = 1000u64;
            while place > self.line && place > 1 {
                place = div(place, 10);
            }
            while place > 0 {
                let v = div(self.line, place);
                ch(p, 48 + v - div(v, 10) * 10);
                p = p + 1;
                place = div(place, 10);
            }
            ch(p, 32);
            p = p + 1;
        }
        ch(p, 69);
        let tens = div(self.error, 10);
        ch(p + 1, 48 + tens);
        ch(p + 2, 48 + self.error - tens * 10);
        ch(p + 3, 32);
        // Stable diagnostic tags, independent of the desktop translation.
        let tag = match self.error {
            1 => b"syntax\0" as *const _ as u64,
            2 => b"main\0" as *const _ as u64,
            3 => b"module\0" as *const _ as u64,
            4 => b"name\0" as *const _ as u64,
            5 => b"type\0" as *const _ as u64,
            6 => b"arguments\0" as *const _ as u64,
            7 => b"format\0" as *const _ as u64,
            8 => b"overflow\0" as *const _ as u64,
            9 => b"division\0" as *const _ as u64,
            10 => b"capacity\0" as *const _ as u64,
            11 => b"execution\0" as *const _ as u64,
            12 => b"output\0" as *const _ as u64,
            _ => b"source\0" as *const _ as u64,
        };
        copy(p + 4, tag, name_len(tag));
    }
}

/// Caller owns disjoint EL1 buffers of count * 4224, 128 KiB and 640
/// bytes. Selected is zero-based. Returns 0 and ten NUL-padded rows on
/// success, or a diagnostic code and a single row on failure.
pub fn run(records: u64, count: u64, selected: u64, work: u64, out: u64) -> u64 {
    clear(out, 640);
    let mut c = Compiler {
        records,
        count,
        root: selected,
        work,
        modules: 0,
        functions: 0,
        entry: FUNCTIONS,
        file: selected,
        end: 0,
        token: Token {
            p: 0,
            n: 0,
            line: 1,
            kind: 0,
        },
        locals: 0,
        result: 0,
        pc: 0,
        error: 0,
        line: 1,
    };
    if count == 0 || count > 8 || selected >= count || !c.validate() {
        c.error = 13;
    } else {
        c.compile();
        if c.error == 0 {
            c.error = vm::execute(&mut c, out);
        }
    }
    if c.error != 0 {
        c.diagnostic(out);
    }
    clear(work, WORK_BYTES);
    c.error
}
