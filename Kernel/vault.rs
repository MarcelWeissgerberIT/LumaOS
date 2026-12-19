//! LumaFS 0.6 und 0.7. Verschlüsseltes Gastlaufwerk mit zwei Metadatensätzen.
//! Ein einziger Sektor wählt nach FLUSH die neue Generation aus. Der
//! Authentifizierungstag schützt die Auswahl und die gesamten Metadaten.
use crate::lumafs::NOTE;
use crate::memory::{byte, put, read, write};
use crate::storage::{CACHE, IN, INDEX, OUT, PREFIX};
use crate::{crypto, lumafs, storage};

pub const SIZE: u64 = 256 << 20;
pub const MAX_FILE: u64 = 120 << 20;
const CONTROL: u64 = 0xc300_c000;
const MODE: u64 = 0x4c55_4d41_5630_3601;
const MAGIC: u64 = 0x3630544c5541564c; // LVAULT06
const LEGACY: u64 = 0xe000_0000;
const SECTOR: u64 = 512;
const HEADER: u64 = 0xd000_0000;
const KEY: u64 = HEADER + 0x1000;
const RANDOM: u64 = KEY + 32;
const SEQ: u64 = KEY + 48;
const BUF: u64 = HEADER + 0x20000;
const BUFFER_SIZE: u64 = 0x20000;
const CIPHER: u64 = 0xd020_0000;
const PLAIN: u64 = 0xd040_0000;
// Beide Formate nutzen dieselben Sektoren für Nutzdaten. Der größere
// Blockindex passt noch vollständig zwischen die beiden Metadatensätze.
const LARGE_MAGIC: u64 = 0x3730544c5541564c; // LVAULT07
pub fn size() -> u64 {
    if get(CONTROL + 80) == 1 {
        512 << 20
    } else {
        SIZE
    }
}
pub fn max_file() -> u64 {
    if size() == SIZE {
        MAX_FILE
    } else {
        (384 << 20) + 32
    }
}
fn meta_len() -> u64 {
    if get(HEADER) == LARGE_MAGIC {
        0x190000
    } else {
        0x150000
    }
}
const MAP: u64 = PLAIN + PREFIX - NOTE;
const DATA: u64 = 6 << 20;
const BLOCK: u64 = 65536;
fn blocks_count() -> u64 {
    (size() - DATA) >> 16
}
const LOOKUP: u64 = 0xd080_0000;
pub const STAGE: u64 = 0xd180_0000;
const MAX: u64 = 0xffff_ffff_ffff_ffff;
const FIRST: u64 = 0x200000;
const SECOND: u64 = 0x400000;

fn get(p: u64) -> u64 {
    unsafe { read(p) }
}
fn set(p: u64, v: u64) {
    unsafe {
        write(p, v);
    }
}
pub fn mode() -> bool {
    get(CONTROL) == MODE
}
pub fn classic() -> bool {
    get(CONTROL) == 0
}
pub fn importing() -> bool {
    get(CONTROL + 56) == 1
}

// Nur für die festen Kernelbereiche bzw. durch den Aufrufer geprüfte
// Transfers. Für letzte Teilblöcke sind beliebige Längen zulässig.
pub fn copy(dst: u64, src: u64, n: u64) {
    let mut i = 0u64;
    if (dst | src) & 7 == 0 {
        while i + 8 <= n {
            set(dst + i, get(src + i));
            i = i + 8;
        }
    }
    while i < n {
        unsafe {
            put(dst + i, byte(src + i));
        }
        i = i + 1;
    }
}
pub fn clear(dst: u64, n: u64) {
    let mut i = 0u64;
    while i + 8 <= n {
        set(dst + i, 0);
        i = i + 8;
    }
    while i < n {
        unsafe {
            put(dst + i, 0);
        }
        i = i + 1;
    }
}
fn equal(a: u64, b: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(a + i) != get(b + i) {
            return false;
        }
        i = i + 8;
    }
    true
}
fn zeros(a: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(a + i) != 0 {
            return false;
        }
        i = i + 8;
    }
    true
}
pub fn wipe() {
    clear(CONTROL + 8, 48);
    clear(KEY, 56);
    if mode() {
        clear(BUF, BUFFER_SIZE);
        clear(PLAIN, 0x190000);
        clear(CACHE + NOTE, PREFIX - NOTE);
    }
}

// Je Gaststart kommen 128 frische Zufallsbits vom Host. Auch bei einem
// abgebrochenen Schreibvorgang wird kein Zählerwert erneut ausgegeben.
fn nonce(dst: u64) -> bool {
    let seq = get(SEQ);
    if seq == MAX {
        return false;
    }
    copy(dst, RANDOM, 16);
    set(dst + 16, seq);
    set(SEQ, seq + 1);
    true
}
fn slot() -> u64 {
    if get(HEADER + 8) == 0 {
        FIRST
    } else {
        SECOND
    }
}
fn check(dev: u64, offset: u64, src: u64, len: u64) -> bool {
    let mut i = 0u64;
    while i < len {
        let n = if len - i > BUFFER_SIZE {
            BUFFER_SIZE
        } else {
            len - i
        };
        if !storage::io(dev, IN, offset + i, n, BUF) {
            return false;
        }
        if src == 0 {
            if !zeros(BUF, n) {
                return false;
            }
        } else if !equal(BUF, src + i, n) {
            return false;
        }
        i = i + n;
    }
    true
}
pub fn unchanged(dev: u64) -> bool {
    check(dev, 0, HEADER, SECTOR) && check(dev, slot(), CIPHER, meta_len())
}
fn transfer(dev: u64, op: u64) -> bool {
    let mut i = 0u64;
    while i < meta_len() {
        let n = if meta_len() - i > BUFFER_SIZE {
            BUFFER_SIZE
        } else {
            meta_len() - i
        };
        if !storage::io(dev, op, slot() + i, n, CIPHER + i) {
            return false;
        }
        i = i + n;
    }
    true
}

pub fn commit(dev: u64) -> bool {
    if !blocks::index() {
        return false;
    }
    copy(PLAIN, CACHE + NOTE, PREFIX - NOTE);
    let next = if get(HEADER) == MAGIC || get(HEADER) == LARGE_MAGIC {
        1 - get(HEADER + 8)
    } else {
        0u64
    };
    clear(HEADER, SECTOR);
    set(HEADER, if size() == SIZE { MAGIC } else { LARGE_MAGIC });
    copy(CIPHER, PLAIN, meta_len());
    set(HEADER + 8, next);
    // Fester Selektor. Alle Bytes vor dem Tag gehören zu den Zusatzdaten.
    // Bis zur Veröffentlichung bleibt die alte Generation vollständig lesbar.
    nonce(HEADER + 16)
        && crypto::seal(
            KEY,
            HEADER + 16,
            HEADER,
            496,
            CIPHER,
            meta_len(),
            HEADER + 496,
        )
        && transfer(dev, OUT)
        && storage::flush(dev)
        && check(dev, slot(), CIPHER, meta_len())
        && storage::io(dev, OUT, 0, SECTOR, HEADER)
        && storage::flush(dev)
        && check(dev, 0, HEADER, SECTOR)
}

fn legacy(template: u64) -> bool {
    // Der 0.5-Import liest nur aus der Kopie des Hostsystems im Gast-RAM.
    copy(CACHE + INDEX, LEGACY + INDEX, PREFIX - INDEX);
    lumafs::prepare_disk(template, LEGACY + NOTE, false)
        && lumafs::restore()
        && equal(CACHE, LEGACY, PREFIX)
        && zeros(LEGACY + PREFIX, crate::exfat::SIZE - PREFIX)
}
fn initialize(dev: u64, template: u64) -> bool {
    if !check(dev, 0, 0, size()) {
        return false;
    }
    clear(PLAIN, 0x190000);
    clear(CACHE + INDEX, PREFIX - INDEX);
    let import = importing();
    if import {
        let valid = legacy(template);
        clear(LEGACY, crate::exfat::SIZE);
        if !valid {
            return false;
        }
    } else if !lumafs::prepare_disk(template, PLAIN, true) {
        return false;
    }
    if !commit(dev) {
        return false;
    }
    if import {
        say!(b"VAULT IMPORT PASS\r\n\0");
    }
    if size() == SIZE {
        say!(b"STORAGE NEW LumaFS06 encrypted=on disk=256MiB\r\n\0");
    } else {
        say!(b"STORAGE NEW LumaFS07 encrypted=on disk=512MiB\r\n\0");
    }
    true
}
pub fn mount(dev: u64, template: u64) -> bool {
    copy(KEY, CONTROL + 8, 48);
    clear(CONTROL + 8, 48);
    set(SEQ, 1);
    if zeros(KEY, 32)
        || zeros(RANDOM, 16)
        || get(CONTROL + 56) > 1
        || !storage::io(dev, IN, 0, SECTOR, HEADER)
    {
        return false;
    }
    if zeros(HEADER, SECTOR) {
        return initialize(dev, template);
    }
    // Nur ein explizit vergrößertes Arbeitsabbild darf mit altem Kopf
    // auf einem großen Gerät öffnen. Das Original bleibt bis zum Erfolg erhalten.
    let growing = get(CONTROL + 88) == 1 && size() != SIZE;
    let expected = if size() == SIZE || growing {
        MAGIC
    } else {
        LARGE_MAGIC
    };
    if importing() || get(HEADER) != expected || get(HEADER + 8) > 1 || !transfer(dev, IN) {
        return false;
    }
    copy(PLAIN, CIPHER, meta_len());
    if !crypto::open(
        KEY,
        HEADER + 16,
        HEADER,
        496,
        PLAIN,
        meta_len(),
        HEADER + 496,
    ) {
        return false;
    }
    if growing {
        let keep = PREFIX - NOTE + ((SIZE - DATA) >> 16) * 64;
        clear(PLAIN + keep, 0x190000 - keep);
    }
    // Ein versehentlich wiederverwendeter Sitzungswert darf keine neue
    // Verschlüsselung mit dem Zählerstand des letzten Starts auslösen.
    if equal(RANDOM, HEADER + 16, 16) {
        return false;
    }
    // Keine Längen, Namen oder Referenzen auswerten, bevor AEAD erfolgreich ist.
    copy(CACHE + INDEX, PLAIN + INDEX - NOTE, PREFIX - INDEX);
    if !lumafs::prepare_disk(template, PLAIN, false)
        || !lumafs::restore()
        || !equal(CACHE + NOTE, PLAIN, PREFIX - NOTE)
        || !blocks::index()
    {
        return false;
    }
    if size() == SIZE {
        say!(b"STORAGE OPEN LumaFS06 encrypted=on disk=256MiB\r\n\0");
    } else {
        say!(b"STORAGE OPEN LumaFS07 encrypted=on disk=512MiB\r\n\0");
    }
    true
}

#[path = "vault/blocks.rs"]
mod blocks;
pub use self::blocks::{available, blocks_for, erase, load, patch, store};

// LVAULT07 reserviert hinter dem Blockindex 32 KiB für die CLI-Identität.
// Kein LumaFS-Pfad referenziert diesen Teil der authentisierten Metadaten.
const IDENTITY: u64 = PLAIN + 0x188000;
const AUTH_MAGIC: u64 = 0x31485455414d554c;
pub fn load_identity(dst: u64, cap: u64) -> u64 {
    if get(HEADER) != LARGE_MAGIC || MAP + blocks_count() * 64 > IDENTITY {
        return MAX;
    }
    if get(IDENTITY) == 0 {
        return 0;
    }
    let n = get(IDENTITY + 8);
    if get(IDENTITY) != AUTH_MAGIC || n == 0 || n > 32752 || n > cap {
        return MAX;
    }
    copy(dst, IDENTITY + 16, n);
    n
}
pub fn store_identity(p: u64, n: u64) -> bool {
    if get(HEADER) != LARGE_MAGIC || MAP + blocks_count() * 64 > IDENTITY || n > 32752 {
        return false;
    }
    if !storage::begin() {
        return false;
    }
    clear(IDENTITY, 32768);
    if n != 0 {
        set(IDENTITY, AUTH_MAGIC);
        set(IDENTITY + 8, n);
        copy(IDENTITY + 16, p, n);
    }
    storage::commit(false)
}
