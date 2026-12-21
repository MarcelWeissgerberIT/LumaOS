//! A private file snapshot for one command in the offline shell guest.
use super::*;
const IMAGE_BASE: u64 = 0x1f0000000;
const MAX_SIZE: u64 = 34 << 20;
const HEADER: u64 = 4608;
const SIZE: u64 = BASE + 160;
const USED_OUT: u64 = BASE + 168;
const CHANGE: u64 = BASE + 176;
const CHANGED_LEN: u64 = BASE + 184;
const MAX_OUTPUT: u64 = 262144;

pub(super) fn init() -> bool {
    w(CHANGE, 0);
    w(USED_OUT, 0);
    let count = r(IMAGE_BASE + 8);
    let size = r(IMAGE_BASE + 24);
    if r(IMAGE_BASE) != 0x4c554d4154524531
        || count > 1024
        || r(IMAGE_BASE + 16) > 1
        || size > MAX_SIZE
        || size < HEADER + count * 256
    {
        return false;
    }
    w(SIZE, size);
    crate::pulse_ram::allocate(((size + 4095) >> 12) << 12);
    true
}
pub(in super::super) fn batch_call(nr: u64, t: u64, a: u64, b: u64, c: u64) -> u64 {
    if nr == 1000 {
        if c >= r(SIZE) {
            return 0;
        }
        let remaining = r(SIZE) - c;
        let n = if b < remaining { b } else { remaining };
        return if abi::transfer(t, a, IMAGE_BASE + c, n, true) {
            n
        } else {
            error(14)
        };
    }
    // Only a fixed index crosses this channel. User paths stay private. The
    // launcher may inspect text only after exit status 0.
    if nr != 1001
        || a >= r(IMAGE_BASE + 8)
        || r(CHANGE) != 0
        || c > 65536
        || r(IMAGE_BASE + HEADER + 256 * a + 24) != 1
    {
        return error(13);
    }
    if !abi::transfer(t, b, BUFFER, c, false) {
        return error(14);
    }
    w(CHANGE, a + 1);
    w(CHANGED_LEN, c);
    c
}

pub(in super::super) fn batch_output(src: u64, n: u64) -> bool {
    if n > MAX_OUTPUT - r(USED_OUT) {
        return false;
    }
    w(USED_OUT, r(USED_OUT) + n);
    let mut i = 0u64;
    while i < n {
        say!(b"LUMA OUT \0");
        let end = i + 1024;
        while i < n && i < end {
            let b = get(src + i);
            nibble(b >> 4);
            nibble(b & 15);
            i = i + 1;
        }
        crate::newline();
    }
    true
}

pub(super) fn export() -> u64 {
    if r(CHANGE) != 0 {
        frames(r(CHANGE) - 1, r(CHANGED_LEN));
    }
    0
}
pub(super) fn reset() {
    let size = r(SIZE);
    if size <= MAX_SIZE {
        vault::clear(IMAGE_BASE, size);
    }
}
