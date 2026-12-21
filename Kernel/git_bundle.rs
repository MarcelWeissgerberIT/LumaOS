//! Self-contained Git bundle v2 for a linear history of flat project trees.
//! See gitformat-pack, bundle-format, RFC 1950 and RFC 1951. SHA-1 is
//! exclusively the Git v2 object name and pack checksum, never a signature.
use crate::memory::{byte, put, read, write};
use crate::paint::div;
use crate::vault::copy;

const STRIDE: u64 = 4224;
const COMMIT: u64 = 1;
const TREE: u64 = 2;
const BLOB: u64 = 3;
const MASK: u64 = 0xffff_ffff;

fn get(p: u64) -> u64 {
    unsafe { byte(p) }
}
fn word(p: u64) -> u64 {
    unsafe { read(p) }
}
fn be32(p: u64, x: u64) {
    unsafe {
        put(p, x >> 24);
        put(p + 1, x >> 16);
        put(p + 2, x >> 8);
        put(p + 3, x);
    }
}

fn rol(x: u64, n: u64) -> u64 {
    ((x << n) | (x >> (32 - n))) & MASK
}

// RFC 3174. Generate the padding while reading each block. All inputs
// here fit in 1152 KiB, so the high half of the 64-bit bit count is zero.
fn sha1(src: u64, size: u64, out: u64, schedule: u64) {
    let padded = (size + 72) & 0xffff_ffff_ffff_ffc0;
    let mut h0 = 0x67452301u64;
    let mut h1 = 0xefcdab89u64;
    let mut h2 = 0x98badcfeu64;
    let mut h3 = 0x10325476u64;
    let mut h4 = 0xc3d2e1f0u64;
    let mut pos = 0u64;
    while pos < padded {
        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;
        let mut t = 0u64;
        while t < 80 {
            let slot = schedule + t * 8;
            let w = if t >= 16 {
                rol(
                    word(slot - 24) ^ word(slot - 64) ^ word(slot - 112) ^ word(slot - 128),
                    1,
                )
            } else if pos == padded - 4 {
                pos = pos + 4;
                size * 8
            } else {
                let mut n = 0u64;
                let end = pos + 4;
                while pos < end {
                    let ch = if pos < size {
                        get(src + pos)
                    } else if pos == size {
                        128
                    } else {
                        0
                    };
                    n = (n << 8) | ch;
                    pos = pos + 1;
                }
                n
            };
            unsafe { write(slot, w) };
            let fk = if t < 20 {
                (d ^ (b & (c ^ d))) + 0x5a827999
            } else if t < 40 {
                (b ^ c ^ d) + 0x6ed9eba1
            } else if t < 60 {
                ((b & c) | ((b | c) & d)) + 0x8f1bbcdc
            } else {
                (b ^ c ^ d) + 0xca62c1d6
            };
            let next = (rol(a, 5) + fk + e + w) & MASK;
            e = d;
            d = c;
            c = rol(b, 30);
            b = a;
            a = next;
            t = t + 1;
        }
        h0 = (h0 + a) & MASK;
        h1 = (h1 + b) & MASK;
        h2 = (h2 + c) & MASK;
        h3 = (h3 + d) & MASK;
        h4 = (h4 + e) & MASK;
    }
    be32(out, h0);
    be32(out + 4, h1);
    be32(out + 8, h2);
    be32(out + 12, h3);
    be32(out + 16, h4);
}

struct Bytes {
    pos: u64,
}
impl Bytes {
    fn push(&mut self, n: u64) {
        unsafe { put(self.pos, n) };
        self.pos = self.pos + 1;
    }
    fn append(&mut self, src: u64, len: u64) {
        copy(self.pos, src, len);
        self.pos = self.pos + len;
    }
    fn literal<const N: usize>(&mut self, text: &[u8; N]) {
        self.append(text as *const _ as u64, N as u64);
    }
    fn decimal(&mut self, n: u64) {
        let mut power = 1u64;
        while power * 10 <= n {
            power = power * 10;
        }
        let mut value = n;
        while power != 0 {
            let digit = div(value, power);
            self.push(48 + digit);
            value = value - digit * power;
            power = div(power, 10);
        }
    }
    fn hex(&mut self, oid: u64) {
        let mut i = 0u64;
        while i < 40 {
            let ch = get(oid + (i >> 1));
            let digit = if i & 1 == 0 { ch >> 4 } else { ch & 15 };
            self.push(if digit < 10 { 48 + digit } else { 87 + digit });
            i = i + 1;
        }
    }
    fn identity(&mut self, timestamp: u64) {
        self.literal(b"LumaOS <local@luma.invalid> ");
        self.decimal(timestamp);
        self.literal(b" +0000\n");
    }
    // At most 4096 bytes per object. A single final stored DEFLATE block
    // suffices. LEN/NLEN are little endian, the Adler-32 is big endian.
    fn object(&mut self, kind: u64, src: u64, size: u64) -> u64 {
        let mut header = (kind << 4) | (size & 15);
        let mut rest = size >> 4;
        while rest != 0 {
            self.push(header | 128);
            header = rest & 127;
            rest = rest >> 7;
        }
        self.push(header);
        self.literal(b"\x78\x01\x01");
        self.push(size);
        self.push(size >> 8);
        self.push(size ^ 65535);
        self.push((size ^ 65535) >> 8);
        let body = self.pos;
        let mut a = 1u64;
        let mut b = 0u64;
        let mut i = 0u64;
        while i < size {
            let ch = get(src + i);
            self.push(ch);
            a = a + ch;
            b = b + a;
            i = i + 1;
        }
        a = a - div(a, 65521) * 65521;
        b = b - div(b, 65521) * 65521;
        be32(self.pos, (b << 16) | a);
        self.pos = self.pos + 4;
        body
    }
}

fn equal(x: u64, y: u64, len: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        if get(x + i) != get(y + i) {
            return false;
        }
        i = i + 1;
    }
    true
}

struct Pack {
    data: Bytes,
    count: u64,
    work: u64,
}
impl Pack {
    fn add(&mut self, kind: u64, src: u64, len: u64, oid: u64) -> bool {
        // Git hashes the loose object header too. Only the body goes in
        // the pack. The scratch copy occupies < 4120 bytes after +1024.
        let start = self.work + 1024;
        let mut raw = Bytes { pos: start };
        if kind == BLOB {
            raw.literal(b"blob ");
        } else if kind == TREE {
            raw.literal(b"tree ");
        } else {
            raw.literal(b"commit ");
        }
        raw.decimal(len);
        raw.push(0);
        raw.append(src, len);
        sha1(start, raw.pos - start, oid, self.work);

        // A revert or rename may reuse a previous blob or tree. Compare
        // the stored bytes as well as the object ID before reusing it.
        let mut slot = self.work + 8192;
        let end = slot + self.count * 48;
        while slot < end {
            if equal(slot, oid, 20) {
                return word(slot + 24) == kind
                    && word(slot + 32) == len
                    && equal(word(slot + 40), src, len);
            }
            slot = slot + 48;
        }
        let body = self.data.object(kind, src, len);
        copy(slot, oid, 20);
        unsafe {
            write(slot + 24, kind);
            write(slot + 32, len);
            write(slot + 40, body);
        }
        self.count = self.count + 1;
        true
    }
}

fn git_prefix(p: u64) -> bool {
    (get(p) | 32) == 103 && (get(p + 1) | 32) == 105 && (get(p + 2) | 32) == 116
}

fn valid(record: u64) -> bool {
    let name = word(record + 16);
    let message = word(record + 40);
    if name == 0
        || name > 15
        || word(record + 24) > 4096
        || word(record + 32) > 253402300799
        || message == 0
        || message > 64
    {
        return false;
    }
    let p = record + 48;
    let mut i = 0u64;
    while i < name {
        let c = get(p + i);
        if c < 32 || c > 126 || c == 47 || c == 92 || c == 58 {
            return false;
        }
        i = i + 1;
    }
    // Exclude the Git metadata directory and its DOS short-name alias.
    let last = get(p + name - 1);
    if last == 46
        || last == 32
        || (name == 4 && get(p) == 46 && git_prefix(p + 1))
        || (name == 5 && git_prefix(p) && get(p + 3) == 126 && get(p + 4) == 49)
    {
        return false;
    }
    i = 0;
    while i < message {
        let c = get(record + 64 + i);
        if c < 32 || c > 126 {
            return false;
        }
        i = i + 1;
    }
    true
}

/// Caller provides exclusive, disjoint kernel buffers. Each record is
/// 4224 bytes, oldest first. dst has 256 KiB, work 64 KiB and heads
/// 40 bytes per commit. Returns zero on failure. No heap or system calls.
pub fn build(records: u64, count: u64, dst: u64, work: u64, heads: u64) -> u64 {
    build_project(records, count, dst, work, heads, 0, false)
}

// A grouped snapshot starts with its width in the first word. Files
// are sorted by raw name bytes. An imported tip is a prerequisite,
// never a fabricated root commit. Grouped calls provide 1152 KiB for
// dst, 64 KiB for work and 32*40 bytes for heads. At most 320 objects
// use the scratch directory (256 blobs, 32 trees and 32 commits).
pub fn build_project(
    records: u64,
    slots: u64,
    dst: u64,
    work: u64,
    heads: u64,
    parent: u64,
    grouped: bool,
) -> u64 {
    if slots == 0 || slots > 256 || (!grouped && slots > 32) {
        return 0;
    }
    let mut i = 0u64;
    while i < slots {
        if !valid(records + i * STRIDE) {
            return 0;
        }
        i = i + 1;
    }
    let mut header = Bytes { pos: dst };
    header.literal(b"# v2 git bundle\n");
    if parent != 0 {
        header.push(45);
        header.hex(parent);
        header.literal(b" main\n");
    }
    let branch = header.pos;
    header.pos = header.pos + 40;
    header.literal(b" refs/heads/main\n");
    let head = header.pos;
    header.pos = header.pos + 40;
    header.literal(b" HEAD\n\n");
    let start = header.pos;
    header.literal(b"PACK\x00\x00\x00\x02");
    header.pos = header.pos + 4;
    let mut pack = Pack {
        data: header,
        count: 0,
        work,
    };
    let body = work + 5376;
    let oid = work + 6144;
    // Bound including object framing, references and pack checksum:
    // 256 * 4110 + 32 * (8 * 43 + 14 + 334) + 256 < 1152 KiB.
    i = 0;
    let mut count = 0u64;
    while i < slots {
        let r = records + i * STRIDE;
        let width = if grouped { word(r) } else { 1u64 };
        if count >= 32 || width == 0 || width > 8 || width > slots - i {
            return 0;
        }
        let mut tree = Bytes { pos: body };
        let mut j = 0u64;
        while j < width {
            let f = r + j * STRIDE;
            if j > 0 && !ordered(f - STRIDE, f) {
                return 0;
            }
            if !pack.add(BLOB, f + 128, word(f + 24), oid) {
                return 0;
            }
            tree.literal(b"100644 ");
            tree.append(f + 48, word(f + 16));
            tree.push(0);
            tree.append(oid, 20);
            j = j + 1;
        }
        if !pack.add(TREE, body, tree.pos - body, oid) {
            return 0;
        }
        let current = heads + count * 40;
        let mut commit = Bytes { pos: body };
        commit.literal(b"tree ");
        commit.hex(oid);
        commit.push(10);
        if i != 0 {
            commit.literal(b"parent ");
            commit.append(current - 40, 40);
            commit.push(10);
        }
        if i == 0 && parent != 0 {
            commit.literal(b"parent ");
            commit.hex(parent);
            commit.push(10);
        }
        commit.literal(b"author ");
        commit.identity(word(r + 32));
        commit.literal(b"committer ");
        commit.identity(word(r + 32));
        commit.push(10);
        commit.append(r + 64, word(r + 40));
        commit.push(10);
        if !pack.add(COMMIT, body, commit.pos - body, oid) {
            return 0;
        }
        let mut id = Bytes { pos: current };
        id.hex(oid);
        i = i + width;
        count = count + 1;
    }
    let latest = heads + (count - 1) * 40;
    copy(branch, latest, 40);
    copy(head, latest, 40);
    be32(start + 8, pack.count);
    let end = pack.data.pos;
    sha1(start, end - start, end, work);
    end + 20 - dst
}

// Git sorts regular-file names as byte strings, shorter prefix first.
pub fn ordered(a: u64, b: u64) -> bool {
    let n = word(a + 16);
    let m = word(b + 16);
    let mut i = 0u64;
    while i < n && i < m {
        let x = get(a + 48 + i);
        let y = get(b + 48 + i);
        if x != y {
            return x < y;
        }
        i = i + 1;
    }
    n < m
}
