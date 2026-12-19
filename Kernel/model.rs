//! CPU 0 verwaltet genau einen exklusiven Modellpool. Die anderen Kerne
//! verwenden weder seine Tabellen noch seine physischen Blöcke. Der Test
//! ruft den Dienst nur im Kernel-Adressraum ohne Präemption auf.
//!
//! Das Verzeichnis belegt einen Frame. Darin liegen acht Zeiger auf je
//! 512 Slot-Einträge, eine Bitmap für 2048 physische Blöcke und
//! die registrierten TTBR0-Basisadressen nach ASID. Die Reservierung kostet
//! also 36 KiB, unabhängig vom Umfang der tatsächlich geladenen Gewichte.
use crate::ensure;
use crate::memory::{read, write, Frames, PAGE, SYSTEM};
use crate::mmu::Space;

pub const BASE: u64 = 0x10_0000_0000;
pub const SIZE: u64 = 0x2_0000_0000;
pub const BLOCK: u64 = 0x20_0000;
const POOL: u64 = 0x1_0000_0000;
const CAPACITY: u64 = 0x1_0000_0000;
const GROUPS: u64 = SIZE >> 30;
const BITMAP: u64 = 64;
const CLIENTS: u64 = 512;
const SEALED: u64 = 1;
const READER: u64 = 2;
const PA_MASK: u64 = 0xf_ffe0_0000;
// Das Gültigkeitsbit ist 0. Bei Zugriff bleibt der L1-Fehler erhalten.
// Space::destroy erkennt so auch eine Bindung ohne residente Gewichte.
const RESERVED: u64 = 1u64 << 55;
// L2-Block, Normal WB, AF, inner-shareable, EL0/EL1 RO, nG, PXN, UXN.
const ATTR: u64 = 1 | 0x700 | 0xc0 | (1 << 11) | (1 << 53) | (1 << 54);
extern "C" {
    static mut __model_claimed: u64;
    fn fill_frame(pa: u64, value: u64);
}

fn scrub(pa: u64) {
    ensure(
        pa >= POOL && pa < POOL + CAPACITY && pa & (BLOCK - 1) == 0,
        0x600,
    );
    let mut i = 0u64;
    while i < BLOCK {
        unsafe {
            fill_frame(pa + i, 0);
        }
        i = i + PAGE;
    }
    unsafe {
        asm!("dsb ishst", options(nostack));
    }
}

fn flush(asid: u64) {
    unsafe {
        asm!("dsb ishst", "tlbi aside1is, {}", "dsb ish", "isb",
             in(reg)(asid << 48), options(nostack));
    }
}

// Ein gültiger Eintrag besteht aus der auf 2 MiB ausgerichteten PA, dem Siegel
// in Bit 0 und einem Leserzähler ab Bit 1. Null heißt nicht resident.
pub struct Model {
    directory: u64,
    limit: u64,
    resident: u64,
    clients: u64,
}

impl Model {
    pub fn new() -> Self {
        Self {
            directory: 0,
            limit: 0,
            resident: 0,
            clients: 0,
        }
    }

    pub fn reserve(&mut self, frames: &mut Frames, limit: u64) -> bool {
        let cpu: u64;
        unsafe {
            asm!("mrs {}, mpidr_el1", out(reg)cpu, options(nostack));
        }
        if cpu & 255 != 0
            || self.directory != 0
            || limit == 0
            || limit > CAPACITY
            || limit & (BLOCK - 1) != 0
            || frames.free < GROUPS + 1
        {
            return false;
        }
        // Auf diesem Port hat ausschließlich der Bootkern Zugriff.
        unsafe {
            if __model_claimed != 0 {
                return false;
            }
            __model_claimed = 1;
        }
        self.directory = frames.need(SYSTEM);
        let mut i = 0u64;
        while i < GROUPS {
            unsafe {
                write(self.directory + i * 8, frames.need(SYSTEM));
            }
            i = i + 1;
        }
        self.limit = limit;
        true
    }

    pub fn resident(&self) -> u64 {
        self.resident
    }

    fn slot(&self, offset: u64) -> u64 {
        if self.directory == 0 || offset >= SIZE || offset & (BLOCK - 1) != 0 {
            return 0;
        }
        let page = unsafe { read(self.directory + (offset >> 30) * 8) };
        page + ((offset >> 21) & 511) * 8
    }

    fn bit_word(&self, n: u64) -> u64 {
        self.directory + BITMAP + (n >> 6) * 8
    }

    // Bevorzugt den gleich nummerierten Platz modulo Poolgröße. Bei einer
    // Kollision wird mit Umlauf gesucht. Kein Zugriff auf ungenutztes Pool-RAM.
    pub fn commit(&mut self, offset: u64) -> bool {
        let slot = self.slot(offset);
        if slot == 0 || self.resident >= self.limit || unsafe { read(slot) } != 0 {
            return false;
        }
        let count = CAPACITY >> 21;
        let mut i = 0u64;
        while i < count {
            let n = ((offset >> 21) + i) & (count - 1);
            let word = self.bit_word(n);
            let bit = 1u64 << (n & 63);
            let busy = unsafe { read(word) };
            if busy & bit == 0 {
                let pa = POOL + n * BLOCK;
                scrub(pa);
                unsafe {
                    write(word, busy | bit);
                    write(slot, pa);
                }
                self.resident = self.resident + BLOCK;
                return true;
            }
            i = i + 1;
        }
        false
    }

    // Nur der Kernel darf den Ladezustand verändern. Kein Aufrufer erhält
    // für den Upload einen unbeschränkten Schreibzeiger in den Pool.
    pub fn store(&mut self, offset: u64, value: u64) -> bool {
        if offset >= SIZE || offset & 7 != 0 {
            return false;
        }
        let slot = self.slot((offset >> 21) << 21);
        if slot == 0 {
            return false;
        }
        let state = unsafe { read(slot) };
        if state == 0 || state & SEALED != 0 {
            return false;
        }
        unsafe {
            write(state + (offset & (BLOCK - 1)), value);
        }
        true
    }

    pub fn seal(&mut self, offset: u64) -> bool {
        let slot = self.slot(offset);
        if slot == 0 {
            return false;
        }
        let state = unsafe { read(slot) };
        if state == 0 || state & SEALED != 0 {
            return false;
        }
        unsafe {
            asm!("dsb ishst", options(nostack));
            write(slot, state | SEALED);
        }
        true
    }

    pub fn evict(&mut self, offset: u64) -> bool {
        let slot = self.slot(offset);
        if slot == 0 {
            return false;
        }
        let state = unsafe { read(slot) };
        if state == 0 || state & (BLOCK - 1) >= READER {
            return false;
        }
        let pa = state & PA_MASK;
        scrub(pa);
        let n = (pa - POOL) >> 21;
        let word = self.bit_word(n);
        let bit = 1u64 << (n & 63);
        let busy = unsafe { read(word) };
        ensure(busy & bit != 0 && self.resident >= BLOCK, 0x601);
        unsafe {
            write(slot, 0);
            write(word, busy - bit);
        }
        self.resident = self.resident - BLOCK;
        true
    }

    fn client(&self, vm: &Space) -> u64 {
        if self.directory == 0 || vm.owner == 0 || vm.owner > 255 || vm.root_pa() == 0 {
            return 0;
        }
        self.directory + CLIENTS + vm.owner * 8
    }

    fn attached(&self, vm: &Space) -> bool {
        let client = self.client(vm);
        client != 0 && unsafe { read(client) == vm.root_pa() }
    }

    fn l1(vm: &Space, offset: u64) -> u64 {
        vm.root_pa() + ((BASE + offset) >> 30) * 8
    }

    // L1-Einträge 64..71 sind exklusiv für Modelle reserviert. Eine
    // zugehörige L2-Tabelle wird erst für den ersten Leser benötigt.
    pub fn attach(&mut self, vm: &Space) -> bool {
        let client = self.client(vm);
        if client == 0 || unsafe { read(client) } != 0 {
            return false;
        }
        let mut i = 0u64;
        while i < GROUPS {
            if unsafe { read(Self::l1(vm, i << 30)) } != 0 {
                return false;
            }
            i = i + 1;
        }
        i = 0;
        while i < GROUPS {
            unsafe {
                write(Self::l1(vm, i << 30), RESERVED);
            }
            i = i + 1;
        }
        unsafe {
            write(client, vm.root_pa());
        }
        self.clients = self.clients + 1;
        true
    }

    pub fn map(&mut self, frames: &mut Frames, vm: &Space, offset: u64) -> bool {
        let slot = self.slot(offset);
        if slot == 0 || !self.attached(vm) {
            return false;
        }
        let state = unsafe { read(slot) };
        if state & SEALED == 0 {
            return false;
        }
        let parent = Self::l1(vm, offset);
        let mut table = unsafe { read(parent) };
        if table == RESERVED {
            let page = frames.take(SYSTEM);
            if page == 0 {
                return false;
            }
            table = page | 3;
            unsafe {
                asm!("dsb ishst", options(nostack));
                write(parent, table);
            }
        }
        ensure(table & 4095 == 3, 0x602);
        let leaf = (table - 3) + ((offset >> 21) & 511) * 8;
        if unsafe { read(leaf) } != 0 {
            return false;
        }
        ensure((state & (BLOCK - 1)) >> 1 < self.clients, 0x603);
        unsafe {
            write(slot, state + READER);
            write(leaf, (state & PA_MASK) | ATTR);
        }
        flush(vm.owner);
        true
    }

    fn drop_reader(&mut self, slot: u64, desc: u64) {
        let state = unsafe { read(slot) };
        ensure(
            state & (BLOCK - 1) >= READER
                && state & SEALED != 0
                && desc == ((state & PA_MASK) | ATTR),
            0x604,
        );
        unsafe {
            write(slot, state - READER);
        }
    }

    pub fn unmap(&mut self, vm: &Space, offset: u64) -> bool {
        let slot = self.slot(offset);
        if slot == 0 || !self.attached(vm) {
            return false;
        }
        let table = unsafe { read(Self::l1(vm, offset)) };
        if table == RESERVED {
            return false;
        }
        ensure(table & 4095 == 3, 0x605);
        let leaf = (table - 3) + ((offset >> 21) & 511) * 8;
        let desc = unsafe { read(leaf) };
        if desc == 0 {
            return false;
        }
        unsafe {
            write(leaf, 0);
        }
        flush(vm.owner);
        self.drop_reader(slot, desc);
        true
    }

    // Vor Space::destroy ausführen, auch nach einem EL0-Fehler. Erst den
    // Unterbaum abtrennen und TLB leeren, dann Referenzen und Frames freigeben.
    pub fn detach(&mut self, frames: &mut Frames, vm: &Space) -> bool {
        if !self.attached(vm) {
            return false;
        }
        let mut i = 0u64;
        while i < GROUPS {
            let parent = Self::l1(vm, i << 30);
            let table = unsafe { read(parent) };
            unsafe {
                write(parent, 0);
            }
            if table != RESERVED {
                ensure(table & 4095 == 3, 0x606);
                flush(vm.owner);
                let mut j = 0u64;
                while j < 512 {
                    let desc = unsafe { read((table - 3) + j * 8) };
                    if desc != 0 {
                        let slot = self.slot((i << 30) + j * BLOCK);
                        self.drop_reader(slot, desc);
                    }
                    j = j + 1;
                }
                frames.put(SYSTEM, table - 3);
            }
            i = i + 1;
        }
        unsafe {
            write(self.client(vm), 0);
        }
        self.clients = self.clients - 1;
        true
    }

    pub fn close(&mut self, frames: &mut Frames) -> bool {
        if self.directory == 0 || self.resident != 0 || self.clients != 0 {
            return false;
        }
        let mut i = 0u64;
        while i < GROUPS {
            frames.put(SYSTEM, unsafe { read(self.directory + i * 8) });
            i = i + 1;
        }
        frames.put(SYSTEM, self.directory);
        self.directory = 0;
        self.limit = 0;
        unsafe {
            __model_claimed = 0;
        }
        true
    }
}
