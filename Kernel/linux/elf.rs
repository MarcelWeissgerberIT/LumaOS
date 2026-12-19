//! Statische AArch64-Programme. Nur PT_LOAD erzeugt Abbildungen. ELF- und
//! Programmköpfe werden geprüft, bevor der Lader Nutzerseiten anfordert.
use crate::memory::byte;

const LIMIT: u64 = 384 * 1024 * 1024;
const END: u64 = 0x2000_0000;
const LOAD: u64 = 1;
const NOTE: u64 = 4;
const PHDR: u64 = 6;
const TLS: u64 = 7;
const EH_FRAME: u64 = 0x6474_e550;
const STACK: u64 = 0x6474_e551;
const RELRO: u64 = 0x6474_e552;

const MAGIC: u64 = 1;
const ABI: u64 = 2;
const PIE: u64 = 3;
const DYNAMIC: u64 = 4;
const SIZE: u64 = 5;
const FORMAT: u64 = 6;
const RIGHTS: u64 = 7;
const OVERLAP: u64 = 8;
const ENTRY: u64 = 9;
const UNSUPPORTED: u64 = 10;

// Auch eine nicht ausgerichtete Quelldatei ist zulässig. Die Aufrufer
// verwenden nur feste Felder innerhalb bereits geprüfter Köpfe.
fn le(addr: u64, bytes: u64) -> u64 {
    let mut i = 0u64;
    let mut value = 0u64;
    while i < bytes {
        value = value | (unsafe { byte(addr + i) } << (i * 8));
        i = i + 1;
    }
    value
}

// Der Kopf muss in genau einer Abbildung liegen. Dateidaten und Speicher
// beginnen darin am gleichen Versatz. Auch TLS und RELRO erzeugen hier
// keine eigenen Seiten. Alle LOAD-Grenzen sind bereits geprüft.
fn covered(table: u64, end: u64, header: u64) -> bool {
    let ty = le(header, 4);
    let off = le(header + 8, 8);
    let va = le(header + 16, 8);
    let len = le(header + 32, 8);
    let mem = le(header + 40, 8);
    let mut p = table;
    while p < end {
        if le(p, 4) == LOAD {
            let start = le(p + 8, 8);
            let base = le(p + 16, 8);
            let files = le(p + 32, 8);
            let span = le(p + 40, 8);
            if off >= start
                && len <= files
                && off - start <= files - len
                && mem <= span
                && off - start <= span - mem
                && va == base + (off - start)
            {
                let flags = le(p + 4, 4);
                if ty == TLS || ty == RELRO {
                    // Abrunden der ersten RELRO-Seite darf keine anderen
                    // beschreibbaren Daten des Segments sperren.
                    return flags == 6 && (ty != RELRO || va == base || va & 4095 == 0);
                }
                if ty == EH_FRAME {
                    return flags == 4 || flags == 5;
                }
                return true;
            }
        }
        p = p + 56;
    }
    false
}

/// Der Aufrufer hält den zusammenhängenden EL1-Puffer von der Prüfung bis
/// zum Ende des Ladens unverändert. Keine Adresse aus der Datei wird gelesen.
pub(super) fn check(src: u64, n: u64) -> u64 {
    if src == 0 || n > LIMIT || src > 0xffff_ffff_ffff_ffff - n {
        return SIZE;
    }
    if n < 4 || le(src, 4) != 0x464c_457f {
        return MAGIC;
    }
    if n < 64 {
        return SIZE;
    }
    let os = le(src + 7, 1);
    if le(src + 4, 2) != 0x0102
        || (os != 0 && os != 3)
        || le(src + 8, 8) != 0
        || le(src + 18, 2) != 183
        || le(src + 48, 4) != 0
    {
        return ABI;
    }
    let kind = le(src + 16, 2);
    if kind == 3 {
        return PIE;
    }
    if kind != 2 {
        return UNSUPPORTED;
    }
    let count = le(src + 56, 2);
    if le(src + 6, 1) != 1
        || le(src + 20, 4) != 1
        || le(src + 32, 8) != 64
        || le(src + 52, 2) != 64
        || le(src + 54, 2) != 56
        || count == 0
        || count > 16
    {
        return FORMAT;
    }
    let bytes = count * 56;
    if bytes > n - 64 {
        return SIZE;
    }
    // Abschnittsköpfe sind optional und werden nie geladen. Keine erweiterten
    // Indexformate und keine außerhalb der Datei liegende Tabelle.
    let sh = le(src + 40, 8);
    let stride = le(src + 58, 2);
    let sections = le(src + 60, 2);
    let names = le(src + 62, 2);
    if sh == 0 {
        if sections != 0 || names != 0 || (stride != 0 && stride != 64) {
            return FORMAT;
        }
    } else if sh < 64 + bytes
        || sh & 7 != 0
        || sh > n
        || stride != 64
        || sections == 0
        || sections >= 0xff00
        || sections * 64 > n - sh
        || names >= sections
    {
        return FORMAT;
    }
    let entry = le(src + 24, 8);
    let table = src + 64;
    let end = table + bytes;
    let mut p = table;
    let mut top = 0u64;
    let mut total = 0u64;
    let mut has_entry = false;
    let mut phdr = false;
    let mut stack = false;
    let mut tls = false;
    let mut relro = false;
    let mut eh_frame = false;
    while p < end {
        let ty = le(p, 4);
        let flags = le(p + 4, 4);
        let off = le(p + 8, 8);
        let va = le(p + 16, 8);
        let pa = le(p + 24, 8);
        let files = le(p + 32, 8);
        let mem = le(p + 40, 8);
        let align = le(p + 48, 8);
        // Dynamischer Linker und Interpreter sind nicht verfügbar.
        if ty == 2 || ty == 3 {
            return DYNAMIC;
        }
        if ty != LOAD
            && ty != PHDR
            && ty != NOTE
            && ty != STACK
            && ty != TLS
            && ty != RELRO
            && ty != EH_FRAME
        {
            return UNSUPPORTED;
        }
        if (ty == LOAD && flags != 4 && flags != 5 && flags != 6)
            || (ty == STACK && flags != 6)
            || (ty != LOAD && ty != STACK && flags != 4)
        {
            return RIGHTS;
        }
        if off > n || files > n - off {
            return SIZE;
        }
        if files > mem || (pa != 0 && pa != va) {
            return FORMAT;
        }
        if align > 1 {
            let mask = align - 1;
            if align > 0x20_0000 || align & mask != 0 || va & mask != off & mask {
                return FORMAT;
            }
        }
        if ty == LOAD {
            if mem == 0 || (align > 1 && align < 4096) || va & 4095 != off & 4095 {
                return FORMAT;
            }
            if va < 0x10000 || va >= END || mem > END - va {
                return SIZE;
            }
            // ELF ordnet PT_LOAD aufsteigend. Das Seitenende ist exklusiv.
            let first = (va >> 12) << 12;
            if first < top {
                return OVERLAP;
            }
            top = ((va + mem + 4095) >> 12) << 12;
            if top - first > LIMIT - total {
                return SIZE;
            }
            total = total + (top - first);
            if flags == 5 && entry >= va && files >= 4 && entry - va <= files - 4 {
                has_entry = true;
            }
        } else if ty == PHDR {
            if phdr || top != 0 || align != 8 || off != 64 || files != bytes || mem != bytes {
                return FORMAT;
            }
            phdr = true;
        } else if ty == TLS {
            // Statische TLS-Vorlage für die Laufzeit im Prozess. Der
            // Nullanteil gehört zur späteren Kopie des jeweiligen Threads.
            if tls || mem == 0 || align == 0 || align > 4096 || va & (align - 1) != 0 {
                return FORMAT;
            }
            if mem > 1024 * 1024 {
                return SIZE;
            }
            tls = true;
        } else if ty == RELRO {
            if va >= END || mem > END - va {
                return SIZE;
            }
            if relro || mem == 0 || align > 4096 || (va + mem) & 4095 != 0 {
                return FORMAT;
            }
            relro = true;
        } else if ty == EH_FRAME {
            // Nur die Lage des Unwind-Headers wird geprüft. Dessen Inhalt
            // interpretiert allein das Nutzerprogramm.
            if eh_frame || (align != 4 && align != 8) || off & 3 != 0 || files < 4 || files != mem {
                return FORMAT;
            }
            eh_frame = true;
        } else if ty == NOTE {
            if (align != 4 && align != 8)
                || off & 3 != 0
                || files < 12
                || files & 3 != 0
                || files != mem
            {
                return FORMAT;
            }
        } else {
            if stack || off != 0 || va != 0 || mem != 0 || align > 16 {
                return FORMAT;
            }
            stack = true;
        }
        p = p + 56;
    }
    if !has_entry || entry & 3 != 0 {
        return ENTRY;
    }
    p = table;
    while p < end {
        let ty = le(p, 4);
        if ty != LOAD && ty != STACK && !covered(table, end, p) {
            return FORMAT;
        }
        p = p + 56;
    }
    0
}
