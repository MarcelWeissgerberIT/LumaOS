//! Physische Speicherverwaltung mit 4-KiB-Seiten. Die ersten 2 MiB sind reserviert.
//! Metadaten liegen im ausschließlich privilegiert gemappten Kernelbereich.
//! Jeder Record besteht aus Besitzer und nächster freier physischer Adresse.
use crate::ensure;
pub const BASE: u64 = 0x40200000;
pub const END: u64 = 0x48000000;
pub const PAGE: u64 = 4096;
const COUNT: u64 = 32256;
const UNTOUCHED: u64 = 0xffffffffffffffff;
pub const SYSTEM: u64 = 0xffff;
extern "C" {
    static __frame_records: u8;
    fn fill_frame(pa: u64, value: u64);
    fn check_zero(pa: u64) -> u64;
}
pub fn paint(pa: u64) {
    unsafe {
        fill_frame(pa, 0x5a5a5a5a5a5a5a5a);
    }
}
pub fn zero(pa: u64) -> bool {
    unsafe { check_zero(pa) == 1 }
}

// Nur für Adressen aus dem privilegierten Direktmapping. Die Assemblerzugriffe
// dienen zugleich als Compilerbarriere bei Änderungen an aktiven Tabellen.
#[inline(always)]
pub unsafe fn read(addr: u64) -> u64 {
    let value: u64;
    asm!("ldr {}, [{}]",out(reg)value,in(reg)addr,options(nostack,preserves_flags));
    value
}
#[inline(always)]
pub unsafe fn write(addr: u64, value: u64) {
    asm!("str {}, [{}]",in(reg)value,in(reg)addr,options(nostack,preserves_flags));
}

pub struct Frames {
    head: u64,
    pub free: u64,
}
fn valid(pa: u64) -> bool {
    pa >= BASE && pa < END && (pa & 4095) == 0
}
fn record(pa: u64) -> u64 {
    ensure(valid(pa), 0x101);
    (&raw const __frame_records) as u64 + ((pa - BASE) >> 12) * 16
}
impl Frames {
    pub fn init() -> Self {
        let mut pa = BASE;
        while pa < END {
            let at = record(pa);
            unsafe {
                write(at, UNTOUCHED);
                write(at + 8, if pa + PAGE == END { 0 } else { pa + PAGE });
            }
            pa = pa + PAGE;
        }
        Self {
            head: BASE,
            free: COUNT,
        }
    }

    pub fn take(&mut self, owner: u64) -> u64 {
        if owner == 0 || owner == UNTOUCHED || self.head == 0 {
            return 0;
        }
        let pa = self.head;
        let at = record(pa);
        unsafe {
            let state = read(at);
            ensure((state == 0 || state == UNTOUCHED) && self.free > 0, 0x102);
            self.head = read(at + 8);
            write(at, owner);
            write(at + 8, 0);
            // Frisches RAM ist unbekannt. Alle späteren Freigaben löschen
            // die Daten bereits vor dem Einreihen in die Freiliste.
            if state == UNTOUCHED {
                fill_frame(pa, 0);
            }
        }
        self.free = self.free - 1;
        pa
    }

    pub fn need(&mut self, owner: u64) -> u64 {
        let pa = self.take(owner);
        ensure(pa != 0, 0x103);
        pa
    }

    pub fn release(&mut self, owner: u64, pa: u64) -> bool {
        if owner == 0 || owner == UNTOUCHED || !valid(pa) {
            return false;
        }
        let at = record(pa);
        unsafe {
            if read(at) != owner {
                return false;
            }
            // Die VM entfernt alle Nutzerabbildungen vor der Freigabe.
            fill_frame(pa, 0);
            write(at, 0);
            write(at + 8, self.head);
        }
        self.free = self.free + 1;
        self.head = pa;
        true
    }
    pub fn put(&mut self, owner: u64, pa: u64) {
        ensure(self.release(owner, pa), 0x104);
    }

    pub fn test(&mut self, kernel: u64, pressure: fn(&mut Frames, u64)) {
        let start = self.free;
        let a = self.need(100);
        paint(a);
        ensure(!self.release(101, a) && !self.release(100, a + 1), 0x105);
        ensure(
            !self.release(100, BASE - 4096) && !self.release(100, END),
            0x106,
        );
        ensure(!zero(a), 0x107);
        self.put(100, a);
        ensure(!self.release(100, a) && zero(a), 0x108);
        let b = self.need(101);
        ensure(a == b && zero(b), 0x109);
        self.put(101, b);

        // Freiliste ganz leeren. Die Testkette liegt in den allokierten Seiten.
        let mut head = 0u64;
        let mut n = 0u64;
        while n < start {
            let p = self.need(102);
            unsafe {
                write(p, head);
            }
            head = p;
            n = n + 1;
        }
        ensure(self.free == 0 && self.take(102) == 0, 0x10a);
        while head != 0 {
            let next = unsafe { read(head) };
            self.put(102, head);
            head = next;
            if self.free == 8 {
                pressure(self, kernel);
                ensure(self.free == 8, 0x10c);
            }
        }
        ensure(self.free == start, 0x10b);
        say!(b"FRAMES PASS owner double-free bounds scrub exhausted pressure restored=\0");
        crate::hex(start);
        crate::newline();
    }
}
// Die Steuerseite übergibt jeder CPU eine disjunkte Freiliste.
impl Frames {
    pub fn lend(&mut self, n: u64) -> u64 {
        ensure(n > 0 && self.free >= n, 0x10d);
        let head = self.head;
        let mut tail = head;
        let mut i = 1u64;
        unsafe {
            while i < n {
                tail = read(record(tail) + 8);
                i = i + 1;
            }
            self.head = read(record(tail) + 8);
            write(record(tail) + 8, 0);
        }
        self.free = self.free - n;
        head
    }
    pub unsafe fn borrowed(head: u64, n: u64) -> Self {
        ensure(valid(head), 0x10e);
        Self { head, free: n }
    }
    pub fn finish(self, n: u64) -> u64 {
        ensure(self.free == n, 0x10f);
        self.head
    }
    pub fn reclaim(&mut self, head: u64, n: u64) {
        let mut tail = head;
        let mut i = 0u64;
        unsafe {
            loop {
                let rec = record(tail);
                ensure(read(rec) == 0, 0x110);
                i = i + 1;
                let next = read(rec + 8);
                if i == n {
                    ensure(next == 0, 0x111);
                    write(rec + 8, self.head);
                    break;
                }
                tail = next;
            }
        }
        self.head = head;
        self.free = self.free + n;
    }
}

// Der Aufrufer garantiert ein lesbares bzw. beschreibbares Byte im
// Direktmapping. Die Assembleroperationen vermeiden unaligned u64-Zugriffe.
#[inline(always)]
pub unsafe fn byte(addr: u64) -> u64 {
    let v: u64;
    asm!("ldrb {0:w}, [{1}]", out(reg)v, in(reg)addr, options(nostack,preserves_flags));
    v
}

#[inline(always)]
pub unsafe fn put(addr: u64, value: u64) {
    asm!("strb {0:w}, [{1}]", in(reg)value, in(reg)addr, options(nostack,preserves_flags));
}
