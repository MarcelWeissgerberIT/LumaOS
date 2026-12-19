//! Feste EL0-Abbilder, deren Lebensdauer CPU 0 verwaltet. Die Instanzen besitzen je einen eigenen
//! Adressraum, private Datenseiten und einen 64-KiB-Stack mit Schutzlücke.
//! Der Aufruf ist synchron. Nur svc #0 mit x8=0 beendet ihn regulär.
//! Weder Dateipfade noch Adressen aus dem Gast werden in EL1 dereferenziert.
use crate::ensure;
use crate::memory::{read, write, Frames, PAGE};
use crate::mmu::{self, CODE, USER_RW, USER_RX};

extern "C" {
    static __apps_start: u8;
    static __apps_end: u8;
    static __llm_start: u8;
    static __llm_end: u8;
    static __probe_start: u8;
    static __probe_end: u8;
    static __weights_start: u8;
    static __weights_end: u8;
    fn timer_init();
    fn timer_stop();
    fn run_user(ctx: u64, deadline: u64) -> u64;
    fn run_model(ctx: u64, deadline: u64) -> u64;
    fn model_registers_clean() -> u64;
}

const DATA: u64 = 0x80080000;
const TOP: u64 = 0x80200000;
const STACK: u64 = 16;
const MODEL: u64 = 6;
pub const AGENT: u64 = 9;
pub const BROWSER: u64 = 10;
pub fn cores() -> u64 {
    match unsafe { read(CONFIG + 24) } {
        1 => 1,
        4 => 4,
        _ => {
            if gguf() == 0 {
                1
            } else {
                4
            }
        }
    }
}
// Der Loader stellt GGUF oberhalb des Testpools bereit. Keine dieser
// physischen Seiten ist in der gemeinsamen EL1-Tabelle abgebildet.
const EXTERNAL: u64 = 0x200000000;
const LIMIT: u64 = 0x200000000;
const CONFIG: u64 = 0xc300d000;
const GIB: u64 = 0x40000000;
pub fn gguf() -> u64 {
    let n = unsafe { read(CONFIG) };
    if n >= 24 && n <= LIMIT {
        n
    } else {
        0
    }
}
fn tokens() -> u64 {
    let n = unsafe { read(CONFIG + 8) };
    if n >= 1 && n <= 64 {
        n
    } else {
        8
    }
}
const TEST_APP: u64 = 7;
const TEST_MODEL: u64 = 8;
const WEIGHTS: u64 = 0x90000000;
const SCRATCH: u64 = 0x81000000;
const MAX_SCRATCH: u64 = 64 * 1024 * 1024;
const BLOCK: u64 = 0x200000;
const MASK: u64 = 0xfffff000;
const TABLE: u64 = 3;
const USER_RO: u64 = USER_RX | (1u64 << 54);
const FAILED: u64 = 0xffffffffffffffff;
const TIMEOUT: u64 = 1u64 << 32;
const DENIED: u64 = 2u64 << 32;
const INTERRUPT: u64 = 3u64 << 32;

// CPU 0 verwaltet die ASIDs 128..137 und für externe Apps 138.
// Der Scheduler nutzt 1..64.
// Löschen eines Bits erst nach vollständiger TLB-Invalidierung.
extern "C" {
    static mut __program_asids: u64;
}

fn weight_bytes() -> u64 {
    (&raw const __weights_end) as u64 - (&raw const __weights_start) as u64
}
fn has_model(mode: u64) -> bool {
    mode == MODEL || mode == TEST_MODEL
}
fn pages(mode: u64) -> u64 {
    // Beim Sprachmodell ist nur die Ein-/Ausgabeseite über page() erreichbar.
    if has_model(mode) {
        1
    } else if mode == BROWSER {
        32
    } else {
        8
    }
}

// Nur der fest eingebettete LumaLM-Header wird in EL1 gelesen. Die festen
// Obergrenzen gelten vor der ersten Multiplikation, auch für fremde Header.
// Rückgabe in 4-KiB-Seiten einschließlich des Key-/Value-Speichers.
fn scratch_pages() -> u64 {
    let source = (&raw const __weights_start) as u64;
    let bytes = weight_bytes();
    if bytes < 64 {
        return 0;
    }
    unsafe {
        if read(source) != 0x31304d4c414d554c || read(source + 48) != 32 || read(source + 56) != 0 {
            return 0;
        }
        let words = read(source + 8);
        let d = read(source + 16);
        let hidden = read(source + 24);
        let layers = read(source + 32);
        let context = read(source + 40);
        if words < 4
            || words > 131072
            || d == 0
            || d > 4096
            || hidden == 0
            || hidden > 16384
            || layers == 0
            || layers > 64
            || context < 3
            || context > 8192
        {
            return 0;
        }
        let params = (2 * words + context + layers * (4 * d + 2 * hidden)) * d;
        let need = 4 * (4 * d + hidden + context + 2 * layers * context * d);
        if bytes != 64 + 32 * words + 4 * params || need > MAX_SCRATCH {
            return 0;
        }
        (need + PAGE - 1) >> 12
    }
}

// Nur tatsächlich benötigte L3-Tabellen anlegen. Der Bereich beginnt an
// einer 2-MiB-Grenze. Davor und danach bleiben nicht zugeordnete Seiten.
fn scratch_entry(l2: u64, page: u64) -> u64 {
    l2 + (((SCRATCH - CODE) >> 21) + (page >> 9)) * 8
}

fn map_scratch(frames: &mut Frames, asid: u64, l2: u64, count: u64) {
    let mut i = 0u64;
    let mut table = 0u64;
    while i < count {
        unsafe {
            if i & 511 == 0 {
                table = frames.need(asid);
                write(scratch_entry(l2, i), table | TABLE);
            }
            write(table + (i & 511) * 8, frames.need(asid) | USER_RW);
        }
        i = i + 1;
    }
}

fn release_scratch(frames: &mut Frames, asid: u64, l2: u64, count: u64) {
    // Nach der ASID-Invalidierung rückwärts freigeben, jede Tabelle
    // erst nach ihrer letzten Datenseite. frames.put löscht den Inhalt.
    let mut i = count;
    while i > 0 {
        i = i - 1;
        unsafe {
            let table = read(scratch_entry(l2, i)) & MASK;
            frames.put(asid, read(table + (i & 511) * 8) & MASK);
            if i & 511 == 0 {
                frames.put(asid, table);
            }
        }
    }
}

fn map_rx(l3: u64, start: u64, end: u64) {
    ensure(
        start & (PAGE - 1) == 0 && end > start && end - start <= DATA - CODE,
        0xb01,
    );
    let mut at = start;
    while at < end {
        unsafe {
            write(l3 + ((at - start) >> 12) * 8, at | USER_RX);
        }
        at = at + PAGE;
    }
}

// Große Bereiche verwenden je eine L1-Abbildung pro ganzem GiB.
// Die letzte unvollständige Region besteht aus 2-MiB-Blöcken und
// höchstens einer L3-Tabelle. Unbenutzte Einträge bleiben ungültig.
fn region(l2: u64, tail: u64, index: u64, source: u64, size: u64) {
    ensure(
        source & (BLOCK - 1) == 0 && size != 0 && index * BLOCK + size <= GIB,
        0xb02,
    );
    let mut pos = 0u64;
    let mut slot = l2 + index * 8;
    unsafe {
        while pos + BLOCK <= size {
            write(slot, (source + pos) | (USER_RO - 2));
            slot = slot + 8;
            pos = pos + BLOCK;
        }
        if pos < size {
            ensure(tail != 0, 0xb30);
            write(slot, tail | TABLE);
            let mut pte = tail;
            while pos < size {
                write(pte, (source + pos) | USER_RO);
                pte = pte + 8;
                pos = pos + PAGE;
            }
        }
    }
}

fn external(root: u64, partial: u64, tail: u64, size: u64) {
    let mut n = 0u64;
    while n + GIB <= size {
        let pa = EXTERNAL + n;
        unsafe {
            write(root + (pa >> 30) * 8, pa | (USER_RO - 2));
        }
        n = n + GIB;
    }
    if n < size {
        let pa = EXTERNAL + n;
        unsafe {
            write(root + (pa >> 30) * 8, partial | TABLE);
        }
        region(partial, tail, 0, pa, size - n);
    }
}

// Die ersten 288 Byte des Frames gehören run_user. Danach folgen nur
// EL1-Daten. Der Kernel verwaltet pro Instanz genau einen kleinen Handle.
pub struct Program {
    ctx: u64,
}

impl Program {
    fn mode(&self) -> u64 {
        unsafe { read(self.ctx + 288) }
    }
    fn kernel(&self) -> u64 {
        unsafe { read(self.ctx + 296) }
    }
    fn root(&self) -> u64 {
        unsafe { read(self.ctx + 304) }
    }
    fn l2(&self) -> u64 {
        unsafe { read(self.ctx + 312) }
    }
    fn l3(&self) -> u64 {
        unsafe { read(self.ctx + 320) }
    }
    fn tail(&self) -> u64 {
        unsafe { read(self.ctx + 328) }
    }
    fn fault(&self) -> u64 {
        unsafe { read(self.ctx + 336) }
    }
    fn address(&self) -> u64 {
        unsafe { read(self.ctx + 344) }
    }
    fn scratch(&self) -> u64 {
        unsafe { read(self.ctx + 352) }
    }

    fn threads(&self) -> u64 {
        unsafe { read(self.ctx + 376) }
    }

    pub fn rows(&self, cpu: u64) -> u64 {
        // Bei einem abgebrochenen Auftrag kann x0 noch einen Zwischenwert
        // enthalten. Nur nach einem regulären SVC als Zähler veröffentlichen.
        if self.ctx == 0 || self.mode() != MODEL || self.fault() != 0 || cpu >= self.threads() {
            return 0;
        }
        unsafe {
            // Der erste Thread liefert die Ausgabelänge in x0, die übrigen
            // liefern die Zahl ihrer Zeilen jeweils selbst beim SVC.
            if cpu == 0 {
                read(self.page(0) + 512 + 128 + 24)
            } else {
                read(self.ctx + cpu * 512)
            }
        }
    }

    /// Eine Instanz pro ID. Der Browser verwendet das App-Abbild.

    pub fn create(frames: &mut Frames, kernel: u64, mode: u64) -> Self {
        ensure(
            (mode >= 1 && mode <= MODEL) || mode == AGENT || mode == BROWSER,
            0xb03,
        );
        Self::load(frames, kernel, mode)
    }

    fn load(frames: &mut Frames, kernel: u64, mode: u64) -> Self {
        let n = if mode == MODEL { cores() } else { 1 };
        Self::configured(frames, kernel, mode, n, false)
    }

    pub fn embedded(frames: &mut Frames, kernel: u64, n: u64) -> Self {
        Self::configured(frames, kernel, MODEL, n, true)
    }

    fn configured(
        frames: &mut Frames,
        kernel: u64,
        mode: u64,
        threads: u64,
        embedded: bool,
    ) -> Self {
        ensure(crate::smp::id() == 0 && mode > 0 && mode <= BROWSER, 0xb04);
        ensure(threads == 1 || (mode == MODEL && threads == 4), 0xb42);
        let count = pages(mode);
        let model = has_model(mode);
        let asid = 127 + mode;
        let bit = 1u64 << mode;
        let ext = if mode == MODEL && !embedded {
            gguf()
        } else {
            0u64
        };
        let weights = if ext > 0 { ext } else { weight_bytes() };
        let extra_table = if ext & (GIB - 1) != 0 { 1u64 } else { 0 };
        let scratch = if ext > 0 {
            48 * 256
        } else {
            match mode {
                MODEL => scratch_pages(),
                TEST_MODEL => 2,
                _ => 0u64,
            }
        };
        let extra = if model && weights & (BLOCK - 1) != 0 {
            1u64
        } else {
            0
        };
        // Vollständiger Bedarf vor jeder Reservierung auf CPU 0. So muss
        // bei einer Ablehnung kein teilweise aufgebauter Baum abgebaut werden.
        let needed =
            4 + STACK * threads + count + extra + extra_table + scratch + ((scratch + 511) >> 9);
        unsafe {
            let available = __program_asids & bit == 0 && frames.free >= needed;
            if mode == MODEL && (!available || scratch == 0) {
                return Self { ctx: 0 };
            }
            ensure(available, 0xb05);
            __program_asids = __program_asids | bit;
        }
        let root = frames.need(asid);
        let l2 = frames.need(asid);
        let l3 = frames.need(asid);
        let ctx = frames.need(asid);
        let tail = if extra != 0 { frames.need(asid) } else { 0 };
        unsafe {
            // Identische globale EL1-Einträge. Slot 2 (0x80000000..0xbfffffff)
            // enthält ausschließlich die privaten, nicht globalen Gastübersetzungen.
            let mut offset = 0u64;
            while offset < 64 {
                write(
                    root + offset,
                    if offset == 16 {
                        l2 | TABLE
                    } else {
                        read(kernel + offset)
                    },
                );
                offset = offset + 8;
            }
            write(l2, l3 | TABLE);
            let mut i = 0u64;
            while i < count {
                write(
                    l3 + (((DATA - CODE) >> 12) + i) * 8,
                    frames.need(asid) | USER_RW,
                );
                i = i + 1;
            }
            let mut cpu = 0u64;
            while cpu < threads {
                i = 1;
                while i <= STACK {
                    // Ein nicht gesetzter L3-Eintrag trennt benachbarte Stacks.
                    write(
                        l3 + PAGE - (cpu * (STACK + 1) + i) * 8,
                        frames.need(asid) | USER_RW,
                    );
                    i = i + 1;
                }
                cpu = cpu + 1;
            }
        }
        if mode == TEST_APP || mode == TEST_MODEL {
            map_rx(
                l3,
                (&raw const __probe_start) as u64,
                (&raw const __probe_end) as u64,
            );
        } else if model {
            map_rx(
                l3,
                (&raw const __llm_start) as u64,
                (&raw const __llm_end) as u64,
            );
        } else {
            map_rx(
                l3,
                (&raw const __apps_start) as u64,
                (&raw const __apps_end) as u64,
            );
        }
        if model {
            if ext > 0 {
                let partial = if extra_table > 0 {
                    frames.need(asid)
                } else {
                    0u64
                };
                external(root, partial, tail, ext);
                unsafe {
                    write(ctx + 360, partial);
                    write(ctx + 368, ext);
                }
            } else {
                region(
                    l2,
                    tail,
                    (WEIGHTS - CODE) >> 21,
                    (&raw const __weights_start) as u64,
                    weight_bytes(),
                );
            }
            map_scratch(frames, asid, l2, scratch);
        }
        unsafe {
            write(ctx + 288, mode);
            write(ctx + 296, kernel);
            write(ctx + 304, root);
            write(ctx + 312, l2);
            write(ctx + 320, l3);
            write(ctx + 328, tail);
            write(ctx + 352, scratch);
            write(ctx + 376, threads);
        }
        Self { ctx }
    }

    pub fn page(&self, n: u64) -> u64 {
        if self.ctx == 0 || n >= pages(self.mode()) {
            return 0;
        }
        unsafe { read(self.l3() + (((DATA - CODE) >> 12) + n) * 8) & MASK }
    }

    /// Die privaten Seiten bleiben zwischen Aufrufen erhalten. Nach Fehlern
    /// ist nur noch das Freigeben und Neuerstellen einer Instanz zulässig.
    pub fn run(&mut self) -> u64 {
        if self.ctx == 0
            || self.fault() != 0
            || (self.mode() > MODEL && self.mode() != AGENT && self.mode() != BROWSER)
        {
            return FAILED;
        }
        if self.mode() == MODEL {
            let ext = unsafe { read(self.ctx + 368) };
            unsafe {
                let data = self.page(0);
                write(data + 392, if ext > 0 { tokens() } else { 0 });
                write(data + 400, self.threads());
                let mut offset = 512u64;
                while offset < 1152 {
                    write(data + offset, 0);
                    offset = offset + 8;
                }
            }
            self.dispatch(
                if ext > 0 { EXTERNAL } else { WEIGHTS },
                if ext > 0 { ext } else { weight_bytes() },
                DATA,
                SCRATCH,
                self.scratch() * PAGE,
            )
        } else {
            self.dispatch(self.mode(), DATA, 0, 0, 0)
        }
    }

    fn dispatch(&mut self, a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 {
        ensure(crate::smp::id() == 0 && self.ctx != 0, 0xb06);
        let model = has_model(self.mode());
        let ctx = self.ctx;

        unsafe {
            let mut i = 0u64;
            write(ctx + 336, 0);
            write(ctx + 344, 0);
            while i < 288 {
                write(ctx + i, 0);
                i = i + 8;
            }
            write(ctx, a);
            write(ctx + 8, b);
            write(ctx + 16, c);
            write(ctx + 24, d);
            write(ctx + 32, e);
            write(ctx + 248, TOP);
            write(ctx + 256, CODE);
            write(ctx + 264, 0x340);
            timer_init();
            mmu::switch(self.root() | ((127 + self.mode()) << 48));
            let hz: u64;
            let now: u64;
            asm!("isb","mrs {}, cntfrq_el0","mrs {}, cntpct_el0",out(reg)hz,out(reg)now,options(nostack));
            // Ein harter Abbruch, keine Verlängerung durch weitere Systemaufrufe.
            let ticks = if self.mode() == TEST_APP && a == 6 {
                hz >> 8
            } else if model && read(ctx + 368) > 0 {
                hz * 600
            } else if model {
                hz * 8
            } else {
                hz >> 1
            };
            let deadline = now + ticks;
            let team = self.threads() == 4;
            if team {
                crate::smp::start_model(
                    ctx,
                    self.root() | ((127 + MODEL) << 48),
                    deadline,
                    self.page(0),
                );
            }
            let trap = if model {
                run_model(ctx, deadline)
            } else {
                run_user(ctx, deadline)
            };
            let esr: u64;
            let far: u64;
            asm!("mrs {}, esr_el1","mrs {}, far_el1",out(reg)esr,out(reg)far,options(nostack));
            mmu::switch(self.kernel());
            timer_stop();
            let joined = !team || crate::smp::finish_model(self.page(0));
            if model {
                ensure(model_registers_clean() == 1, 0xb43);
            }
            if !joined {
                write(ctx + 336, INTERRUPT);
                return FAILED;
            }
            if trap == 1 {
                write(ctx + 336, TIMEOUT);
            } else if trap != 0 {
                write(ctx + 336, INTERRUPT);
            } else if esr >> 26 != 0x15 {
                write(ctx + 336, (1u64 << 34) | esr);
                write(ctx + 344, far);
            } else if esr & 65535 != 0
                || read(ctx + 64) != 0
                // PC nach svc aus dem festen EL0-Einstieg in build_program.sh.
                || ((self.mode() <= MODEL || self.mode() == AGENT || self.mode()==BROWSER) && read(ctx + 256) != CODE + 12)
            {
                write(ctx + 336, DENIED);
            } else {
                return read(ctx);
            }
        }
        FAILED
    }

    pub fn destroy(&mut self, frames: &mut Frames) {
        if self.ctx == 0 {
            return;
        }
        let active: u64;
        let asid = 127 + self.mode();
        let bit = 1u64 << self.mode();
        unsafe {
            asm!("mrs {}, ttbr0_el1",out(reg)active,options(nostack));
            ensure(
                crate::smp::id() == 0 && active == self.kernel() && __program_asids & bit != 0,
                0xb07,
            );
            asm!("dsb ishst","tlbi aside1is, {}","dsb ish","isb",in(reg)(asid<<48),options(nostack));
        }
        let mut i = 0u64;
        while i < pages(self.mode()) {
            frames.put(asid, self.page(i));
            i = i + 1;
        }
        let mut cpu = 0u64;
        while cpu < self.threads() {
            i = 1;
            while i <= STACK {
                frames.put(
                    asid,
                    unsafe { read(self.l3() + PAGE - (cpu * (STACK + 1) + i) * 8) } & MASK,
                );
                i = i + 1;
            }
            cpu = cpu + 1;
        }
        release_scratch(frames, asid, self.l2(), self.scratch());
        let partial = unsafe { read(self.ctx + 360) };
        if partial != 0 {
            frames.put(asid, partial);
        }
        if self.tail() != 0 {
            frames.put(asid, self.tail());
        }
        frames.put(asid, self.l3());
        frames.put(asid, self.l2());
        frames.put(asid, self.root());
        frames.put(asid, self.ctx);
        self.ctx = 0;
        unsafe {
            __program_asids = __program_asids - bit;
        }
    }

    fn probe(&mut self, action: u64, target: u64) -> u64 {
        ensure(self.mode() == TEST_APP || self.mode() == TEST_MODEL, 0xb08);
        self.dispatch(action, target, 0, 0, 0)
    }
    fn denied(&mut self, action: u64, target: u64, class: u64) {
        let reply = self.probe(action, target);
        let esr = self.fault() & 0xffffffff;
        let fsc = esr & 63;
        // Für Daten- und Befehlsabbrüche muss die Übersetzung existiert
        // haben und der Zugriff an den Seitenrechten gescheitert sein.
        let permission = (fsc == 14 || fsc == 15)
            && self.address() == target
            && (class != 0x24
                || (if action == 2 {
                    esr & 64 != 0
                } else {
                    esr & 64 == 0
                }));
        ensure(
            reply == FAILED && esr >> 26 == class && (class == 7 || permission),
            0xb10 + action,
        );
    }
}

fn checked_app(frames: &mut Frames, kernel: u64, id: u64) -> Program {
    let mut app = Program::create(frames, kernel, id);
    ensure(
        app.page(pages(id)) == 0
            && app.page(pages(id) - 1) != 0
            && unsafe { read(app.l2() + ((WEIGHTS - CODE) >> 21) * 8) } == 0
            && app.run() == 0
            && app.fault() == 0,
        0xb20 + id,
    );
    unsafe {
        write(app.page(pages(id) - 1), id);
    }
    app
}
fn finish_app(app: &mut Program, frames: &mut Frames) {
    ensure(
        unsafe { read(app.page(pages(app.mode()) - 1)) } == app.mode(),
        0xb26,
    );
    app.destroy(frames);
    ensure(app.page(0) == 0 && app.run() == FAILED, 0xb27);
}

pub fn test(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    let mut a = checked_app(frames, kernel, 1);
    let mut b = checked_app(frames, kernel, 2);
    let mut c = checked_app(frames, kernel, 3);
    let mut d = checked_app(frames, kernel, 4);
    let mut e = checked_app(frames, kernel, 5);
    let mut browser = checked_app(frames, kernel, BROWSER);
    let mut guest = Program::load(frames, kernel, TEST_APP);
    let mut model = Program::load(frames, kernel, TEST_MODEL);
    ensure(
        guest.probe(0, DATA) == 1
            && guest.probe(0, DATA) == 2
            && model.probe(0, DATA) == 1
            && model.probe(0, SCRATCH) == 1
            && model.probe(0, SCRATCH + PAGE) == 1
            && model.probe(0, SCRATCH) == 2
            && guest.probe(0, DATA) == 3,
        0xb28,
    );
    // Sieben erwartete Ablehnungen und eine separate Zeitüberschreitung.
    guest.denied(1, a.page(7), 0x24);
    guest.denied(2, CODE, 0x24);
    guest.denied(3, DATA, 0x20);
    guest.denied(4, 0, 7);
    ensure(
        guest.probe(5, 0) == FAILED && guest.fault() == DENIED,
        0xb29,
    );
    ensure(
        guest.probe(6, 0) == FAILED && guest.fault() == TIMEOUT,
        0xb2a,
    );
    ensure(
        model.probe(4, 0) == 0 && unsafe { model_registers_clean() } == 1,
        0xb2b,
    );
    ensure(
        model.probe(1, WEIGHTS) == unsafe { read((&raw const __weights_start) as u64) }
            && model.fault() == 0,
        0xb2c,
    );
    model.denied(2, WEIGHTS, 0x24);
    model.denied(3, WEIGHTS, 0x20);
    ensure(unsafe { model_registers_clean() } == 1, 0xb2d);
    guest.destroy(frames);
    model.destroy(frames);
    finish_app(&mut a, frames);
    finish_app(&mut b, frames);
    finish_app(&mut c, frames);
    finish_app(&mut d, frames);
    finish_app(&mut e, frames);
    finish_app(&mut browser, frames);
    ensure(frames.free == before, 0xb2e);
    say!(b"PROGRAM PASS apps=6 isolated=6 fp=clean weights=RO-NX timeout=1 denied=7 restored=\0");
    crate::hex(before);
    crate::newline();
}

// Sekundärkerne betreten genau dasselbe EL0-Abbild wie CPU 0. Die
// Startregister unterscheiden nur die Rolle und den jeweiligen Stack.
// Die Ablaufzeit ist auf allen vier CPUs dieselbe absolute Timer-Deadline.
pub fn worker(cpu: u64, kernel: u64, ctx: u64, ttbr: u64, deadline: u64) -> bool {
    ensure(cpu == crate::smp::id() && cpu > 0 && cpu < 4, 0xb40);
    unsafe {
        let mut i = 0u64;
        while i < 288 {
            write(ctx + i, 0);
            i = i + 8;
        }
        write(ctx + 8, cpu);
        write(ctx + 16, DATA);
        write(ctx + 248, TOP - cpu * (STACK + 1) * PAGE);
        write(ctx + 256, CODE);
        write(ctx + 264, 0x340);
        timer_init();
        mmu::switch(ttbr);
        let trap = run_model(ctx, deadline);
        let esr: u64;
        asm!("mrs {},esr_el1",out(reg)esr,options(nostack));
        mmu::switch(kernel);
        timer_stop();
        ensure(model_registers_clean() == 1, 0xb41);
        trap == 0
            && esr >> 26 == 0x15
            && esr & 65535 == 0
            && read(ctx + 64) == 0
            && read(ctx + 256) == CODE + 12
    }
}
