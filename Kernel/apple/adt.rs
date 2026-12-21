//! Validate the entire Apple Device Tree before accessing any device. Lengths
//! are little-endian. Read one byte at a time because 64-bit fields can begin at
//! four-byte boundaries.
pub fn byte(a: u64) -> u64 {
    unsafe { crate::phys::byte(a) }
}
pub fn cell(a: u64) -> u64 {
    byte(a) | (byte(a + 1) << 8) | (byte(a + 2) << 16) | (byte(a + 3) << 24)
}
pub fn wide(a: u64) -> u64 {
    cell(a) | (cell(a + 4) << 32)
}
pub fn length(prop: u64) -> u64 {
    if prop == 0 {
        0
    } else {
        cell(prop + 32) & 0x7fffffff
    }
}
pub fn value(prop: u64) -> u64 {
    if prop == 0 {
        0
    } else {
        prop + 36
    }
}
pub fn next(p: u64) -> u64 {
    p + 36 + ((length(p) + 3) & 0xfffffffc)
}
fn equal(a: u64, b: u64, limit: u64) -> bool {
    let mut i = 0u64;
    while i < limit {
        let c = byte(a + i);
        if byte(b + i) != c {
            return false;
        }
        if c == 0 {
            return true;
        }
        i = i + 1;
    }
    false
}
pub fn property(node: u64, key: u64) -> u64 {
    if node == 0 {
        return 0;
    }
    let mut p = node + 8;
    let mut n = cell(node);
    while n != 0 {
        if equal(p, key, 32) {
            return p;
        }
        p = next(p);
        n = n - 1;
    }
    0
}
fn after(node: u64) -> u64 {
    let mut p = node + 8;
    let mut n = cell(node);
    while n != 0 {
        p = next(p);
        n = n - 1;
    }
    p
}
pub fn string(node: u64, key: u64, text: u64) -> bool {
    let p = property(node, key);
    let size = length(p);
    if size == 0 || size > 64 || !equal(value(p), text, size) {
        return false;
    }
    let mut i = 0u64;
    while i < size && byte(value(p) + i) != 0 {
        i = i + 1;
    }
    while i < size {
        if byte(value(p) + i) != 0 {
            return false;
        }
        i = i + 1;
    }
    true
}
pub fn profile_cell(node: u64, key: u64, expected: u64) -> bool {
    let p = property(node, key);
    length(p) == 4 && cell(value(p)) == expected
}
pub fn number(node: u64, key: u64) -> u64 {
    let p = property(node, key);
    if length(p) != 8 {
        0
    } else {
        wide(value(p))
    }
}
pub fn covered(node: u64, key: u64, base: u64, bytes: u64, stop: u64) -> bool {
    let p = property(node, key);
    if length(p) != 16 || wide(value(p)) != base {
        return false;
    }
    let span = wide(value(p) + 8);
    base <= stop && span >= bytes && span <= stop - base
}

// Only the boot CPU uses these bounds, from the end of structural validation
// through the last device match. No node escapes this interval.
fn index() -> u64 {
    (&raw const crate::__report) as u64 + 128
}
use crate::phys::{read, write};
pub fn phandle(id: u64) -> u64 {
    let mut n = unsafe { read(index()) };
    let mut hit = 0u64;
    if id == 0 || id >= 0xffffffff || n == 0 {
        return 0;
    }
    unsafe {
        let count = read(index() + 16);
        if count >= 8 {
            return 0;
        }
        write(index() + 16, count + 1);
    }
    while n < unsafe { read(index() + 8) } {
        let p = property(n, b"AAPL,phandle\0" as *const _ as u64);
        let q = property(n, b"phandle\0" as *const _ as u64);
        let a = length(p) == 4 && cell(value(p)) == id;
        let b = length(q) == 4 && cell(value(q)) == id;
        if a || b {
            if hit != 0 || (p != 0 && !a) || (q != 0 && !b) {
                return 0;
            }
            hit = n;
        }
        n = after(n);
    }
    hit
}

pub struct Tree {
    pub air: bool,
    pub nodes: u64,
    pub chosen: u64,
    pub map: u64,
    pub vram: u64,
    pub wlan: u64,
    pub input: crate::mtp::Path,
    path: crate::wlan::Path,
}
impl Tree {
    pub fn new() -> Self {
        Self {
            air: false,
            nodes: 0,
            chosen: 0,
            map: 0,
            vram: 0,
            wlan: 0,
            input: crate::mtp::Path::new(),
            path: crate::wlan::Path::new(),
        }
    }
    fn walk(&mut self, n: u64, end: u64, depth: u64, parent: u64) -> u64 {
        if depth > 40 || n > end || end - n < 8 || self.nodes >= 65536 {
            return 0;
        }
        let props = cell(n);
        let children = cell(n + 4);
        if props == 0 || props > 4096 || children > 65535 {
            return 0;
        }
        let mut p = n + 8;
        let mut count = 0u64;
        while count < props {
            if end - p < 36 || byte(p) == 0 {
                return 0;
            }
            let mut k = 0u64;
            while k < 32 && byte(p + k) != 0 {
                k = k + 1;
            }
            if k == 32 {
                return 0;
            }
            let following = next(p);
            if following > end {
                return 0;
            }
            p = following;
            count = count + 1;
        }
        // Full keys must be unique within a node. Use a bitset to filter
        // candidates before comparing collisions.
        let mut seen = 0u64;
        let mut key = n + 8;
        while key < p {
            let mut hash = 0u64;
            let mut k = 0u64;
            while byte(key + k) != 0 {
                hash = hash * 31 + byte(key + k);
                k = k + 1;
            }
            let bit = 1u64 << (hash & 63);
            if (seen & bit) != 0 && property(n, key) != key {
                return 0;
            }
            seen = seen | bit;
            key = next(key);
        }
        let name = b"name\0" as *const _ as u64;
        if depth == 1 && string(n, name, b"chosen\0" as *const _ as u64) {
            if self.chosen != 0 {
                return 0;
            }
            self.chosen = n;
        }
        if depth == 1 && string(n, name, b"vram\0" as *const _ as u64) {
            if self.vram != 0 {
                return 0;
            }
            self.vram = n;
        }
        if depth == 2
            && parent == self.chosen
            && string(n, name, b"memory-map\0" as *const _ as u64)
        {
            if self.map != 0 {
                return 0;
            }
            self.map = n;
        }
        self.path.record(n, parent, depth);
        self.input.record(n, parent, depth);
        self.nodes = self.nodes + 1;
        count = 0;
        while count < children {
            p = self.walk(p, end, depth + 1, n);
            if p == 0 {
                return 0;
            }
            count = count + 1;
        }
        p
    }
    pub fn read(&mut self, start: u64, bytes: u64) -> bool {
        let end = start + bytes;
        let used = self.walk(start, end, 0, 0);
        if used == 0 || end - used >= 16384 || self.chosen == 0 || self.map == 0 {
            return false;
        }
        let mut p = used;
        while p < end {
            if byte(p) != 0 {
                return false;
            }
            p = p + 1;
        }
        use crate::profile as hw;
        // The model selects a whole tuple. A board or chip from a different
        // profile must never be accepted just because it is known elsewhere.
        let model = b"model\0" as *const _ as u64;
        let air = string(start, model, hw::AIR_MODEL as *const _ as u64);
        if !air && !string(start, model, hw::MODEL as *const _ as u64) {
            return false;
        }
        let target = if air {
            hw::AIR_TARGET as *const _ as u64
        } else {
            hw::TARGET as *const _ as u64
        };
        let platform = if air {
            hw::AIR_PLATFORM as *const _ as u64
        } else {
            hw::PLATFORM as *const _ as u64
        };
        if !string(start, b"target-type\0" as *const _ as u64, target)
            || !string(start, b"platform-name\0" as *const _ as u64, platform)
            || !profile_cell(
                self.chosen,
                b"chip-id\0" as *const _ as u64,
                if air { hw::AIR_CHIP } else { hw::CHIP },
            )
            || !profile_cell(
                self.chosen,
                b"board-id\0" as *const _ as u64,
                if air { hw::AIR_BOARD } else { hw::BOARD },
            )
        {
            return false;
        }
        // Centauri is specific to K116c. No N1 handoff on the M4 Air.
        self.air = air;
        unsafe {
            write(index(), start);
            write(index() + 8, used);
            write(index() + 16, 0);
        }
        if air {
            self.input.validate();
            unsafe {
                write(index(), 0);
                write(index() + 8, 0);
            }
            return true;
        }
        p = start;
        while p < used {
            self.wlan = crate::wlan::merge(self.wlan, crate::wlan::inspect(p));
            p = after(p);
        }
        self.wlan = self.path.complete(self.chosen, self.wlan);
        unsafe {
            write(index(), 0);
            write(index() + 8, 0);
        }
        true
    }
}
