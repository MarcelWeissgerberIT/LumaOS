//! Little-endian GGUF v3. Dense Llama decoder with no external calls. All
//! metadata and weight pointers stay inside the read-only image.
use super::{byte, dot, exp_neg, get, put, set, sqrt, word};
mod format;
mod layers;
pub(super) use self::layers::product;
mod tokens;

// Address space within the caller's working memory. Each 32-byte tensor
// descriptor holds the address, type, row width and end.
const INDEX: u64 = 65536;
const HASH: u64 = INDEX + 8 * 131072;
const BUFFER: u64 = HASH + 8 * 262144;
const WORK: u64 = 6 * 1024 * 1024;
const MAX_TOKENS: u64 = 192;
const MAX_NEW: u64 = 8;
const NONE: u64 = 0xffffffffffffffff;

fn store(a: u64, x: u64) {
    unsafe {
        *(a as *mut u64) = x;
    }
}
fn scalar(a: u64) -> u64 {
    byte(a) | (byte(a + 1) << 8) | (byte(a + 2) << 16) | (byte(a + 3) << 24)
}
fn wide(a: u64) -> u64 {
    scalar(a) | (scalar(a + 4) << 32)
}
fn as_float(bits: u64) -> f32 {
    let y: f32;
    unsafe {
        asm!("fmov {0:s}, {1:w}",out(vreg)y,in(reg)bits,options(nostack,nomem,preserves_flags));
    }
    y
}
fn quotient(a: u64, b: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("udiv {}, {}, {}",out(reg)v,in(reg)a,in(reg)b,options(nostack,nomem,preserves_flags));
    }
    v
}
fn same(a: u64, n: u64, b: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if byte(b + i) == 0 || byte(a + i) != byte(b + i) {
            return false;
        }
        i = i + 1;
    }
    byte(b + n) == 0
}

struct Model {
    work: u64,
    d: u64,
    h: u64,
    blocks: u64,
    heads: u64,
    groups: u64,
    width: u64,
    kv: u64,
    context: u64,
    eps: f32,
    theta: f32,
    vocab: u64,
    scores: u64,
    types: u64,
    bos: u64,
    eos: u64,
    prefix: bool,
    add_bos: bool,
    vote: bool,
    script: bool,
    merges: u64,
    merge_count: u64,
    align: u64,
    rope: u64,
    key_size: u64,
    value_size: u64,
    table: u64,
    scratch: u64,
}

pub(super) fn generate(
    base: u64,
    bytes: u64,
    data: u64,
    len: u64,
    work: u64,
    capacity: u64,
) -> u64 {
    if capacity < WORK || bytes > 1u64 << 40 {
        return 0;
    }
    let mut m = Model {
        work,
        d: 0,
        h: 0,
        blocks: 0,
        heads: 0,
        groups: 0,
        width: 0,
        kv: 0,
        context: 0,
        eps: 0.0,
        theta: 10000.0,
        vocab: 0,
        scores: 0,
        types: 0,
        bos: 1,
        eos: 2,
        prefix: true,
        add_bos: true,
        vote: word(data + 392) == 0x594c46,
        script: word(data + 392) == 0x4c5347,
        merges: 0,
        merge_count: 0,
        align: 32,
        rope: 0,
        key_size: 0,
        value_size: 0,
        table: work,
        scratch: work + WORK,
    };
    if !format::load(&mut m, base, bytes) || !tokens::index(&m) {
        return 0;
    }
    let n = tokens::encode(&m, data + 8, len);
    if n == 0 || n >= m.context {
        return 0;
    }
    let per_step = 8 * m.blocks * m.kv;
    let fixed = 4 * (4 * m.d + 2 * m.h + MAX_TOKENS + 2 * m.width);
    if WORK + fixed + per_step * n > capacity {
        return 0;
    }
    let available = quotient(capacity - WORK - fixed, per_step);
    if m.context > available {
        m.context = available;
    }
    let request = word(data + 392);
    let limit = if m.vote || m.script {
        1
    } else if request == 0 {
        MAX_NEW
    } else if request > 64 {
        64
    } else {
        request
    };
    let ids = m.work + BUFFER;
    let mut i = 0u64;
    let mut id = 0u64;
    let mut size = 0u64;
    let mut generated = 0u64;
    while i < m.context && i < n + limit - 1 {
        if i < n {
            id = word(ids + i * 8);
        }
        let predict = i + 1 >= n;
        id = layers::step(&m, id, i, predict);
        if predict {
            if m.script {
                if id < 49 || id > 55 {
                    return 0;
                }
                put(data + 136, id);
                return super::complete(data, 1, 1);
            }
            if m.vote {
                if id != 89 && id != 78 {
                    return 0;
                }
                put(data + 136, id);
                return super::complete(data, 1, 1);
            }
            if id == m.eos {
                break;
            }
            if id >= m.vocab {
                return 0;
            }
            let next = tokens::append(&m, id, data + 136, size);
            if next == NONE {
                break;
            }
            size = next;
            generated = generated + 1;
        }
        i = i + 1;
    }
    super::complete(data, size, generated)
}
