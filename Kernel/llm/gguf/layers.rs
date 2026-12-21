//! Decoder layers with weighted RMS pre-normalization, RoPE, grouped causal
//! attention and SwiGLU. Read rows directly from the image.
use super::*;

#[inline(always)]
fn half(p: u64) -> f32 {
    let v: f32;
    unsafe {
        asm!("ldr {0:h}, [{1}]", "fcvt {0:s}, {0:h}",out(vreg)v,in(reg)p,options(nostack,readonly,preserves_flags));
    }
    v
}
fn signed(c: u64) -> f32 {
    if c < 128 {
        c as f32
    } else {
        (c as f32) - 256.0
    }
}
fn coeff(a: u64, kind: u64, j: u64) -> f32 {
    if kind == 0 {
        return get(a + 4 * j);
    }
    if kind == 1 {
        return half(a + 2 * j);
    }
    if kind == 2 {
        let block = a + (j >> 5) * 18;
        let x = byte(block + 2 + (j & 15));
        let q = if j & 16 == 0 { x & 15 } else { x >> 4 };
        return half(block) * ((q as f32) - 8.0);
    }
    if kind == 8 {
        let block = a + (j >> 5) * 34;
        return half(block) * signed(byte(block + 2 + (j & 31)));
    }
    if kind == 12 || kind == 13 {
        let block = a + (j >> 8) * if kind == 12 { 144 } else { 176 };
        let group = (j >> 5) & 7;
        let scales = block + 4;
        let lower = byte(scales + (group & 3));
        let upper = byte(scales + 4 + (group & 3));
        let packed = byte(scales + 8 + (group & 3));
        let factor = if group < 4 {
            lower & 63
        } else {
            (packed & 15) | ((lower >> 6) << 4)
        };
        let base = if group < 4 {
            upper & 63
        } else {
            (packed >> 4) | ((upper >> 6) << 4)
        };
        let data = block + if kind == 12 { 16 } else { 48 };
        let pair = byte(data + 32 * (group >> 1) + (j & 31));
        let mut quant = (pair >> (4 * (group & 1))) & 15;
        if kind == 13 {
            quant = quant + 16 * ((byte(block + 16 + (j & 31)) >> group) & 1);
        }
        return (half(block) * (factor as f32)) * (quant as f32) - half(block + 2) * (base as f32);
    }
    // Q6_K. Four groups per half block share the same 32 high bytes.
    let block = a + (j >> 8) * 210;
    let group = (j >> 5) & 3;
    let low = byte(block + ((j >> 7) & 1) * 64 + (j & 63));
    let high = byte(block + 128 + ((j >> 7) & 1) * 32 + (j & 31));
    let value = ((low >> ((group >> 1) * 4)) & 15) | (((high >> (group * 2)) & 3) << 4);
    let scale = signed(byte(block + 192 + ((j >> 4) & 15)));
    half(block + 208) * scale * ((value as f32) - 32.0)
}
// Q4_0 and Q8_0. One accumulator per four parallel FP32 products. Each register
// holds 16 signed integer weights. Apply the FP16 scale only to the complete
// block dot product.
#[inline(always)]
fn block_product(bytes: u64, x: u64, q4: bool) -> f32 {
    let v: f32;
    macro_rules! multiply {
        ($($decode:literal),*) => {
            asm!(
                $($decode,)*
                "sshll v2.8h, v0.8b, #0", "sshll2 v3.8h, v0.16b, #0",
                "sshll v4.8h, v1.8b, #0", "sshll2 v5.8h, v1.16b, #0",
                "ldp q24, q25, [{x}]", "ldp q26, q27, [{x}, #32]",
                "ldp q28, q29, [{x}, #64]", "ldp q30, q31, [{x}, #96]",
                "sshll v16.4s, v2.4h, #0", "sshll2 v17.4s, v2.8h, #0",
                "sshll v18.4s, v3.4h, #0", "sshll2 v19.4s, v3.8h, #0",
                "sshll v20.4s, v4.4h, #0", "sshll2 v21.4s, v4.8h, #0",
                "sshll v22.4s, v5.4h, #0", "sshll2 v23.4s, v5.8h, #0",
                "scvtf v16.4s, v16.4s", "scvtf v17.4s, v17.4s",
                "scvtf v18.4s, v18.4s", "scvtf v19.4s, v19.4s",
                "scvtf v20.4s, v20.4s", "scvtf v21.4s, v21.4s",
                "scvtf v22.4s, v22.4s", "scvtf v23.4s, v23.4s",
                "fmul v0.4s, v16.4s, v24.4s", "fmul v1.4s, v17.4s, v25.4s",
                "fmul v2.4s, v18.4s, v26.4s", "fmul v3.4s, v19.4s, v27.4s",
                "fmla v0.4s, v20.4s, v28.4s", "fmla v1.4s, v21.4s, v29.4s",
                "fmla v2.4s, v22.4s, v30.4s", "fmla v3.4s, v23.4s, v31.4s",
                "fadd v0.4s, v0.4s, v2.4s", "fadd v1.4s, v1.4s, v3.4s",
                "faddp v0.4s, v0.4s, v1.4s", "faddp v0.4s, v0.4s, v0.4s",
                "faddp {sum:s}, v0.2s",
                p=in(reg)bytes, x=in(reg)x, sum=out(vreg)v,
                out("v0") _, out("v1") _, out("v2") _, out("v3") _, out("v4") _, out("v5") _,
                out("v16") _, out("v17") _, out("v18") _, out("v19") _,
                out("v20") _, out("v21") _, out("v22") _, out("v23") _,
                out("v24") _, out("v25") _, out("v26") _, out("v27") _,
                out("v28") _, out("v29") _, out("v30") _, out("v31") _,
                options(nostack,readonly,preserves_flags)
            )
        }
    }
    unsafe {
        if q4 {
            multiply!(
                "ldr q0, [{p}]",
                "movi v2.16b, #15",
                "movi v3.16b, #8",
                "ushr v1.16b, v0.16b, #4",
                "and v0.16b, v0.16b, v2.16b",
                "sub v0.16b, v0.16b, v3.16b",
                "sub v1.16b, v1.16b, v3.16b"
            );
        } else {
            multiply!("ldp q0, q1, [{p}]");
        }
    }
    v
}

// Q4_K, Q5_K and Q6_K. The smallest group sharing a scale spans 16 adjacent
// values. The two bit fields are stored separately. USHL treats negative shift
// counts as right shifts.
#[inline(always)]
fn k16(
    low: u64,
    high: u64,
    shift: u64,
    upper: u64,
    mask: u64,
    scale: f32,
    min: f32,
    x: u64,
) -> f32 {
    let v: f32;
    unsafe {
        asm!(
            "ldr q0, [{low}]", "ldr q1, [{high}]",
            "dup v2.16b, {s:w}", "dup v3.16b, {u:w}",
            "movi v4.16b, #15", "dup v5.16b, {mask:w}",
            "ushl v0.16b, v0.16b, v2.16b", "ushl v1.16b, v1.16b, v3.16b",
            "and v0.16b, v0.16b, v4.16b", "and v1.16b, v1.16b, v5.16b",
            "shl v1.16b, v1.16b, #4", "orr v0.16b, v0.16b, v1.16b",
            "ldp q16, q17, [{x}]", "ldp q18, q19, [{x}, #32]",
            "ushll v1.8h, v0.8b, #0", "ushll2 v2.8h, v0.16b, #0",
            "ushll v20.4s, v1.4h, #0", "ushll2 v21.4s, v1.8h, #0",
            "ushll v22.4s, v2.4h, #0", "ushll2 v23.4s, v2.8h, #0",
            "ucvtf v20.4s, v20.4s", "ucvtf v21.4s, v21.4s",
            "ucvtf v22.4s, v22.4s", "ucvtf v23.4s, v23.4s",
            "dup v4.4s, {min:v}.s[0]",
            "fmul v20.4s, v20.4s, {scale:v}.s[0]", "fmul v21.4s, v21.4s, {scale:v}.s[0]",
            "fmul v22.4s, v22.4s, {scale:v}.s[0]", "fmul v23.4s, v23.4s, {scale:v}.s[0]",
            "fsub v20.4s, v20.4s, v4.4s", "fsub v21.4s, v21.4s, v4.4s",
            "fsub v22.4s, v22.4s, v4.4s", "fsub v23.4s, v23.4s, v4.4s",
            "fmul v0.4s, v20.4s, v16.4s", "fmul v1.4s, v21.4s, v17.4s",
            "fmla v0.4s, v22.4s, v18.4s", "fmla v1.4s, v23.4s, v19.4s",
            "fadd v0.4s, v0.4s, v1.4s", "faddp v0.4s, v0.4s, v0.4s",
            "faddp {sum:s}, v0.2s",
            low=in(reg)low, high=in(reg)high, x=in(reg)x, s=in(reg)(0-shift),
            u=in(reg)(0-upper), mask=in(reg)mask, scale=in(vreg)scale,
            min=in(vreg)min, sum=out(vreg)v,
            out("v0") _, out("v1") _, out("v2") _, out("v3") _, out("v4") _, out("v5") _,
            out("v16") _, out("v17") _, out("v18") _, out("v19") _,
            out("v20") _, out("v21") _, out("v22") _, out("v23") _,
            options(nostack,readonly,preserves_flags)
        );
    }
    v
}

fn k_product(block: u64, kind: u64, x: u64) -> f32 {
    let mut total = 0.0f32;
    let mut group = 0u64;
    if kind == 14 {
        let factor = half(block + 208);
        while group < 16 {
            let lo = block + 64 * (group >> 3) + 16 * (group & 3);
            let hi = block + 128 + 32 * (group >> 3) + 16 * (group & 1);
            let scale = signed(byte(block + 192 + group)) * factor;
            total = total
                + k16(
                    lo,
                    hi,
                    group & 4,
                    group & 6,
                    3,
                    scale,
                    32.0 * scale,
                    x + 64 * group,
                );
            group = group + 1;
        }
    } else {
        let d = half(block);
        let min = half(block + 2);
        let start = if kind == 12 { 16u64 } else { 48u64 };
        let mask = if kind == 12 { 0u64 } else { 1u64 };
        while group < 8 {
            let p = block + 4 + (group & 3);
            let a = byte(p);
            let b = byte(p + 4);
            let c = byte(p + 8);
            let factor = if group < 4 {
                a & 63
            } else {
                (c & 15) | ((a >> 6) << 4)
            };
            let base = if group < 4 {
                b & 63
            } else {
                (c >> 4) | ((b >> 6) << 4)
            };
            let scale = d * (factor as f32);
            let offset = min * (base as f32);
            let lo = block + start + 32 * (group >> 1);
            let hi = block + 16;
            let s = 4 * (group & 1);
            let v = x + 128 * group;
            total = total
                + k16(lo, hi, s, group, mask, scale, offset, v)
                + k16(lo + 16, hi + 16, s, group, mask, scale, offset, v + 64);
            group = group + 1;
        }
    }
    total
}

pub(crate) fn product(a: u64, kind: u64, x: u64, n: u64) -> f32 {
    if kind == 0 {
        return dot(a, x, n);
    }
    let mut total = 0.0f32;
    let mut j = 0u64;
    if kind == 2 || kind == 8 {
        let mut block = a;
        while j < n {
            let sum = block_product(block + 2, x + 4 * j, kind == 2);
            total = total + sum * half(block);
            block = block + if kind == 2 { 18 } else { 34 };
            j = j + 32;
        }
    } else if kind >= 12 {
        let stride = if kind == 14 {
            210u64
        } else if kind == 13 {
            176u64
        } else {
            144u64
        };
        while j < n {
            total = total + k_product(a + stride * (j >> 8), kind, x + 4 * j);
            j = j + 256;
        }
    } else {
        while j < n {
            total = total + half(a + 2 * j) * get(x + 4 * j);
            j = j + 1;
        }
    }
    total
}
fn matrix(slot: u64, n: u64, rows: u64, x: u64, out: u64) {
    crate::parallel::calculate(word(slot), word(slot + 8), n, rows, x, out, word(slot + 16));
}
fn norm(m: &Model, x: u64, slot: u64, out: u64) {
    let scale = 1.0 / sqrt(m.eps + dot(x, x, m.d) / (m.d as f32));
    let ptr = word(slot);
    let kind = word(slot + 8);
    let mut i = 0u64;
    while i < m.d {
        set(out + 4 * i, get(x + 4 * i) * scale * coeff(ptr, kind, i));
        i = i + 1;
    }
}
fn add(x: u64, y: u64, n: u64) {
    let mut j = 0u64;
    while j < n {
        set(x + 4 * j, get(x + 4 * j) + get(y + 4 * j));
        j = j + 1;
    }
}
fn log_base(mut x: f32) -> f32 {
    let mut offset = 0.0f32;
    while x >= 2.0 {
        offset = offset + 0.69314718056;
        x = x * 0.5;
    }
    let v = (x - 1.0) / (x + 1.0);
    let v2 = v * v;
    offset
        + 2.0
            * v
            * (1.0
                + v2 * (1.0 / 3.0
                    + v2 * (1.0 / 5.0 + v2 * (1.0 / 7.0 + v2 * (1.0 / 9.0 + v2 / 11.0)))))
}
// Compute sine and cosine once per position. Limit the angle to keep the series
// stable for longer prompts.
fn angles(m: &Model, t: u64, table: u64) {
    let step = log_base(m.theta) / (m.width as f32);
    let mut i = 0u64;
    while i < m.width {
        let z = (t as f32) * exp_neg(0.0 - step * (i as f32));
        let turns = (z * 0.15915494309 + 0.5) as u64;
        let mut a = z - (turns as f32) * 6.28318530718;
        let mut sign = 1.0f32;
        if a > 1.570796327 {
            a = 3.141592654 - a;
            sign = 0.0 - 1.0;
        } else if a < 0.0 - 1.570796327 {
            a = 0.0 - 3.141592654 - a;
            sign = 0.0 - 1.0;
        }
        let y = a * a;
        let s = a
            * (1.0
                - y * (1.0 / 6.0
                    - y * (1.0 / 120.0
                        - y * (1.0 / 5040.0 - y * (1.0 / 362880.0 - y / 39916800.0)))));
        let c = 1.0
            - y * (0.5
                - y * (1.0 / 24.0
                    - y * (1.0 / 720.0
                        - y * (1.0 / 40320.0 - y * (1.0 / 3628800.0 - y / 479001600.0)))));
        set(table + 4 * i, c * sign);
        set(table + 4 * i + 4, s);
        i = i + 2;
    }
}
fn rotate(m: &Model, table: u64, ptr: u64, heads: u64) {
    let mut h = 0u64;
    while h < heads {
        let p = ptr + 4 * h * m.width;
        let mut i = 0u64;
        while i < m.width {
            let x = get(p + 4 * i);
            let y = get(p + 4 * i + 4);
            let c = get(table + 4 * i);
            let s = get(table + 4 * i + 4);
            set(p + 4 * i, x * c - y * s);
            set(p + 4 * i + 4, x * s + y * c);
            i = i + 2;
        }
        h = h + 1;
    }
}
fn attend(m: &Model, t: u64, q: u64, key: u64, value: u64, scores: u64, mix: u64) {
    let mut h = 0u64;
    let shared = quotient(m.heads, m.groups);
    let stride = m.kv * 4;
    let width = m.width;
    let scale = 1.0 / sqrt(width as f32);
    while h < m.heads {
        let offset = quotient(h, shared) * width * 4;
        let mut top = 0.0f32;
        let mut i = 0u64;
        while i <= t {
            let s = dot(q + h * width * 4, key + offset + i * stride, width) * scale;
            if i == 0 || s > top {
                top = s;
            }
            set(scores + i * 4, s);
            i = i + 1;
        }
        i = 0;
        let mut sum = 0.0f32;
        while i <= t {
            let v = exp_neg(get(scores + i * 4) - top);
            set(scores + i * 4, v);
            sum = sum + v;
            i = i + 1;
        }
        let mut j = 0u64;
        while j < width {
            let mut y = 0.0f32;
            i = 0;
            while i <= t {
                y = y + get(scores + i * 4) * get(value + offset + i * stride + 4 * j);
                i = i + 1;
            }
            set(mix + (h * width + j) * 4, y / sum);
            j = j + 1;
        }
        h = h + 1;
    }
}

pub(super) fn step(m: &Model, id: u64, t: u64, predict: bool) -> u64 {
    let d = m.d;
    let h = m.h;
    let x = m.scratch;
    let y = x + 4 * d;
    let q = y + 4 * d;
    let mix = q + 4 * d;
    let gate = mix + 4 * d;
    let up = gate + 4 * h;
    let scores = up + 4 * h;
    let table = scores + 4 * MAX_TOKENS;
    let cache = table + 8 * m.width;
    let span = 4 * m.context * m.kv;
    let start = word(m.table) + id * word(m.table + 16);
    let ty = word(m.table + 8);
    let mut j = 0u64;
    while j < d {
        set(x + 4 * j, coeff(start, ty, j));
        j = j + 1;
    }
    angles(m, t, table);
    let mut b = 0u64;
    while b < m.blocks {
        let p = m.table + 32 * (3 + 9 * b);
        let keys = cache + 2 * b * span;
        let values = keys + span;
        let at = t * m.kv * 4;
        norm(m, x, p, y);
        matrix(p + 64, d, m.kv, y, keys + at);
        matrix(p + 96, d, m.kv, y, values + at);
        rotate(m, table, keys + at, m.groups);
        if !predict && b + 1 == m.blocks {
            return 0;
        }
        matrix(p + 32, d, d, y, q);
        rotate(m, table, q, m.heads);
        attend(m, t, q, keys, values, scores, mix);
        matrix(p + 128, d, d, mix, y);
        add(x, y, d);
        norm(m, x, p + 160, y);
        matrix(p + 192, d, h, y, gate);
        matrix(p + 224, d, h, y, up);
        j = 0;
        while j < h {
            let a = get(gate + 4 * j);
            let s = if a < 0.0 {
                let e = exp_neg(a);
                a * e / (1.0 + e)
            } else {
                a / (1.0 + exp_neg(0.0 - a))
            };
            set(gate + 4 * j, s * get(up + 4 * j));
            j = j + 1;
        }
        matrix(p + 256, h, d, gate, y);
        add(x, y, d);
        b = b + 1;
    }
    norm(m, x, m.table + 32, y);
    let out = if word(m.table + 80) == 0 {
        m.table
    } else {
        m.table + 64
    };
    if m.script {
        // Restrict the continuation to seven complete SentencePiece tokens.
        // Return a one-byte plan ID, never a vocabulary ID or arbitrary text.
        let mut i = 0u64;
        let mut best = 0u64;
        let mut score = 0.0f32;
        while i < 7 {
            let token = match i {
                0 => b"\xe2\x96\x81Track\0" as *const _ as u64,
                1 => b"\xe2\x96\x81Down\0" as *const _ as u64,
                2 => b"\xe2\x96\x81Switch\0" as *const _ as u64,
                3 => b"\xe2\x96\x81Alert\0" as *const _ as u64,
                4 => b"\xe2\x96\x81Report\0" as *const _ as u64,
                5 => b"\xe2\x96\x81Share\0" as *const _ as u64,
                _ => b"\xe2\x96\x81Other\0" as *const _ as u64,
            };
            let mut n = 0u64;
            while byte(token + n) != 0 {
                n = n + 1;
            }
            let id = tokens::lookup(m, token, n, false);
            if id >= m.vocab {
                return NONE;
            }
            let value = product(word(out) + word(out + 16) * id, word(out + 8), y, d);
            if !(value > 0.0 - 1.0e30 && value < 1.0e30) {
                return NONE;
            }
            if i == 0 || value > score {
                score = value;
                best = i + 49;
            } else if value == score {
                best = NONE;
            }
            i = i + 1;
        }
        best
    } else if m.vote {
        // Compare only two single-token continuations of the question.
        // Decoding free-form text would give no useful authority here.
        let yes = tokens::lookup(m, b"\xe2\x96\x81Yes" as *const _ as u64, 6, false);
        let no = tokens::lookup(m, b"\xe2\x96\x81No" as *const _ as u64, 5, false);
        if yes >= m.vocab || no >= m.vocab {
            return NONE;
        }
        let stride = word(out + 16);
        let a = product(word(out) + stride * yes, word(out + 8), y, d);
        let b = product(word(out) + stride * no, word(out + 8), y, d);
        if a > b + 0.25 {
            89
        } else {
            78
        }
    } else {
        crate::parallel::calculate(word(out), word(out + 8), d, m.vocab, y, 0, word(out + 16))
    }
}
