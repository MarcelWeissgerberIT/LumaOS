//! Autoregressive decoder in a freestanding EL0 process.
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

mod gguf;
mod parallel;

#[lang = "div"]
pub trait Div<Rhs = Self> {
    type Output;
    fn div(self, rhs: Rhs) -> Self::Output;
}
impl Div for f32 {
    type Output = f32;
    fn div(self, rhs: f32) -> f32 {
        self / rhs
    }
}
impl lang::Copy for f32 {}
impl lang::Add for f32 {
    type Output = f32;
    fn add(self, rhs: f32) -> f32 {
        self + rhs
    }
}
impl lang::Sub for f32 {
    type Output = f32;
    fn sub(self, rhs: f32) -> f32 {
        self - rhs
    }
}
impl lang::Mul for f32 {
    type Output = f32;
    fn mul(self, rhs: f32) -> f32 {
        self * rhs
    }
}
impl lang::PartialEq for f32 {
    fn eq(&self, rhs: &f32) -> bool {
        *self == *rhs
    }
    fn ne(&self, rhs: &f32) -> bool {
        *self != *rhs
    }
}
impl lang::PartialOrd for f32 {
    fn lt(&self, rhs: &f32) -> bool {
        *self < *rhs
    }
    fn le(&self, rhs: &f32) -> bool {
        *self <= *rhs
    }
    fn gt(&self, rhs: &f32) -> bool {
        *self > *rhs
    }
    fn ge(&self, rhs: &f32) -> bool {
        *self >= *rhs
    }
}
fn sqrt(x: f32) -> f32 {
    let v: f32;
    unsafe {
        asm!("fsqrt {0:s}, {1:s}", out(vreg)v, in(vreg)x, options(nostack,nomem,preserves_flags));
    }
    v
}

const SEP: u64 = 1;
const END: u64 = 2;
const INPUT: u64 = 128;
const OUTPUT: u64 = 256;
const LIMIT: u64 = 64;

// In the guest, bytes 408..416 in the request's private data page are
// reserved for the number of generated tokens. The model's host ABI
// keeps its original, smaller buffers. Never write into their guards.
fn complete(_data: u64, size: u64, _tokens: u64) -> u64 {
    #[cfg(target_os = "none")]
    unsafe {
        *((_data + 408) as *mut u64) = _tokens;
    }
    size
}

// All addresses are private to the EL0 process. The startup environment
// guarantees three disjoint regions of the specified lengths.
fn byte(a: u64) -> u64 {
    unsafe { *(a as *const u8) as u64 }
}
fn put(a: u64, x: u64) {
    unsafe {
        *(a as *mut u8) = x as u8;
    }
}
fn word(a: u64) -> u64 {
    unsafe { *(a as *const u64) }
}
fn get(a: u64) -> f32 {
    unsafe { *(a as *const f32) }
}
fn set(a: u64, x: f32) {
    unsafe {
        *(a as *mut f32) = x;
    }
}
fn lower(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn letter(c: u64) -> bool {
    (c >= 97 && c <= 122) || (c >= 48 && c <= 57)
}

// After subtracting the maximum, softmax requires only exp(x) for x <= 0.
// Approximate exp(x/256) to degree five, then square eight times.
fn exp_neg(x: f32) -> f32 {
    if x < 0.0 - 64.0 {
        return 0.0;
    }
    let t = x * (1.0 / 256.0);
    let mut y = 1.0 + t * (1.0 + t * (0.5 + t * (1.0 / 6.0 + t * (1.0 / 24.0 + t / 120.0))));
    let mut k = 0u64;
    while k < 8 {
        y = y * y;
        k = k + 1;
    }
    y
}
fn dot(a: u64, b: u64, n: u64) -> f32 {
    let mut z = 0.0f32;
    let mut j = 0u64;
    while j < n {
        z = z + get(a + 4 * j) * get(b + 4 * j);
        j = j + 1;
    }
    z
}
fn linear(m: u64, n: u64, a: u64, x: u64, y: u64) {
    parallel::calculate(a, 0, n, m, x, y, 4 * n);
}
fn residual(x: u64, out: u64, n: u64) {
    let mut j = 0u64;
    while j < n {
        set(x + 4 * j, get(x + 4 * j) + get(out + 4 * j));
        j = j + 1;
    }
    let scale = 1.0 / sqrt(0.00001 + dot(x, x, n) / (n as f32));
    j = 0;
    while j < n {
        set(x + 4 * j, get(x + 4 * j) * scale);
        j = j + 1;
    }
}

struct Decoder {
    vocab: u64,
    weights: u64,
    words: u64,
    d: u64,
    hidden: u64,
    layers: u64,
    context: u64,
    work: u64,
    scale: f32,
}
impl Decoder {
    // Convert input to lowercase. Only whole-word matches enter the prompt.
    fn lookup(&self, text: u64, len: u64) -> u64 {
        if len > 31 {
            return 0;
        }
        let mut i = 3u64;
        while i < self.words {
            let at = self.vocab + 32 * i;
            let mut j = 0u64;
            while j < len && lower(byte(text + j)) == byte(at + j) {
                j = j + 1;
            }
            if j == len && byte(at + len) == 0 {
                return i;
            }
            i = i + 1;
        }
        0
    }

    // Process one token per step. Each layer retains K and V for all previously
    // processed positions in this process's private memory.
    fn step(&self, id: u64, t: u64, predict: bool) -> u64 {
        let d = self.d;
        let h = self.hidden;
        let stride = d * 4;
        let span = stride * self.context;
        let x = self.work;
        let q = x + stride;
        let mix = q + stride;
        let out = mix + stride;
        let ff = out + stride;
        let scores = ff + h * 4;
        let cache = scores + self.context * 4;
        let emb = self.weights + id * stride;
        let pos = self.weights + self.words * stride;
        let mut j = 0u64;
        while j < d {
            set(x + 4 * j, get(emb + 4 * j) + get(pos + t * stride + 4 * j));
            j = j + 1;
        }

        let mut mat = pos + span;
        let mut layer = 0u64;
        while layer < self.layers {
            let keys = cache + 2 * layer * span;
            let values = keys + span;
            let square = stride * d;
            linear(d, d, mat + square, x, keys + t * stride);
            linear(d, d, mat + 2 * square, x, values + t * stride);
            // For prompt tokens, the last layer only needs to fill the cache.
            if !predict && layer + 1 == self.layers {
                return 0;
            }
            linear(d, d, mat, x, q);
            let mut top = 0.0f32;
            let mut i = 0u64;
            while i <= t {
                let score = dot(q, keys + i * stride, d) * self.scale;
                if i == 0 || score > top {
                    top = score;
                }
                set(scores + i * 4, score);
                i = i + 1;
            }
            let mut total = 0.0f32;
            i = 0;
            while i <= t {
                let p = exp_neg(get(scores + i * 4) - top);
                set(scores + i * 4, p);
                total = total + p;
                i = i + 1;
            }
            j = 0;
            while j < d {
                let mut z = 0.0f32;
                i = 0;
                while i <= t {
                    z = z + (get(scores + i * 4) / total) * get(values + i * stride + j * 4);
                    i = i + 1;
                }
                set(mix + j * 4, z);
                j = j + 1;
            }
            linear(d, d, mat + 3 * square, mix, out);
            residual(x, out, d);
            mat = mat + 4 * square;
            linear(h, d, mat, x, ff);
            j = 0;
            while j < h {
                if get(ff + j * 4) < 0.0 {
                    set(ff + j * 4, 0.0);
                }
                j = j + 1;
            }
            linear(d, h, mat + h * stride, ff, out);
            residual(x, out, d);
            mat = mat + 2 * h * stride;
            layer = layer + 1;
        }
        // Greedy decoding. The maximum logit also has the highest probability,
        // so a second softmax is unnecessary.
        parallel::calculate(mat, 0, d, self.words, x, 0, stride)
    }

    fn respond(&self, data: u64, len: u64) -> u64 {
        let input = data + 8;
        let output = input + INPUT;
        let mut t = 0u64;
        let mut i = 0u64;
        while i < len {
            let c = byte(input + i);
            if c < 32 || c > 126 {
                return 0;
            }
            if !letter(lower(c)) {
                i = i + 1;
                continue;
            }
            let first = i;
            while i < len && letter(lower(byte(input + i))) {
                i = i + 1;
            }
            let id = self.lookup(input + first, i - first);
            if id != 0 {
                if t + 2 >= self.context {
                    return 0;
                }
                self.step(id, t, false);
                t = t + 1;
            }
        }
        if t == 0 {
            return 0;
        }
        let mut id = SEP;
        let mut size = 0u64;
        let mut n = 0u64;
        while t < self.context && n < LIMIT {
            id = self.step(id, t, true);
            if id == END {
                return complete(data, size, n);
            }
            if id < 3 || id >= self.words {
                return 0;
            }
            let token = self.vocab + 32 * id;
            let c = byte(token);
            let punctuation = c == 44 || c == 46 || c == 33 || c == 63;
            if size > 0 && !punctuation {
                if size >= OUTPUT {
                    return 0;
                }
                put(output + size, 32);
                size = size + 1;
            }
            let mut k = 0u64;
            while k < 32 && byte(token + k) != 0 {
                let b = byte(token + k);
                if b < 33 || b > 126 || size >= OUTPUT {
                    return 0;
                }
                put(output + size, b);
                size = size + 1;
                k = k + 1;
            }
            if k == 0 || k == 32 {
                return 0;
            }
            t = t + 1;
            n = n + 1;
        }
        0
    }
}

// The data buffer contains a u64 length, 128 input bytes and 256 output bytes.
// The caller uses the output only for positive return lengths.
#[no_mangle]
pub extern "C" fn generate(model: u64, bytes: u64, data: u64, scratch: u64, capacity: u64) -> u64 {
    if model == 0 {
        return parallel::worker(bytes, data);
    }
    if data == 0
        || scratch == 0
        || (model | data | scratch) & 7 != 0
        || bytes < 64
        || model + bytes < model
        || data + 400 < data
        || scratch + capacity < scratch
    {
        return 0;
    }
    let len = word(data);
    if len == 0 || len > INPUT {
        return 0;
    }
    if word(model) == 0x0000000346554747 {
        return gguf::generate(model, bytes, data, len, scratch, capacity);
    }
    if word(model) != 0x31304d4c414d554c {
        return 0;
    }
    let words = word(model + 8);
    let d = word(model + 16);
    let hidden = word(model + 24);
    let layers = word(model + 32);
    let context = word(model + 40);
    // Fixed bounds before every multiplication prevent overflow.
    if words < 4
        || words > 131072
        || d == 0
        || d > 4096
        || hidden == 0
        || hidden > 16384
        || layers == 0
        || layers > 64
        || context < 3
        || context > 8192
        || word(model + 48) != 32
        || word(model + 56) != 0
    {
        return 0;
    }
    let params = (2 * words + context + layers * (4 * d + 2 * hidden)) * d;
    let need = 4 * (4 * d + hidden + context + 2 * layers * context * d);
    if bytes != 64 + 32 * words + 4 * params || need > capacity {
        return 0;
    }
    let decoder = Decoder {
        vocab: model + 64,
        weights: model + 64 + 32 * words,
        words,
        d,
        hidden,
        layers,
        context,
        work: scratch,
        scale: 1.0 / sqrt(d as f32),
    };
    decoder.respond(data, len)
}
