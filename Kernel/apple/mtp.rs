//! J713 internal keyboard. The receive path needs a running MTP and an
//! exclusive DockChannel handoff. No power, DMA, DART or firmware writes.
use crate::adt::{cell, length, phandle, profile_cell, property, string, value, wide};
use crate::keyboard::Keyboard;
use crate::phys::{put, write};
use crate::screen::Video;

pub const DATA: u64 = 0x394b34000;
const CAPACITY: u64 = 2048;
const DETECTED: u64 = 1;
pub const ACTIVE: u64 = 2;
const ONLINE: u64 = 3;
const FAILED: u64 = 4;

macro_rules! key {
    ($name:literal) => {
        $name as *const _ as u64
    };
}
fn named(node: u64, name: u64) -> bool {
    string(node, key!(b"name\0"), name)
}
fn matches(node: u64, compatible: u64) -> bool {
    string(node, key!(b"compatible\0"), compatible)
}
fn enabled(node: u64) -> bool {
    let k = key!(b"status\0");
    node != 0
        && (property(node, k) == 0
            || string(node, k, key!(b"okay\0"))
            || string(node, k, key!(b"ok\0")))
}
fn record(slot: &mut u64, node: u64, invalid: &mut bool) {
    if *slot != 0 || !enabled(node) {
        *invalid = true;
    }
    *slot = node;
}
pub struct Path {
    io: u64,
    dock: u64,
    transport: u64,
    keyboard: u64,
    asc: u64,
    nub: u64,
    dart: u64,
    mapper: u64,
    invalid: bool,
    found: bool,
}
impl Path {
    pub fn new() -> Self {
        Self {
            io: 0,
            dock: 0,
            transport: 0,
            keyboard: 0,
            asc: 0,
            nub: 0,
            dart: 0,
            mapper: 0,
            invalid: false,
            found: false,
        }
    }
    pub fn record(&mut self, n: u64, parent: u64, depth: u64) {
        if depth == 1 && named(n, key!(b"arm-io\0")) {
            record(&mut self.io, n, &mut self.invalid);
        } else if depth == 2 && parent == self.io {
            if named(n, key!(b"dockchannel-mtp\0")) {
                record(&mut self.dock, n, &mut self.invalid);
            }
            if named(n, key!(b"mtp\0")) {
                record(&mut self.asc, n, &mut self.invalid);
            }
            if named(n, key!(b"dart-mtp\0")) {
                record(&mut self.dart, n, &mut self.invalid);
            }
        } else if depth == 3 {
            if parent == self.dock && named(n, key!(b"mtp-transport\0")) {
                record(&mut self.transport, n, &mut self.invalid);
            }
            if parent == self.asc && named(n, key!(b"iop-mtp-nub\0")) {
                record(&mut self.nub, n, &mut self.invalid);
            }
            if parent == self.dart && named(n, key!(b"mapper-mtp\0")) {
                record(&mut self.mapper, n, &mut self.invalid);
            }
        } else if depth == 4 && parent == self.transport && named(n, key!(b"keyboard\0")) {
            record(&mut self.keyboard, n, &mut self.invalid);
        }
    }

    fn registers(&self) -> bool {
        if !profile_cell(self.io, key!(b"#address-cells\0"), 2)
            || !profile_cell(self.io, key!(b"#size-cells\0"), 2)
            || !profile_cell(self.dock, key!(b"interrupts\0"), 1093)
        {
            return false;
        }
        let regs = property(self.dock, key!(b"reg\0"));
        let ranges = property(self.io, key!(b"ranges\0"));
        let count = length(ranges);
        if length(regs) != 96 || count == 0 || count > 128 * 24 {
            return false;
        }
        // Require all six banks in the expected order, including both sides
        // of the mailbox. Only the AP data bank may ever be mapped.
        let mut i = 0u64;
        while i < 6 {
            let at = value(regs) + 16 * i;
            let bus = wide(at);
            let off = match i {
                0 => 0u64,
                1 => 0x14000,
                2 => 0x30000,
                3 => 0x34000,
                4 => 0x28000,
                _ => 0x2c000,
            };
            if bus != 0x194b00000 + off || wide(at + 8) != 4096 {
                return false;
            }
            let mut j = 0u64;
            let mut hit = false;
            while j < count {
                if count - j < 24 {
                    return false;
                }
                let p = value(ranges) + j;
                let local = wide(p);
                let host = wide(p + 8);
                let span = wide(p + 16);
                if span == 0 || span > 0xffffffffffffffff - local {
                    return false;
                }
                if local < bus + 4096 && bus < local + span {
                    if hit
                        || local > bus
                        || local + span < bus + 4096
                        || !crate::inside(host, span, 0, crate::LIMIT)
                        || host + (bus - local) != 0x394b00000 + off
                    {
                        return false;
                    }
                    hit = true;
                }
                j = j + 24;
            }
            if !hit {
                return false;
            }
            i = i + 1;
        }
        true
    }

    pub fn validate(&mut self) {
        if self.invalid
            || self.keyboard == 0
            || !matches(self.io, key!(b"arm-io,t8132\0"))
            || !profile_cell(self.dock, key!(b"fifo-size\0"), CAPACITY)
            || !matches(self.dock, key!(b"dockchannel,t8002\0"))
            || !matches(self.transport, key!(b"aht-hibernator\0"))
            || !matches(self.asc, key!(b"iop,ascwrap-v6\0"))
            || !matches(self.nub, key!(b"iop-nub,rtbuddy-v2\0"))
            || !matches(self.dart, key!(b"dart,t8110\0"))
            || !matches(self.mapper, key!(b"iommu-mapper\0"))
            || !profile_cell(self.mapper, key!(b"reg\0"), 0)
            || !self.registers()
        {
            return;
        }
        let p = property(self.mapper, key!(b"AAPL,phandle\0"));
        if length(p) != 4 {
            return;
        }
        let id = cell(value(p));
        let link = key!(b"iommu-parent\0");
        self.found = id != 0
            && id < 0xffffffff
            && phandle(id) == self.mapper
            && profile_cell(self.asc, link, id)
            && profile_cell(self.transport, link, id);
    }

    pub fn bind(&self, air: bool, chosen: u64, dram: u64, size: u64) -> u64 {
        if !air || !self.found {
            return 0;
        }
        // Luma-specific handoff from a trusted first stage. Apple firmware
        // does not supply this extension by default. A topology match alone
        // cannot establish that the coprocessor is powered and ready.
        let p = property(chosen, key!(b"luma,mtp-rx-v1\0"));
        let v = value(p);
        if length(p) == 32
            && wide(v) == 1
            && wide(v + 8) == DATA
            && wide(v + 16) == CAPACITY
            && wide(v + 24) == 7
            && (dram + size <= DATA || DATA + 16384 <= dram)
        {
            ACTIVE
        } else {
            DETECTED
        }
    }
}

// One non-posted 32-bit device access per FIFO register. Count is in bytes.
// MTP packets are word aligned, so incomplete words stay in the FIFO.
fn input(offset: u64) -> u64 {
    let value: u64;
    unsafe {
        asm!("ldr {0:w}, [{1}]", "dmb oshld", out(reg)value, in(reg)(DATA+offset), options(nostack));
    }
    value
}

pub struct Receiver {
    details: bool,
    status: u64,
    keyboard: Keyboard,
    used: u64,
    expected: u64,
    until: u64,
    deadline: u64,
    startup_deadline: u64,
}
impl Receiver {
    pub fn new(status: u64) -> Self {
        Self {
            details: false,
            status,
            keyboard: Keyboard::new(),
            used: 0,
            expected: 0,
            until: 0,
            deadline: 0,
            startup_deadline: 0,
        }
    }
    fn clear(&mut self) {
        let base = (&raw const crate::__test_page) as u64 + 8192;
        self.used = (self.used + 7) & 0xfff8;
        while self.used != 0 {
            self.used = self.used - 8;
            unsafe {
                write(base + self.used, 0);
            }
        }
        self.expected = 0;
        self.deadline = 0;
    }
    fn fail(&mut self) {
        self.clear();
        self.keyboard = Keyboard::new();
        self.status = FAILED;
    }
    fn receive(&mut self, word: u64, now: u64, hz: u64) -> u64 {
        let base = (&raw const crate::__test_page) as u64 + 8192;
        if self.used == 0 {
            self.expected = (word >> 16) + 12;
            if word & 255 != 8
                || self.expected < 20
                || self.expected > 4096
                || self.expected & 3 != 0
            {
                self.fail();
                return 0;
            }
            self.deadline = now + hz;
        }
        let mut i = 0u64;
        while i < 4 {
            unsafe {
                put(base + self.used + i, (word >> (i * 8)) & 255);
            }
            i = i + 1;
        }
        self.used = self.used + 4;
        if self.used != self.expected {
            return 0;
        }
        let result = unsafe { self.keyboard.feed(base, self.used) };
        self.clear();
        if self.keyboard.ready() {
            self.status = ONLINE;
        }
        result
    }
    pub fn show(&self, fb: &Video, report: u64) {
        if self.status == 0 {
            return;
        }
        fb.keyboard(self.status, self.keyboard.pressed(), self.details);
        // A live state indicator only. No history, usage values or text.
        unsafe {
            write(report + 456, self.keyboard.count());
            asm!("dsb sy", options(nostack));
            write(report + 448, self.status);
        }
    }
    pub fn poll(&mut self, now: u64, hz: u64, fb: &Video, report: u64) {
        if self.status < ACTIVE || self.status > ONLINE || now < self.until {
            return;
        }
        self.until = now + (hz >> 9) + 1;
        if self.startup_deadline == 0 {
            self.startup_deadline = now + 2 * hz;
        }
        if (self.status == ACTIVE && now >= self.startup_deadline)
            || (self.used != 0 && now >= self.deadline)
        {
            self.fail();
            self.show(fb, report);
            return;
        }
        let count = input(0x2c);
        if count > CAPACITY {
            self.fail();
            self.show(fb, report);
            return;
        }
        let mut left = count >> 2;
        if left > 64 {
            left = 64;
        }
        while left != 0 {
            let state = self.status;
            let enter = self.keyboard.down(40);
            let result = self.receive(input(0x28), now, hz);
            if state != self.status || result == 2 || result == 3 {
                if result == 2 {
                    if self.keyboard.down(41) {
                        self.details = false;
                        fb.details(false);
                    } else if !enter && self.keyboard.down(40) {
                        self.details = true;
                        fb.details(true);
                    }
                }
                self.show(fb, report);
                return;
            }
            left = left - 1;
        }
    }
}
