//! exFAT 1.00 für LumaFS im RAM und auf dem dedizierten VirtIO-Laufwerk.
//! https://learn.microsoft.com/en-us/windows/win32/fileio/exfat-specification
//!
//! Systemdateien und RAM-Profil liegen fortlaufend im Cluster-Heap.
//! fs/tree.rs erzeugt die veränderlichen Unterverzeichnisse und Dateien
//! auf dem persistenten Medium mit denselben Verzeichnissätzen.
//! Der Kernel stellt 32 MiB RAM oder den begrenzten, belegten Präfix und
//! einen lesbaren statischen ASCII-Namen bereit. Keine EL0-Zeiger.

pub const SIZE: u64 = 33_554_432;
const SECTOR: u64 = 512;
const CLUSTER: u64 = 4096;
const FAT: u64 = 128 * SECTOR;
const FAT_SECTORS: u64 = 64;
const FIRST_DATA: u64 = 0x20_0000;
// Die ersten drei Cluster ab Nummer 2 enthalten Bitmap, Großschreibung
// und Wurzelverzeichnis. Cluster 5 beginnt genau bei 2 MiB.
pub const BITMAP: u64 = FIRST_DATA - 3 * CLUSTER;
const UPPER: u64 = BITMAP + CLUSTER;
pub const ROOT: u64 = UPPER + CLUSTER;
const CLUSTERS: u64 = (SIZE - BITMAP) >> 12;
const MAP_SIZE: u64 = (CLUSTERS + 7) >> 3;
const UPPER_SIZE: u64 = 260;
const SET_SIZE: u64 = 96;
const LIMIT: u64 = 0xffff_ffff_ffff_ffff;

use crate::memory::byte;

pub use crate::memory::put;

fn get(addr: u64, width: u64) -> u64 {
    let mut i = 0u64;
    let mut v = 0u64;
    while i < width {
        v = v | (unsafe { byte(addr + i) } << (i * 8));
        i = i + 1;
    }
    v
}

fn set(addr: u64, width: u64, value: u64) {
    let mut i = 0u64;
    while i < width {
        unsafe {
            put(addr + i, value >> (i * 8));
        }
        i = i + 1;
    }
}

// Nur für ganze Cluster. Die Region kann auch über 4 GiB liegen.
fn clear(addr: u64, length: u64) {
    let mut i = 0u64;
    while i < length {
        unsafe {
            asm!("stp xzr, xzr, [{}]", in(reg)(addr + i), options(nostack,preserves_flags));
        }
        i = i + 16;
    }
}

// Abschnitte 3.4 und 7.2.2. VolumeFlags und PercentInUse sind veränderlich.
fn sum32(addr: u64, length: u64, boot: bool) -> u64 {
    let mut sum = 0u64;
    let mut i = 0u64;
    while i < length {
        if !boot || (i != 106 && i != 107 && i != 112) {
            let rotate = (sum >> 1) | ((sum & 1) << 31);
            sum = (rotate + unsafe { byte(addr + i) }) & 0xffff_ffff;
        }
        i = i + 1;
    }
    sum
}

// Abschnitte 6.3.3 und 7.6.4. Nur beim Verzeichnissatz wird das
// Prüfsummenfeld selbst ausgelassen. Der Name liegt bereits in Großschrift vor.
fn sum16(addr: u64, length: u64, entry_set: bool) -> u64 {
    let mut sum = 0u64;
    let mut i = 0u64;
    while i < length {
        if !entry_set || (i != 2 && i != 3) {
            let rotate = (sum >> 1) | ((sum & 1) << 15);
            sum = (rotate + unsafe { byte(addr + i) }) & 0xffff;
        }
        i = i + 1;
    }
    sum
}

fn boot_region(addr: u64, serial: u64) {
    set(addr, 3, 0x9076eb);
    set(addr + 3, 8, 0x2020_2054_4146_5845); // EXFAT und drei Leerzeichen
    set(addr + 72, 8, SIZE >> 9);
    set(addr + 80, 4, FAT >> 9);
    set(addr + 84, 4, FAT_SECTORS);
    set(addr + 88, 4, BITMAP >> 9);
    set(addr + 92, 4, CLUSTERS);
    set(addr + 96, 4, 4);
    set(addr + 100, 4, serial);
    set(addr + 104, 2, 0x0100);
    set(addr + 108, 4, 0x8001_0309); // 512 Byte, 8 Sektoren, eine FAT, Laufwerk 80h
    let mut i = 120u64;
    while i < 510 {
        unsafe {
            put(addr + i, 0xf4);
        } // nicht bootfähig
        i = i + 1;
    }
    i = 1;
    while i <= 9 {
        set(addr + i * SECTOR - 2, 2, 0xaa55);
        i = i + 1;
    }
    let sum = sum32(addr, 11 * SECTOR, true);
    i = 11 * SECTOR;
    while i < 12 * SECTOR {
        set(addr + i, 4, sum);
        i = i + 4;
    }
}

fn boot_valid(addr: u64) -> bool {
    if get(addr + 510, 2) != 0xaa55
        || get(addr, 3) != 0x9076eb
        || get(addr + 3, 8) != 0x2020_2054_4146_5845
        || get(addr + 64, 8) != 0
        || get(addr + 72, 8) != SIZE >> 9
        || get(addr + 80, 4) != FAT >> 9
        || get(addr + 84, 4) != FAT_SECTORS
        || get(addr + 88, 4) != BITMAP >> 9
        || get(addr + 92, 4) != CLUSTERS
        || get(addr + 96, 4) != 4
        || get(addr + 104, 2) != 0x100
        || get(addr + 108, 4) != 0x8001_0309
    {
        return false;
    }
    let mut i = 11u64;
    while i < 64 {
        if unsafe { byte(addr + i) } != 0 {
            return false;
        }
        i = i + 1;
    }
    i = 2;
    while i <= 9 {
        if get(addr + i * SECTOR - 4, 4) != 0xaa55_0000 {
            return false;
        }
        i = i + 1;
    }
    let sum = sum32(addr, 11 * SECTOR, true);
    i = 11 * SECTOR;
    while i < 12 * SECTOR {
        if get(addr + i, 4) != sum {
            return false;
        }
        i = i + 4;
    }
    true
}

fn valid_base(base: u64) -> bool {
    base != 0 && base <= LIMIT - SIZE && base & 7 == 0
}

pub fn format(base: u64) {
    if !valid_base(base) {
        return;
    }
    clear(base, SIZE);
    let ticks: u64;
    unsafe {
        asm!("mrs {}, cntvct_el0", out(reg)ticks, options(nostack));
    }
    let serial = ticks & 0xffff_ffff;
    boot_region(base, serial);
    boot_region(base + 12 * SECTOR, serial);

    set(base + FAT, 4, 0xffff_fff8);
    let mut i = 1u64;
    while i <= 4 {
        set(base + FAT + i * 4, 4, 0xffff_ffff);
        i = i + 1;
    }
    set(base + BITMAP, 1, 7);
    // 7.2.5. Die ersten 128 Werte sind explizit. Für alle übrigen
    // Unicode-Codeeinheiten gilt die komprimierte Identitätsabbildung.
    i = 0;
    while i < 128 {
        let c = if i >= 97 && i <= 122 { i - 32 } else { i };
        set(base + UPPER + i * 2, 2, c);
        i = i + 1;
    }
    set(base + UPPER + 256, 2, 0xffff);
    set(base + UPPER + 258, 2, 0xff80);
    let root = base + ROOT;
    set(root, 2, 0x0683);
    set(root + 2, 8, 0x0041_004d_0055_004c); // LUMA
    set(root + 10, 4, 0x0053_0046); // FS
    set(root + 32, 1, 0x81);
    set(root + 52, 4, 2);
    set(root + 56, 8, MAP_SIZE);
    set(root + 64, 1, 0x82);
    set(root + 68, 4, sum32(base + UPPER, UPPER_SIZE, false));
    set(root + 84, 4, 3);
    set(root + 88, 8, UPPER_SIZE);
}

fn volume_valid(base: u64) -> bool {
    if !valid_base(base)
        || !boot_valid(base)
        || !boot_valid(base + 12 * SECTOR)
        || get(base + 106, 2) != 0
        || get(base + 100, 4) != get(base + 12 * SECTOR + 100, 4)
        || get(base + FAT, 4) != 0xffff_fff8
        || get(base + FAT + 4, 8) != LIMIT
        || get(base + FAT + 12, 8) != LIMIT
    {
        return false;
    }
    let root = base + ROOT;
    get(root, 2) == 0x0683
        && get(root + 2, 8) == 0x0041_004d_0055_004c
        && get(root + 10, 4) == 0x0053_0046
        && get(root + 32, 2) == 0x81
        && get(root + 52, 4) == 2
        && get(root + 56, 8) == MAP_SIZE
        && get(root + 64, 1) == 0x82
        && get(root + 84, 4) == 3
        && get(root + 88, 8) == UPPER_SIZE
        && get(root + 68, 4) == sum32(base + UPPER, UPPER_SIZE, false)
}

// Ein bis acht Zeichen, optional ein Punkt und ein bis drei weitere Zeichen.
// stride=1 für den ASCII-Aufrufer, stride=2 für die UTF-16LE-Verzeichniseinträge.
fn valid_name(name: u64, len: u64, stride: u64) -> bool {
    if name == 0 || len == 0 || len > 12 || name > LIMIT - len * stride {
        return false;
    }
    let mut i = 0u64;
    let mut dot = false;
    while i < len {
        let c = get(name + i * stride, stride);
        if c == 46 {
            if dot || i == 0 || i > 8 || i + 1 >= len || len - i > 4 {
                return false;
            }
            dot = true;
        } else if !((c >= 65 && c <= 90)
            || (c >= 48 && c <= 57)
            || c == 33
            || (c >= 35 && c <= 41)
            || c == 45
            || c == 64
            || (c >= 94 && c <= 96)
            || c == 123
            || c == 125
            || c == 126)
        {
            return false;
        }
        i = i + 1;
    }
    dot || len <= 8
}

fn same_name(entry: u64, name: u64, len: u64) -> bool {
    if get(entry + 35, 1) != len {
        return false;
    }
    let mut i = 0u64;
    while i < len {
        if get(entry + 66 + i * 2, 2) != unsafe { byte(name + i) } {
            return false;
        }
        i = i + 1;
    }
    true
}

pub fn percent(used: u64) -> u64 {
    let p: u64;
    unsafe {
        asm!("udiv {}, {}, {}", out(reg)p, in(reg)(used * 100), in(reg)CLUSTERS, options(nostack,preserves_flags));
    }
    p
}

struct Directory {
    entry: u64,
    used: u64,
    found: u64,
    size: u64,
}

impl Directory {
    fn new() -> Self {
        Self {
            entry: 0,
            used: 3,
            found: 0,
            size: 0,
        }
    }

    // Niemals einer Adresse aus dem Abbild folgen. Jede Datei muss genau
    // beim nächsten freien Cluster beginnen und vollständig ins Volume passen.
    fn scan(&mut self, base: u64, name: u64, len: u64, system: bool) -> bool {
        if !valid_name(name, len, 1) || !volume_valid(base) {
            return false;
        }
        let end = base + ROOT + CLUSTER;
        let mut at = base + ROOT + 96;
        while at + SET_SIZE <= end && unsafe { byte(at) } != 0 {
            // Im bereits vollständig geprüften Persistenz-Cache brauchen
            // Notiz und Systemübersicht nur die festen ersten fünf Einträge.
            if system && at == base + ROOT + 6 * SET_SIZE {
                return true;
            }
            let n = get(at + 35, 1);
            let length = get(at + 56, 8);
            if get(at, 2) != 0x0285
                || get(at + 2, 2) != sum16(at, SET_SIZE, true)
                || get(at + 4, 2) != 0x20
                || get(at + 32, 2) != 0x03c0
                || get(at + 64, 2) != 0xc1
                || !valid_name(at + 66, n, 2)
                || get(at + 36, 2) != sum16(at + 66, n * 2, false)
                || length == 0
                || length > (CLUSTERS - self.used) * CLUSTER
                || get(at + 40, 8) != length
                || get(at + 52, 4) != self.used + 2
            {
                return false;
            }
            if same_name(at, name, len) {
                if self.found != 0 {
                    return false;
                }
                self.found = base + BITMAP + self.used * CLUSTER;
                self.size = length;
            }
            self.used = self.used + ((length + CLUSTER - 1) >> 12);
            at = at + SET_SIZE;
        }
        self.entry = at;
        while at < end {
            if unsafe { byte(at) } != 0 {
                return false;
            }
            at = at + 1;
        }
        // Exakt die belegten Cluster setzen. Das umfasst auch die letzten
        // reservierten Bits und verhindert Überschreiben bereits belegter Daten.
        let mut i = 0u64;
        while i < MAP_SIZE {
            let start = i * 8;
            let bits = if self.used >= start + 8 {
                255
            } else if self.used <= start {
                0
            } else {
                (1u64 << (self.used - start)) - 1
            };
            if unsafe { byte(base + BITMAP + i) } != bits {
                return false;
            }
            i = i + 1;
        }
        get(base + 112, 1) == percent(self.used)
    }
}

pub fn create(base: u64, name: u64, len: u64, size: u64) -> u64 {
    append(base, SIZE, name, len, size)
}

// Begrenzte Variante für den Cache. scan liest ausschließlich bis ROOT+CLUSTER.
pub fn append(base: u64, mapped: u64, name: u64, len: u64, size: u64) -> u64 {
    if mapped < FIRST_DATA || mapped > SIZE || size == 0 || size > SIZE - FIRST_DATA {
        return 0;
    }
    let mut dir = Directory::new();
    if !dir.scan(base, name, len, false)
        || dir.found != 0
        || dir.entry + SET_SIZE > base + ROOT + CLUSTER
        || size > (CLUSTERS - dir.used) * CLUSTER
    {
        return 0;
    }
    let at = dir.entry;
    let count = (size + CLUSTER - 1) >> 12;
    let data = base + BITMAP + dir.used * CLUSTER;
    if BITMAP + (dir.used + count) * CLUSTER > mapped {
        return 0;
    }
    clear(data, count * CLUSTER);
    // 8.1. Zunächst VolumeDirty, dann die Belegung und zuletzt der Dateisatz.
    set(base + 106, 2, 2);
    let mut i = dir.used;
    while i < dir.used + count {
        let addr = base + BITMAP + (i >> 3);
        unsafe {
            put(addr, byte(addr) | (1u64 << (i & 7)));
        }
        i = i + 1;
    }
    entry(at, name, len, dir.used + 2, size, false);
    set(base + 112, 1, percent(dir.used + count));
    set(base + 106, 2, 0);
    data
}

pub fn open(base: u64, name: u64, len: u64, size: &mut u64) -> u64 {
    lookup(base, name, len, size, false)
}

pub fn lookup(base: u64, name: u64, len: u64, size: &mut u64, system: bool) -> u64 {
    *size = 0;
    let mut dir = Directory::new();
    if !dir.scan(base, name, len, system) {
        return 0;
    }
    *size = dir.size;
    dir.found
}

// Das feste Persistenzprofil besitzt eine reproduzierbare Seriennummer.
// Das bestehende RAM-Austauschformat behält seine eigene Seriennummer.
pub fn storage_boot(base: u64) {
    boot_region(base, 0x4c554d34);
    boot_region(base + 12 * SECTOR, 0x4c554d34);
}

// Der vierte Dateisatz beginnt nach den drei Systemeinträgen und den drei
// Modelldateien. Er liegt vollständig im ersten Sektor des Stammverzeichnisses.
// Keine FAT- oder Bitmap-Änderung, da genau ein Cluster belegt bleibt.
pub fn resize_note(base: u64, size: u64) -> bool {
    if size == 0 || size > CLUSTER {
        return false;
    }
    let mut dir = Directory::new();
    let name = b"NOTE.TXT" as *const _ as u64;
    let at = base + ROOT + 96 + 3 * SET_SIZE;
    if !dir.scan(base, name, 8, true)
        || dir.found == 0
        || dir.size > CLUSTER
        || !same_name(at, name, 8)
    {
        return false;
    }
    set(at + 40, 8, size);
    set(at + 56, 8, size);
    set(at + 2, 2, sum16(at, SET_SIZE, true));
    true
}

pub fn upper(c: u64) -> u64 {
    if c >= 97 && c <= 122 {
        c - 32
    } else {
        c
    }
}

// Aufrufer garantiert ein freies, genulltes 96-Byte-Feld und 1..15 ASCII-Zeichen.
pub fn entry(at: u64, name: u64, len: u64, cluster: u64, size: u64, directory: bool) {
    set(at, 2, 0x0285);
    set(at + 4, 2, if directory { 0x10 } else { 0x20 });
    // Der Prototyp hat keine Echtzeituhr. Dokumentierter Platzhalter
    // für alle drei gültigen DOS-Zeitstempel ist 1980-01-01 00:00 UTC.
    set(at + 8, 4, 0x0021_0000);
    set(at + 12, 4, 0x0021_0000);
    set(at + 16, 4, 0x0021_0000);
    set(at + 22, 3, 0x808080);
    // AllocationPossible, bei leerer Datei ohne NoFatChain und ohne Cluster.
    set(at + 32, 2, if size == 0 { 0x01c0 } else { 0x03c0 });
    set(at + 35, 1, len);
    set(at + 40, 8, size);
    set(at + 52, 4, if size == 0 { 0 } else { cluster });
    set(at + 56, 8, size);
    set(at + 64, 1, 0xc1);
    let mut hash = 0u64;
    let mut i = 0u64;
    while i < len {
        let c = unsafe { byte(name + i) };
        set(at + 66 + i * 2, 2, c);
        // NameHash über die Großschreibung beider UTF-16LE-Bytes.
        hash = (((hash >> 1) | ((hash & 1) << 15)) + upper(c)) & 0xffff;
        hash = (hash >> 1) | ((hash & 1) << 15);
        i = i + 1;
    }
    set(at + 36, 2, hash);
    set(at + 2, 2, sum16(at, SET_SIZE, true));
}
