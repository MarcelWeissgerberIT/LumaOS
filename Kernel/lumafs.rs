//! LumaFS 0.3. Austauschbare exFAT-Dateien, eigener Index für dünn belegte
//! Gewichte. Alle Bearbeitungen laufen nur in der RAM-Kopie auf CPU 0.
use crate::memory::{read, write};
use crate::model::{Model, BASE, BLOCK, SIZE};
use crate::{ensure, exfat};

const DISK: u64 = 0xc0000000;
const MAGIC: u64 = 0x31305346414d554c; // LUMAFS01, little endian
const HEADER: u64 = 48;
const ENTRY: u64 = 32;
const MAX_BLOCKS: u64 = 14;
const PATTERN: u64 = 0x3c00_3c00_3c00_3c00;
const MID: u64 = 0x1_0000_0000 + BLOCK;
fn data_name() -> u64 {
    b"WEIGHTS.BIN" as *const _ as u64
}
fn index_name() -> u64 {
    b"MODEL.IDX" as *const _ as u64
}

// Zwei laufende Summen erkennen versehentliche Änderungen. Kein
// Authentizitätsnachweis. Überlauf ist hier ausdrücklich modulo 2^64.
fn sums(addr: u64, len: u64, fields: u64, save: bool) -> bool {
    let mut a = 0u64;
    let mut b = 0u64;
    let mut i = 0u64;
    unsafe {
        while i < len {
            a = a + read(addr + i);
            b = b + a;
            i = i + 8;
        }
        if save {
            write(fields, a);
            write(fields + 8, b);
        }
        a == read(fields) && b == read(fields + 8)
    }
}
struct Catalog {
    payload: u64,
    index: u64,
    count: u64,
}
impl Catalog {
    fn new() -> Self {
        Self {
            payload: 0,
            index: 0,
            count: 0,
        }
    }
    fn open(&mut self) -> bool {
        self.count = 0;
        let mut length = 0u64;
        let data = exfat::open(DISK, data_name(), 11, &mut length);
        if data == 0 || data & (BLOCK - 1) != 0 || length == 0 || length & (BLOCK - 1) != 0 {
            return false;
        }
        let n = length >> 21;
        if n > MAX_BLOCKS {
            return false;
        }
        let idx = exfat::open(DISK, index_name(), 9, &mut length);
        if idx == 0 || length != HEADER + n * ENTRY {
            return false;
        }
        unsafe {
            if read(idx) != MAGIC
                || read(idx + 8) != SIZE
                || read(idx + 16) != BLOCK
                || read(idx + 24) != n
                || !sums(idx + HEADER, n * ENTRY, idx + 32, false)
            {
                return false;
            }
            let mut last = 0u64;
            let mut i = 0u64;
            while i < n {
                let row = idx + HEADER + i * ENTRY;
                let logical = read(row);
                if logical >= SIZE
                    || logical & (BLOCK - 1) != 0
                    || (i > 0 && logical <= last)
                    || read(row + 8) != i * BLOCK
                {
                    return false;
                }
                last = logical;
                i = i + 1;
            }
        }
        self.count = n;
        self.payload = data;
        self.index = idx;
        true
    }
    // Nur den angeforderten Block lesen. Die übrigen Daten bleiben auf dem Volume.
    fn lookup(&self, offset: u64) -> u64 {
        if offset >= SIZE || offset & (BLOCK - 1) != 0 {
            return 0;
        }
        let mut lo = 0u64;
        let mut hi = self.count;
        while lo < hi {
            let i = (hi + lo) >> 1;
            let row = self.index + HEADER + i * ENTRY;
            let found = unsafe { read(row) };
            if found == offset {
                let src = self.payload + i * BLOCK;
                if sums(src, BLOCK, row + 16, false) {
                    return src;
                }
                return 0;
            }
            if found < offset {
                lo = i + 1;
            } else {
                hi = i;
            }
        }
        0
    }
    fn check(&self) -> bool {
        let mut i = 0u64;
        while i < self.count {
            let offset = unsafe { read(self.index + HEADER + i * ENTRY) };
            if self.lookup(offset) == 0 {
                return false;
            }
            i = i + 1;
        }
        self.count > 0
    }
}

pub fn stage(model: &mut Model, offset: u64) -> bool {
    let mut files = Catalog::new();
    if !files.open() {
        return false;
    }
    let src = files.lookup(offset);
    if src == 0 || !model.commit(offset) {
        return false;
    }
    let mut i = 0u64;
    while i < BLOCK {
        if !model.store(offset + i, unsafe { read(src + i) }) {
            ensure(model.evict(offset), 0x701);
            return false;
        }
        i = i + 8;
    }
    if model.seal(offset) {
        return true;
    }
    ensure(model.evict(offset), 0x702);
    false
}
pub fn init() {
    ensure(crate::smp::id() == 0, 0x703);
    let mut catalog = Catalog::new();
    if unsafe { read(DISK + exfat::SIZE) } == 1 {
        if catalog.open() && catalog.check() {
            say!(b"LUMAFS IMPORT PASS\r\n\0");
        } else {
            say!(b"LUMAFS IMPORT DENIED\r\n\0");
        }
    }
    // Der externe Datenträger wird nie verändert. Für die reproduzierbaren
    // EL0-Tests erzeugen wir nach dem Importcheck wieder die interne Testkopie.
    exfat::format(DISK);
    let data = exfat::create(DISK, data_name(), 11, 3 * BLOCK);
    ensure(data == DISK + BLOCK, 0x704);
    let idx = exfat::create(DISK, index_name(), 9, HEADER + 3 * ENTRY);
    ensure(idx != 0, 0x705);
    let text=b"LumaFS 0.3\r\nSynthetic weights for LumaOS kernel tests.\r\nWEIGHTS.BIN contains three 2 MiB blocks. MODEL.IDX maps them into an 8 GiB window.\r\n\0" as *const _ as u64;
    let mut len = 0u64;
    while unsafe { crate::memory::byte(text + len) } != 0 {
        len = len + 1;
    }
    let note = exfat::create(DISK, b"README.TXT" as *const _ as u64, 10, len);
    ensure(note != 0, 0x706);
    unsafe {
        let mut i = 0u64;
        while i < len {
            exfat::put(note + i, crate::memory::byte(text + i));
            i = i + 1;
        }
        write(idx, MAGIC);
        write(idx + 8, SIZE);
        write(idx + 16, BLOCK);
        write(idx + 24, 3);
        i = 0;
        while i < 3 {
            let offset = if i == 0 {
                0u64
            } else if i == 1 {
                MID
            } else {
                SIZE - BLOCK
            };
            let row = idx + HEADER + i * ENTRY;
            write(row, offset);
            write(row + 8, i * BLOCK);
            let mut j = 0u64;
            let start = data + i * BLOCK;
            while j < BLOCK {
                write(start + j, BASE + offset + j + PATTERN);
                j = j + 8;
            }
            ensure(sums(start, BLOCK, row + 16, true), 0x707);
            i = i + 1;
        }
        ensure(sums(idx + HEADER, 3 * ENTRY, idx + 32, true), 0x708);
    }
    ensure(
        exfat::create(DISK, data_name(), 11, 1) == 0
            && exfat::create(DISK, b"FULL.BIN" as *const _ as u64, 8, exfat::SIZE) == 0,
        0x709,
    );
    ensure(
        catalog.open() && catalog.lookup(BLOCK) == 0 && catalog.lookup(3) == 0,
        0x70a,
    );
    // Ein verändertes Fragment macht nur diesen Block unbrauchbar.
    unsafe {
        let at = data + BLOCK + 8;
        let saved = read(at);
        write(at, saved + 1);
        ensure(catalog.lookup(MID) == 0 && catalog.lookup(0) == data, 0x70b);
        write(at, saved);
        write(idx + HEADER + 8, BLOCK);
        ensure(!catalog.open(), 0x70c);
        write(idx + HEADER + 8, 0);
    }
    test();
}
pub fn test() {
    let mut catalog = Catalog::new();
    ensure(
        catalog.open() && catalog.count == 3 && catalog.check(),
        0x70d,
    );
    say!(b"LUMAFS PASS exFAT=32MiB files=3 blocks=3 indexed=8GiB payload=6MiB\r\n\0");
}
