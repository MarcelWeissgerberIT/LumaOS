//! LumaFS 0.5. Austauschbares Modellprofil im RAM, zusätzlich ein eigener
//! exFAT-Datenträger mit Notiz und Dateibaum. Ausschließlicher Zugriff durch CPU 0.
use crate::memory::{read, write};
use crate::model::{Model, BASE, BLOCK, SIZE};
use crate::storage::{CACHE, PREFIX};
use crate::{ensure, exfat, storage};

#[path = "fs/tree.rs"]
mod tree;
pub use self::tree::*;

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
    storage::start(DISK);
}
pub fn test() {
    let mut catalog = Catalog::new();
    ensure(
        catalog.open() && catalog.count == 3 && catalog.check(),
        0x70d,
    );
    say!(b"LUMAFS PASS exFAT=32MiB files=3 blocks=3 indexed=8GiB payload=6MiB\r\n\0");
}

// Der Cache enthält genau den belegten Präfix des eigenen 32-MiB-Profils.
// Drei unveränderte Modelldateien, NOTE.TXT und der Längen-/Prüfsummensatz.
pub const NOTE: u64 = 0x802000;
const NOTE_BYTES: u64 = 4096;
const STATE: u64 = CACHE + NOTE + NOTE_BYTES;
const MARK: u64 = 0x34305453414d554c; // LUMAST04
fn note_name() -> u64 {
    b"NOTE.TXT" as *const _ as u64
}

fn copy(dst: u64, src: u64, length: u64) {
    let mut i = 0u64;
    while i < length {
        unsafe {
            exfat::put(dst + i, crate::memory::byte(src + i));
        }
        i = i + 1;
    }
}

pub fn prepare_disk(template: u64, loaded: u64, blank: bool) -> bool {
    let mut length = 0u64;
    if !blank {
        if unsafe { read(loaded + NOTE_BYTES) } != MARK {
            return false;
        }
        length = unsafe { read(loaded + NOTE_BYTES + 8) };
        if length > NOTE_BYTES {
            return false;
        }
    }
    let mut i = 0u64;
    while i < NOTE {
        unsafe {
            write(CACHE + i, read(template + i));
        }
        i = i + 8;
    }
    exfat::storage_boot(CACHE);
    if exfat::append(CACHE, PREFIX, note_name(), 8, 1) != CACHE + NOTE
        || exfat::append(CACHE, PREFIX, b"LUMA.SYS" as *const _ as u64, 8, 512) != STATE
    {
        return false;
    }
    // Nur die begrenzten Textdaten stammen vom Medium. Die Metadaten
    // werden unabhängig erzeugt und danach mit dem ganzen Medium verglichen.
    if !update_note(loaded, length) {
        return false;
    }
    tree::prepare(loaded + NOTE_BYTES, blank)
}

pub fn update_note(src: u64, length: u64) -> bool {
    // NoFatChain verlangt eine positive Dateilänge. Für ein leeres
    // Textfeld steht ein einzelnes LF auf dem Volume, die Nutzlänge ist 0.
    let bytes = if length == 0 { 1 } else { length };
    if length > NOTE_BYTES || !exfat::resize_note(CACHE, bytes) {
        return false;
    }
    let mut i = 0u64;
    while i < NOTE_BYTES {
        unsafe {
            write(CACHE + NOTE + i, 0);
        }
        i = i + 8;
    }
    if length == 0 {
        unsafe {
            exfat::put(CACHE + NOTE, 10);
        }
    } else {
        copy(CACHE + NOTE, src, length);
    }
    unsafe {
        write(STATE, MARK);
        write(STATE + 8, length);
    }
    sums(CACHE + NOTE, NOTE_BYTES, STATE + 16, true) && sums(STATE, 32, STATE + 32, true)
}

pub fn persistent() -> bool {
    storage::online()
}

// Beide Adressen kommen ausschließlich aus der privilegierten Oberfläche.
// Der Aufrufer garantiert für len bzw. capacity zugängliche Speicherbereiche.
pub fn save_note(src: u64, len: u64) -> bool {
    if len > NOTE_BYTES || (len != 0 && src == 0) || src > 0xffff_ffff_ffff_ffff - len {
        return false;
    }
    storage::save(src, len)
}

pub fn load_note(dst: u64, capacity: u64) -> u64 {
    if !persistent() || dst == 0 {
        return 0;
    }
    let len = unsafe { read(STATE + 8) };
    if len > capacity || len > NOTE_BYTES || dst > 0xffff_ffff_ffff_ffff - len {
        return 0;
    }
    let mut size = 0u64;
    let data = exfat::lookup(CACHE, note_name(), 8, &mut size, true);
    if data != CACHE + NOTE
        || size != (if len == 0 { 1 } else { len })
        || unsafe { read(STATE) } != MARK
        || !sums(STATE, 32, STATE + 32, false)
        || !sums(data, NOTE_BYTES, STATE + 16, false)
    {
        return 0;
    }
    copy(dst, data, len);
    len
}

// UART-Test. Bestehende fremde oder eigene Notizen bleiben erhalten.
pub fn probe_note() {
    if !persistent() {
        say!(b"STORAGE OFFLINE\r\n\0");
        return;
    }
    let text = b"LumaOS 0.4\n" as *const _ as u64;
    let dst = storage::PROBE;
    let len = load_note(dst, NOTE_BYTES);
    if len == 0 && unsafe { read(STATE + 8) } == 0 {
        if !save_note(text, 11) {
            say!(b"STORAGE WRITE ERROR\r\n\0");
        }
        return;
    }
    let mut i = 0u64;
    while i < 11
        && i < len
        && unsafe { crate::memory::byte(dst + i) == crate::memory::byte(text + i) }
    {
        i = i + 1;
    }
    if i == 11 && len == 11 {
        say!(b"STORAGE READ PASS note bytes=0xb\r\n\0");
    } else {
        say!(b"STORAGE READ existing note preserved\r\n\0");
    }
}

// Nur die Namen der fünf Einträge des eingehängten Profils werden im
// Dateifenster abgefragt. Für die RAM-Variante fehlen die beiden letzten.
pub fn file_length(name: u64, len: u64) -> u64 {
    let mut size = 0u64;
    let base = if persistent() { CACHE } else { DISK };
    if exfat::lookup(base, name, len, &mut size, persistent()) == 0 {
        0
    } else {
        size
    }
}
