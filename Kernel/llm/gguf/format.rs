//! Begrenzter Leser für nicht ausgerichtete Metadaten und Tensorbeschreibungen.
//! Vor Zugriff auf Nutzdaten werden Formen und Dateibereiche geprüft.
use super::*;
struct Reader {
    at: u64,
    end: u64,
    good: bool,
}
impl Reader {
    fn take(&mut self, n: u64) -> u64 {
        if !self.good || n > self.end - self.at {
            self.good = false;
            return 0;
        }
        let old = self.at;
        self.at = old + n;
        old
    }
    fn u32(&mut self) -> u64 {
        let p = self.take(4);
        if p == 0 {
            0
        } else {
            scalar(p)
        }
    }
    fn u64(&mut self) -> u64 {
        let p = self.take(8);
        if p == 0 {
            0
        } else {
            wide(p)
        }
    }
    fn string(&mut self) -> u64 {
        let n = self.u64();
        self.take(n)
    }
}
fn size(kind: u64) -> u64 {
    match kind {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4 | 5 | 6 => 4,
        10 | 11 | 12 => 8,
        _ => 0,
    }
}
macro_rules! name {
    ($a:expr,$n:expr,$b:literal) => {
        same($a, $n, $b as *const _ as u64)
    };
}
// Vor dem Aufbau des Vokabulars dient der gleiche Speicher als Menge
// der bereits gelesenen Schlüssel. Kein Überschreiben früherer Angaben.
fn unique(table: u64, a: u64, n: u64) -> bool {
    let mut hash = 0u64;
    let mut i = 0u64;
    while i < n {
        let c = byte(a + i);
        if c < 33 || c > 126 {
            return false;
        }
        hash = hash * 65599 + c;
        i = i + 1;
    }
    i = 0;
    while i < 128 {
        let p = table + 8 * ((hash + i) & 8191);
        let b = word(p);
        if b == 0 {
            store(p, a);
            return true;
        }
        if wide(b - 8) == n {
            let mut j = 0u64;
            while j < n && byte(b + j) == byte(a + j) {
                j = j + 1;
            }
            if j == n {
                return false;
            }
        }
        i = i + 1;
    }
    false
}

fn metadata(m: &mut Model, r: &mut Reader, count: u64) -> bool {
    let mut arch = false;
    let mut spm = false;
    let mut scores = 0u64;
    let mut types = 0u64;
    let mut i = 0u64;
    while i < 8192 {
        store(m.work + HASH + i * 8, 0);
        i = i + 1;
    }
    i = 0;
    while i < count {
        let a = r.string();
        if !r.good {
            return false;
        }
        let n = r.at - a;
        if n == 0 || n > 65535 || !unique(m.work + HASH, a, n) {
            return false;
        }
        let kind = r.u32();
        let mut v = 0u64;
        let mut len = 0u64;
        let mut subtype = 0u64;
        if kind == 8 {
            v = r.string();
            len = r.at - v;
        } else if kind == 9 {
            subtype = r.u32();
            len = r.u64();
            if len > 1048576 {
                return false;
            }
            v = r.at;
            if subtype == 8 {
                let mut j = 0u64;
                while j < len {
                    let s = r.string();
                    if !r.good || r.at - s > 1048576 {
                        return false;
                    }
                    j = j + 1;
                }
            } else {
                let width = size(subtype);
                if width == 0 {
                    return false;
                }
                r.take(width * len);
            }
        } else {
            let width = size(kind);
            if width == 0 {
                return false;
            }
            let ptr = r.take(width);
            if !r.good {
                return false;
            }
            if width == 1 {
                v = byte(ptr);
            }
            if width == 4 {
                v = scalar(ptr);
            }
        }
        if !r.good {
            return false;
        }
        macro_rules! key {
            ($s:literal) => {
                name!(a, n, $s)
            };
        }
        macro_rules! number {
            ($field:ident) => {{
                if kind != 4 || v == 0 {
                    return false;
                }
                m.$field = v;
            }};
        }
        if key!(b"general.architecture\0") {
            if arch || kind != 8 || !name!(v, len, b"llama\0") {
                return false;
            }
            arch = true;
        } else if key!(b"general.alignment\0") {
            number!(align);
        } else if key!(b"llama.embedding_length\0") {
            number!(d);
        } else if key!(b"llama.context_length\0") {
            number!(context);
        } else if key!(b"llama.feed_forward_length\0") {
            number!(h);
        } else if key!(b"llama.block_count\0") {
            number!(blocks);
        } else if key!(b"llama.attention.head_count\0") {
            number!(heads);
        } else if key!(b"llama.attention.head_count_kv\0") {
            number!(groups);
        } else if key!(b"llama.attention.key_length\0") {
            number!(key_size);
        } else if key!(b"llama.attention.value_length\0") {
            number!(value_size);
        } else if key!(b"llama.rope.dimension_count\0") {
            number!(rope);
        } else if key!(b"llama.rope.freq_base\0") {
            if kind != 6 {
                return false;
            }
            m.theta = as_float(v);
        } else if key!(b"llama.attention.layer_norm_rms_epsilon\0") {
            if kind != 6 {
                return false;
            }
            m.eps = as_float(v);
        } else if key!(b"llama.rope.scaling.type\0") {
            if kind != 8 || !name!(v, len, b"none\0") {
                return false;
            }
        } else if key!(b"tokenizer.ggml.add_eos_token\0") {
            if kind != 7 || v != 0 {
                return false;
            }
        } else if key!(b"llama.expert_count\0")
            || key!(b"llama.attention.sliding_window\0")
            || key!(b"llama.rope.scale_linear\0")
        {
            return false;
        } else if key!(b"tokenizer.ggml.model\0") {
            if spm || kind != 8 || !name!(v, len, b"llama\0") {
                return false;
            }
            spm = true;
        } else if key!(b"tokenizer.ggml.tokens\0") {
            if kind != 9 || subtype != 8 || m.vocab != 0 || len < 3 || len > 131072 {
                return false;
            }
            m.vocab = len;
            let mut j = 0u64;
            while j < len {
                let nr = wide(v);
                if nr > 4096 {
                    return false;
                }
                store(m.work + INDEX + 8 * j, v);
                v = v + 8 + nr;
                j = j + 1;
            }
        } else if key!(b"tokenizer.ggml.merges\0") {
            if kind != 9 || subtype != 8 || len > 131072 || m.merges != 0 {
                return false;
            }
            m.merges = v;
            m.merge_count = len;
        } else if key!(b"tokenizer.ggml.scores\0") {
            if kind != 9 || subtype != 6 || len == 0 || scores != 0 {
                return false;
            }
            m.scores = v;
            scores = len;
        } else if key!(b"tokenizer.ggml.token_type\0") {
            if kind != 9 || (subtype != 5 && subtype != 4) || len == 0 || types != 0 {
                return false;
            }
            m.types = v;
            types = len;
        } else if key!(b"tokenizer.ggml.bos_token_id\0") {
            if kind != 4 {
                return false;
            }
            m.bos = v;
        } else if key!(b"tokenizer.ggml.eos_token_id\0") {
            if kind != 4 {
                return false;
            }
            m.eos = v;
        } else if key!(b"tokenizer.ggml.add_bos_token\0") {
            if kind != 7 || v > 1 {
                return false;
            }
            m.add_bos = v != 0;
        } else if key!(b"tokenizer.ggml.add_space_prefix\0") {
            if kind != 7 || v > 1 {
                return false;
            }
            m.prefix = v != 0;
        }
        i = i + 1;
    }
    if m.groups == 0 {
        m.groups = m.heads;
    }
    if !arch
        || !spm
        || m.d == 0
        || m.d > 16384
        || m.h == 0
        || m.h > 65536
        || m.blocks == 0
        || m.blocks > 128
        || m.heads == 0
        || m.heads > 256
        || m.groups > m.heads
        || m.context < 2
        || m.vocab < 3
        || m.bos >= m.vocab
        || m.eos >= m.vocab
        || scores != m.vocab
        || (types != 0 && types != m.vocab)
        || m.align < 8
        || m.align > 65536
        || m.align & (m.align - 1) != 0
        || !(m.theta >= 2.0 && m.theta <= 1000000000.0 && m.eps > 0.0 && m.eps <= 1.0)
    {
        return false;
    }
    m.width = quotient(m.d, m.heads);
    m.kv = m.width * m.groups;
    if m.context > MAX_TOKENS {
        m.context = MAX_TOKENS;
    }
    m.width >= 2
        && m.width <= 512
        && m.width & 1 == 0
        && m.width * m.heads == m.d
        && (m.rope == 0 || m.rope == m.width)
        && (m.key_size == 0 || m.key_size == m.width)
        && (m.value_size == 0 || m.value_size == m.width)
        && quotient(m.heads, m.groups) * m.groups == m.heads
}

fn slot(m: &Model, a: u64, n: u64, cols: u64, rows: u64, rank: u64) -> u64 {
    if name!(a, n, b"token_embd.weight\0") || name!(a, n, b"output.weight\0") {
        if rank != 2 || cols != m.d || rows != m.vocab {
            return NONE;
        }
        return if byte(a) == 116 { 0 } else { 2 };
    }
    if name!(a, n, b"output_norm.weight\0") && rank == 1 && cols == m.d {
        return 1;
    }
    if n < 8 || !name!(a, 4, b"blk.\0") {
        return NONE;
    }
    let mut i = 4u64;
    let mut layer = 0u64;
    while i < n && byte(a + i) >= 48 && byte(a + i) <= 57 {
        layer = layer * 10 + byte(a + i) - 48;
        if layer >= m.blocks {
            return NONE;
        }
        i = i + 1;
    }
    if i == 4 || i >= n || byte(a + i) != 46 {
        return NONE;
    }
    i = i + 1;
    macro_rules! tail {
        ($s:literal) => {
            name!(a + i, n - i, $s)
        };
    }
    let id = 3 + 9 * layer;
    if rank == 1 && cols == m.d {
        if tail!(b"attn_norm.weight\0") {
            return id;
        }
        if tail!(b"ffn_norm.weight\0") {
            return id + 5;
        }
    }
    if rank != 2 {
        return NONE;
    }
    if cols == m.d && rows == m.d {
        if tail!(b"attn_q.weight\0") {
            return id + 1;
        }
        if tail!(b"attn_output.weight\0") {
            return id + 4;
        }
    }
    if cols == m.d && rows == m.kv {
        if tail!(b"attn_k.weight\0") {
            return id + 2;
        }
        if tail!(b"attn_v.weight\0") {
            return id + 3;
        }
    }
    if cols == m.d && rows == m.h {
        if tail!(b"ffn_gate.weight\0") {
            return id + 6;
        }
        if tail!(b"ffn_up.weight\0") {
            return id + 7;
        }
    }
    if cols == m.h && rows == m.d && tail!(b"ffn_down.weight\0") {
        return id + 8;
    }
    NONE
}
pub(super) fn load(m: &mut Model, base: u64, bytes: u64) -> bool {
    let count = word(base + 8);
    let meta = word(base + 16);
    let mut r = Reader {
        at: base + 24,
        end: base + bytes,
        good: true,
    };
    if count > 1155 || meta > 4096 || !metadata(m, &mut r, meta) {
        return false;
    }
    let slots = 3 + 9 * m.blocks;
    if count != slots && count + 1 != slots {
        return false;
    }
    let mut i = 0u64;
    while i < slots {
        store(m.table + 32 * i + 16, 0);
        i = i + 1;
    }
    i = 0;
    while i < count {
        let a = r.string();
        if !r.good {
            return false;
        }
        let n = r.at - a;
        let rank = r.u32();
        if n == 0 || n > 64 || (rank != 1 && rank != 2) {
            return false;
        }
        let cols = r.u64();
        let rows = if rank == 2 { r.u64() } else { 1 };
        let ty = r.u32();
        let offset = r.u64();
        if !r.good || offset >= bytes || offset & (m.align - 1) != 0 {
            return false;
        }
        let index = slot(m, a, n, cols, rows, rank);
        if index == NONE {
            return false;
        }
        let p = m.table + index * 32;
        if word(p + 16) != 0 {
            return false;
        }
        let stride = match ty {
            0 => cols * 4,
            1 => cols * 2,
            2 if cols & 31 == 0 => (cols >> 5) * 18,
            8 if cols & 31 == 0 => (cols >> 5) * 34,
            12 if cols & 255 == 0 => (cols >> 8) * 144,
            13 if cols & 255 == 0 => (cols >> 8) * 176,
            14 if cols & 255 == 0 => (cols >> 8) * 210,
            _ => return false,
        };
        if rank == 1 && ty > 1 {
            return false;
        }
        store(p, offset);
        store(p + 8, ty);
        store(p + 16, stride);
        store(p + 24, offset + rows * stride);
        i = i + 1;
    }
    let begin = (r.at - base + m.align - 1) & (0 - (m.align));
    if begin > bytes {
        return false;
    }
    i = 0;
    while i < slots {
        let p = m.table + 32 * i;
        if word(p + 16) == 0 {
            if i != 2 {
                return false;
            }
        } else {
            if word(p + 24) > bytes - begin {
                return false;
            }
            let start = base + begin + word(p);
            let end = base + begin + word(p + 24);
            let mut j = 0u64;
            while j < i {
                let q = m.table + 32 * j;
                if word(q + 16) != 0 && start < word(q + 24) && end > word(q) {
                    return false;
                }
                j = j + 1;
            }
            store(p, start);
            store(p + 24, end);
        }
        i = i + 1;
    }
    true
}
