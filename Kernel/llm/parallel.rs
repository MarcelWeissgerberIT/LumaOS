//! One EL0 process with up to four threads. Only the main thread parses the
//! model format. It distributes complete matrix rows without splitting dot
//! products. The mailbox occupies this request's private data page.
use super::{get, set, word};
use crate::gguf::product;
const DATA: u64 = 0x80080000;
const MAIL: u64 = DATA + 512;
const STOP: u64 = 0xffffffffffffffff;

// The development host runs the same computation serially without fixed guest
// addresses or worker threads.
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

// For the final projection (y = 0), each worker returns just its maximum and row
// index. The earlier row wins ties.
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
        // For small matrices, waking other cores costs more than the
        // calculation. Always split the final projection.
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
        // The release also publishes the completed input vector.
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
                    // EL1 reported a worker fault. The exception terminates only
                    // the affected model process.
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
        // After this release the main thread may overwrite the input.
        publish(slot, epoch);
    }
}
