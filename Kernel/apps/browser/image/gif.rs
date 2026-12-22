//! Single-frame GIF87a and GIF89a. Sub-blocks form one continuous LZW
//! stream. The dictionary, reconstruction stack and index raster are
//! independent of the final image and cannot grow with the stream.
use super::{be16, byte, get, le16, put, rgba, set, valid_size};

const PREFIX: u64 = 262144;
const REVERSE: u64 = PREFIX + 4096 * 8;
const INDICES: u64 = REVERSE + 4096;
const NONE: u64 = 4096;

// Returns the byte after the sub-block terminator, or zero. Passing a
// null destination discards metadata. Each input byte is copied at most
// once so the payload cannot exceed the 256 KiB source cap.
fn blocks(mut p: u64, end: u64, dst: u64, written: &mut u64) -> u64 {
    *written = 0;
    while p < end {
        let n = byte(p);
        p = p + 1;
        if n == 0 {
            return p;
        }
        if n > end - p {
            return 0;
        }
        if dst != 0 {
            let mut i = 0u64;
            while i < n {
                put(dst + *written + i, byte(p + i));
                i = i + 1;
            }
        }
        *written = *written + n;
        p = p + n;
    }
    0
}

fn unpack(work: u64, n: u64, min_bits: u64, length: u64) -> bool {
    let clear = 1u64 << min_bits;
    let stop = clear + 1;
    let mut next = stop + 1;
    let mut width = min_bits + 1;
    let mut p = work;
    let mut bits = 0u64;
    let mut count = 0u64;
    let mut previous = NONE;
    let mut first = 0u64;
    let mut written = 0u64;
    let mut initial = true;
    loop {
        while count < width {
            if p == work + n {
                return false;
            }
            bits = bits | (byte(p) << count);
            p = p + 1;
            count = count + 8;
        }
        let code = bits & ((1u64 << width) - 1);
        bits = bits >> width;
        count = count - width;
        if code == clear {
            initial = false;
            next = stop + 1;
            width = min_bits + 1;
            previous = NONE;
            continue;
        }
        if code == stop {
            return written == length && p == work + n;
        }
        if initial || code > next || (previous == NONE && code >= clear) {
            return false;
        }
        let mut depth = 0u64;
        let mut node = code;
        // A code naming the entry currently being defined denotes the
        // previous string followed by its own first character.
        if code == next {
            put(work + REVERSE, first);
            depth = 1;
            node = previous;
        }
        while node >= clear {
            if node <= stop || node >= next || depth >= 4095 {
                return false;
            }
            let entry = get(work + PREFIX + node * 8);
            put(work + REVERSE + depth, entry & 255);
            depth = depth + 1;
            node = entry >> 8;
        }
        if written + depth >= length {
            return false;
        }
        first = node;
        put(work + INDICES + written, first);
        written = written + 1;
        while depth > 0 {
            depth = depth - 1;
            put(work + INDICES + written, byte(work + REVERSE + depth));
            written = written + 1;
        }
        if previous != NONE && next < 4096 {
            set(work + PREFIX + 8 * next, (previous << 8) | first);
            next = next + 1;
            if next == 1u64 << width && width < 12 {
                width = width + 1;
            }
        }
        previous = code;
    }
}

struct Palette {
    p: u64,
    count: u64,
}
impl Palette {
    fn read(&mut self, flags: u64, p: u64, end: u64) -> u64 {
        if flags & 128 == 0 {
            return p;
        }
        let n = 2u64 << (flags & 7);
        if n * 3 > end - p {
            return 0;
        }
        self.p = p;
        self.count = n;
        p + n * 3
    }
    fn color(&self, dst: u64, index: u64) {
        let p = self.p + index * 3;
        rgba(dst, byte(p), byte(p + 1), byte(p + 2), 255);
    }
}

pub(super) fn decode(src: u64, n: u64, dst: u64, work: u64) -> u64 {
    if n < 14 || (be16(src + 4) != 0x3761 && be16(src + 4) != 0x3961) {
        return 0;
    }
    let width = le16(src + 6);
    let height = le16(src + 8);
    if !valid_size(width, height) {
        return 0;
    }
    let end = src + n;
    let mut colors = Palette { p: 0, count: 0 };
    let mut p = colors.read(byte(src + 10), src + 13, end);
    if p == 0 {
        return 0;
    }
    let mut transparent = NONE;
    let mut seen = false;
    let mut control = false;
    let mut size = 0u64;
    while p < end {
        let tag = byte(p);
        p = p + 1;
        if tag == 59 {
            if !seen || p != end || control {
                return 0;
            }
            return width | (height << 16);
        }
        if tag == 33 {
            if p == end {
                return 0;
            }
            let kind = byte(p);
            p = p + 1;
            if kind == 249 {
                if control
                    || end - p < 6
                    || byte(p) != 4
                    || byte(p + 5) != 0
                    || byte(p + 1) & 0xe0 != 0
                {
                    return 0;
                }
                control = true;
                if byte(p + 1) & 1 != 0 {
                    transparent = byte(p + 4);
                }
                p = p + 6;
            } else if kind == 254 || kind == 255 {
                p = blocks(p, end, 0, &mut size);
                if p == 0 {
                    return 0;
                }
            } else {
                return 0;
            }
            continue;
        }
        if tag != 44 || seen || end - p < 9 {
            return 0;
        }
        seen = true;
        control = false;
        let left = le16(p);
        let top = le16(p + 2);
        let w = le16(p + 4);
        let h = le16(p + 6);
        let flags = byte(p + 8);
        if w == 0 || h == 0 || left + w > width || top + h > height || flags & 24 != 0 {
            return 0;
        }
        // Clear all canvas pixels outside the descriptor before replacing
        // the optional global palette with the image's own palette.
        let bg = byte(src + 11);
        let mut i = 0u64;
        while i < width * height {
            if transparent == NONE && bg < colors.count {
                colors.color(dst + 4 * i, bg);
            } else {
                rgba(dst + 4 * i, 0, 0, 0, 0);
            }
            i = i + 1;
        }
        p = colors.read(flags, p + 9, end);
        if p == 0
            || p == end
            || colors.count == 0
            || (transparent != NONE && transparent >= colors.count)
        {
            return 0;
        }
        let min_bits = byte(p);
        if min_bits < 2 || min_bits > 8 {
            return 0;
        }
        p = blocks(p + 1, end, work, &mut size);
        if p == 0 || !unpack(work, size, min_bits, w * h) {
            return 0;
        }
        let mut index = work + INDICES;
        let interlace = flags & 64 != 0;
        let mut pass = 0u64;
        while pass < if interlace { 4 } else { 1 } {
            let mut y = if pass == 0 { 0 } else { 8u64 >> pass };
            let dy = if !interlace {
                1
            } else if pass == 0 {
                8
            } else {
                16u64 >> pass
            };
            while y < h {
                let mut x = 0u64;
                while x < w {
                    let c = byte(index);
                    if c >= colors.count {
                        return 0;
                    }
                    if c != transparent {
                        colors.color(dst + 4 * ((top + y) * width + left + x), c);
                    }
                    index = index + 1;
                    x = x + 1;
                }
                y = y + dy;
            }
            pass = pass + 1;
        }
    }
    0
}
