//! Ein EL0-Prozess, bis zu vier Threads. Nur der Hauptthread liest das
//! Modellformat. Er verteilt vollständige Matrixzeilen, nie Teilprodukte.
//! Das Postfach liegt auf der privaten Datenseite dieser einen Anfrage.
use super::{get, set, word};
use crate::gguf::product;
const DATA: u64 = 0x80080000;
const MAIL: u64 = DATA + 512;
const STOP: u64 = 0xffffffffffffffff;

// Auf dem Entwicklungsrechner läuft dieselbe Rechenroutine seriell.
// Es gibt dort weder die festen Gastadressen noch eigene Arbeitsthreads.
fn guest() -> bool {
    #[cfg(target_os = "none")]
    {
        true
    }
    #[cfg(not(target_os = "none"))]
    {
        false
    }
}
fn store(p: u64, v: u64) {
    unsafe {
        *(p as *mut u64) = v;
    }
}
fn load(p: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldar {}, [{}]",out(reg)v,in(reg)p,options(nostack,preserves_flags));
    }
    v
}
fn publish(p: u64, v: u64) {
    unsafe {
        asm!("stlr {}, [{}]",in(reg)v,in(reg)p,options(nostack,preserves_flags));
    }
}
fn result(cpu: u64) -> u64 {
    MAIL + 128 * (cpu + 1)
}

// y=0 ist die letzte Projektion. Für sie genügen das jeweilige Maximum
// und seine Zeilennummer. Bei Gleichstand gewinnt die frühere Zeile.
struct Job {
    base: u64,
    kind: u64,
    n: u64,
    rows: u64,
    x: u64,
    y: u64,
    stride: u64,
}
impl Job {
    fn execute(&self, first: u64, end: u64, slot: u64) -> u64 {
        let mut next = first;
        let mut top = 0.0f32;
        let mut i = first;
        while i < end {
            let v = product(self.base + i * self.stride, self.kind, self.x, self.n);
            if self.y != 0 {
                set(self.y + 4 * i, v);
            } else {
                if !(v > 0.0 - 1.0e30 && v < 1.0e30) {
                    return STOP;
                }
                if i == first || v > top {
                    top = v;
                    next = i;
                }
            }
            i = i + 1;
        }
        if slot != 0 {
            store(slot + 8, next);
            set(slot + 16, top);
            store(slot + 24, word(slot + 24) + end - first);
        }
        next
    }

    fn send(&self) -> u64 {
        let slot = if guest() { result(0) } else { 0u64 };
        // Bei sehr kleinen Matrizen ist das Anstoßen der anderen Kerne
        // teurer als die Rechnung. Die letzte Projektion wird immer geteilt.
        if !guest()
            || word(DATA + 400) != 4
            || self.rows < 4
            || (self.rows * self.n < 8192 && self.y != 0)
        {
            return self.execute(0, self.rows, slot);
        }
        let epoch = load(MAIL) + 1;
        store(MAIL + 8, self.base);
        store(MAIL + 16, self.kind);
        store(MAIL + 24, self.n);
        store(MAIL + 32, self.rows);
        store(MAIL + 40, self.x);
        store(MAIL + 48, self.y);
        store(MAIL + 56, self.stride);
        // Release veröffentlicht auch den fertig berechneten Eingabevektor.
        publish(MAIL, epoch);
        let mut next = self.execute(0, self.rows >> 2, slot);
        let mut high = get(slot + 16);
        let mut cpu = 1u64;
        while cpu < 4 {
            let p = result(cpu);
            loop {
                let ready = load(p);
                if ready == epoch {
                    break;
                }
                if ready == STOP {
                    // EL1 hat den Fehler eines Arbeitsthreads gemeldet.
                    // Die Ausnahme beendet nur den betroffenen Modellprozess.
                    unsafe {
                        asm!("brk #0", options(nostack));
                    }
                    return STOP;
                }
            }
            if self.y == 0 {
                let best = word(p + 8);
                if best == STOP {
                    next = STOP;
                } else if next != STOP && get(p + 16) > high {
                    next = best;
                    high = get(p + 16);
                }
            }
            cpu = cpu + 1;
        }
        next
    }
}

pub fn calculate(base: u64, kind: u64, n: u64, rows: u64, x: u64, y: u64, stride: u64) -> u64 {
    let j = Job {
        base,
        kind,
        n,
        rows,
        x,
        y,
        stride,
    };
    j.send()
}

pub fn worker(cpu: u64, data: u64) -> u64 {
    if !guest() || cpu == 0 || cpu >= 4 || data != DATA {
        return 0;
    }
    let slot = result(cpu);
    let mut previous = 0u64;
    loop {
        let epoch = load(MAIL);
        if epoch == previous {
            continue;
        }
        if epoch == STOP {
            return word(slot + 24);
        }
        let j = Job {
            base: word(MAIL + 8),
            kind: word(MAIL + 16),
            n: word(MAIL + 24),
            rows: word(MAIL + 32),
            x: word(MAIL + 40),
            y: word(MAIL + 48),
            stride: word(MAIL + 56),
        };
        let best = j.execute((j.rows * cpu) >> 2, (j.rows * (cpu + 1)) >> 2, slot);
        store(slot + 8, best);
        previous = epoch;
        // Nach diesem Release darf der Hauptthread die Eingabe überschreiben.
        publish(slot, epoch);
    }
}
