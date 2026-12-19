//! Prozessbindung an jeweils einen CPU-Kern. EL1 ist kurzzeitig nicht präemptiv. Ein IRQ kann nur einen
//! Benutzerthread treffen. Jede Rückkehr läuft auf dem geschützten EL1-Stack.
use crate::memory::{read, write, Frames, SYSTEM};
use crate::mmu::{self, Space, CODE, THREADS};
use crate::{ensure, fail, hex, newline};

extern "C" {
    fn uart_try() -> u64;
    fn timer_init();
    fn timer_stop();
    fn run_user(ctx: u64, deadline: u64) -> u64;
}

// Alle vier Registerkontexte landen gemeinsam mit den Prozessdaten in einer
// EL1-Seite. Der erste Eintrag ist der Process selbst. cpu.S nutzt 288 Byte.
#[repr(C)]
struct Record {
    process: Process,
    registers: [u64; 144],
}
const CONTEXT_SIZE: u64 = 288;
const USER_SP: u64 = 248;
const USER_PC: u64 = 256;
const USER_PSTATE: u64 = 264;
const MAX_PROCESSES: u64 = 16;
const RUNNING: u64 = 0;
const EXITED: u64 = 1;
const FAULT: u64 = 2;
const QUOTA: u64 = 3;
const BAD_EXIT: u64 = 4;

struct Process {
    vm: Space,
    endpoint: crate::ipc::Endpoint,
    base: u64,
    contexts: [u64; 4],
    waiting_for: [u64; 4], // 0 = bereit, 1..4 = auf Ende dieses Threads warten
    waits: u64,
    wakes: u64,
    cycles: u64,
    paused: u64,
    next_thread: u64,
    live: u64,
    budget: u64,
    created: u64,
    exited: u64,
    timer_irqs: u64,
    yields: u64,
    calls: u64,
    event: u64,
    syndrome: u64,
    address: u64,
}

fn timer_ticks() -> u64 {
    let freq: u64;
    unsafe {
        asm!("mrs {}, cntfrq_el0",out(reg)freq,options(nostack));
    }
    ensure(freq >= 512, 0x300);
    freq >> 9
}

impl Process {
    // Die Aufrufer begrenzen die Anzahl von Prozessen, Threads und Heap-Seiten.
    // 1 Frame für Prozess und Kontexte, 4 für die VM, 1 für den ersten Stack.
    fn start(frames: &mut Frames, kernel: u64, pid: u64, arg: u64, arg1: u64, quota: u64) -> u64 {
        if frames.free < 6 || pid == 0 || pid > MAX_PROCESSES * 4 || quota == 0 {
            return 0;
        }
        let meta = frames.need(pid);
        let vm = Space::create(frames, kernel, pid);
        // Frisch genullter Frame. Null ist für jede Zahl in Process gültig.
        let base = unsafe { (&raw mut (*(meta as *mut Record)).registers) as u64 };
        ensure(
            base + THREADS * CONTEXT_SIZE <= meta + crate::memory::PAGE,
            0x30c,
        );
        let proc = unsafe { &mut *(meta as *mut Process) };
        proc.base = base;
        proc.vm = vm;
        proc.budget = quota;
        ensure(proc.spawn(frames, CODE, arg) == 1, 0x301);
        unsafe {
            write(proc.context(0) + 8, arg1);
        }
        meta
    }
    fn context(&self, i: u64) -> u64 {
        ensure(i < THREADS, 0x302);
        unsafe { read((&raw const self.contexts) as u64 + i * 8) }
    }
    fn set_context(&mut self, i: u64, ctx: u64) {
        ensure(i < THREADS, 0x303);
        unsafe {
            write((&raw mut self.contexts) as u64 + i * 8, ctx);
        }
    }
    fn dependency(&self, tid: u64) -> u64 {
        ensure(tid < THREADS, 0x308);
        unsafe { read((&raw const self.waiting_for) as u64 + tid * 8) }
    }
    fn set_dependency(&mut self, tid: u64, target: u64) {
        ensure(tid < THREADS && target <= THREADS, 0x309);
        unsafe {
            write((&raw mut self.waiting_for) as u64 + tid * 8, target);
        }
    }
    // Nur ein noch lebender Thread im selben Prozess ist ein gültiges Ziel.
    // EL1 ist auf diesem Port nicht unterbrechbar. Prüfen und Eintragen bilden
    // deshalb einen atomaren Schritt gegenüber allen anderen Threads.
    fn wait_exit(&mut self, tid: u64, target: u64) -> u64 {
        if target == 0 || target > THREADS || target == tid + 1 || self.context(target - 1) == 0 {
            return 0;
        }
        let mut edge = target;
        let mut steps = 0u64;
        while edge != 0 {
            if edge == tid + 1 {
                self.cycles = self.cycles + 1;
                return 0;
            }
            ensure(steps < THREADS, 0x30a);
            edge = self.dependency(edge - 1);
            steps = steps + 1;
        }
        self.set_dependency(tid, target);
        self.waits = self.waits + 1;
        1
    }
    fn spawn(&mut self, frames: &mut Frames, entry: u64, arg: u64) -> u64 {
        if !mmu::entry_ok(entry) || self.live >= THREADS || frames.free == 0 {
            return 0;
        }
        let mut i = 0u64;
        while i < THREADS {
            if self.context(i) == 0 {
                let sp = self.vm.stack(frames, i);
                if sp == 0 {
                    return 0;
                }
                let ctx = self.base + i * CONTEXT_SIZE;
                unsafe {
                    write(ctx, arg);
                    write(ctx + USER_SP, sp);
                    write(ctx + USER_PC, entry);
                    write(ctx + USER_PSTATE, 0x340); // EL0t, D/A/F maskiert, IRQ offen
                }
                self.set_context(i, ctx);
                self.live = self.live + 1;
                self.created = self.created + 1;
                return i + 1;
            }
            i = i + 1;
        }
        0
    }

    fn exit_thread(&mut self, frames: &mut Frames, tid: u64, status: u64) {
        let ctx = self.context(tid);
        self.set_context(tid, 0);
        self.vm.drop_stack(frames, tid);
        // Spätere Benutzer dieser Thread-ID dürfen keine Restregister erben.
        let mut offset = 0u64;
        while offset < CONTEXT_SIZE {
            unsafe {
                write(ctx + offset, 0);
            }
            offset = offset + 8;
        }
        self.live = self.live - 1;
        self.exited = self.exited + 1;
        // Vor einer Wiederverwendung des Slots alle früheren Wartenden wecken.
        let mut i = 0u64;
        while i < THREADS {
            if self.dependency(i) == tid + 1 {
                self.set_dependency(i, 0);
                self.wakes = self.wakes + 1;
            }
            i = i + 1;
        }
        if status != 0 {
            self.event = BAD_EXIT;
            self.syndrome = status;
        } else if self.live == 0 {
            self.event = EXITED;
        }
    }

    fn dispatch(&mut self, frames: &mut Frames, slice: u64) {
        // Zwei Ebenen Round Robin. Mehr Threads erzeugen keine weiteren
        // Zeitscheiben auf Prozessebene. Ein Systemaufruf darf nicht beliebig
        // viele neue Quanten erzeugen: pro Runde höchstens 64 Eintritte.
        if self.budget == 0 {
            self.event = QUOTA;
            return;
        }
        self.budget = self.budget - 1;
        let mut tid = self.next_thread;
        let mut skipped = 0u64;
        while self.context(tid) == 0 || self.dependency(tid) != 0 {
            tid = (tid + 1) & 3;
            skipped = skipped + 1;
            ensure(skipped < THREADS, 0x30b);
        }
        self.next_thread = (tid + 1) & 3;
        let ctx = self.context(tid);
        let deadline = now() + slice;
        let mut spurious = 0u64;
        let mut entries = 0u64;
        loop {
            let trap = unsafe { run_user(ctx, deadline) };
            if trap == 1 {
                self.timer_irqs = self.timer_irqs + 1;
                return;
            }
            if trap == 3 {
                // Sonder-ID im GIC. Keine neue Zeitscheibe vergeben. Ein
                // fälliger Timer meldet sich beim Wiedereintritt sofort.
                spurious = spurious + 1;
                ensure(spurious <= 8, 0x307);
                continue;
            }
            if trap != 0 {
                fail(0x304);
            }
            let esr: u64;
            let far: u64;
            unsafe {
                asm!("mrs {}, esr_el1","mrs {}, far_el1",out(reg)esr,out(reg)far,options(nostack));
            }
            if esr >> 26 != 0x15 || esr & 0xffff != 0 {
                // Keine Fortsetzung der fehlerhaften Instruktion. Auch
                // Geschwisterthreads dieses Prozesses werden danach abgeräumt.
                self.event = FAULT;
                self.syndrome = esr;
                self.address = far;
                return;
            }
            self.calls = self.calls + 1;
            let call = unsafe { read(ctx + 8 * 8) };
            let a = unsafe { read(ctx) };
            let b = unsafe { read(ctx + 8) };
            let answer = match call {
                0 => {
                    self.exit_thread(frames, tid, a);
                    return;
                }
                1 => self.spawn(frames, a, b),
                2 => self.vm.alloc(frames),
                3 => {
                    if self.vm.free(frames, a) {
                        1
                    } else {
                        0
                    }
                }
                4 => {
                    self.yields = self.yields + 1;
                    1
                }
                5 => self.wait_exit(tid, a),
                6 | 7 => {
                    let mut data = 0u64;
                    let result = self.endpoint.call(self.vm.owner, call, a, b, &mut data);
                    if call == 7 {
                        unsafe {
                            write(ctx + 8, data);
                        }
                    }
                    result
                }
                _ => 0,
            };
            unsafe {
                write(ctx, answer);
            }
            entries = entries + 1;
            if call == 4 || (call == 5 && answer == 1) || entries >= 64 || now() >= deadline {
                return;
            }
        }
    }
}

fn now() -> u64 {
    let ticks: u64;
    unsafe {
        asm!("isb","mrs {}, cntpct_el0",out(reg)ticks,options(nostack));
    }
    ticks
}

struct Queue {
    table: u64,
    active: u64,
    kernel: u64,
    cursor: u64,
    visits: u64,
    first_pid: u64,
}
impl Queue {
    fn create(frames: &mut Frames, kernel: u64) -> Self {
        Self {
            table: frames.need(SYSTEM),
            active: 0,
            kernel,
            cursor: 0,
            visits: 0,
            first_pid: crate::smp::id() * MAX_PROCESSES + 1,
        }
    }
    fn get(&self, slot: u64) -> u64 {
        ensure(slot < MAX_PROCESSES, 0x305);
        unsafe { read(self.table + slot * 8) }
    }
    fn add(&mut self, frames: &mut Frames, arg: u64, arg1: u64, budget: u64) -> u64 {
        let mut i = 0u64;
        while i < MAX_PROCESSES {
            if self.get(i) == 0 {
                let ptr =
                    Process::start(frames, self.kernel, i + self.first_pid, arg, arg1, budget);
                if ptr == 0 {
                    return 0;
                }
                unsafe {
                    write(self.table + i * 8, ptr);
                }
                self.active = self.active + 1;
                return ptr;
            }
            i = i + 1;
        }
        0
    }
    fn step(&mut self, frames: &mut Frames, slice: u64) -> u64 {
        ensure(self.active > 0, 0x306);
        let mut scanned = 0u64;
        loop {
            let at = self.get(self.cursor);
            if at != 0 && unsafe { (*(at as *const Process)).paused } == 0 {
                break;
            }
            self.cursor = (self.cursor + 1) & 15;
            scanned = scanned + 1;
            if scanned == MAX_PROCESSES {
                return 0;
            }
        }
        let index = self.cursor;
        self.cursor = (index + 1) & 15;
        let ptr = self.get(index);
        let proc = unsafe { &mut *(ptr as *mut Process) };
        proc.vm.activate();
        proc.dispatch(frames, slice);
        mmu::switch(self.kernel);
        self.visits = self.visits + 1;
        if proc.event == RUNNING {
            return 0;
        }
        self.detach(index)
    }
    fn detach(&mut self, index: u64) -> u64 {
        let ptr = self.get(index);
        if ptr != 0 {
            unsafe {
                write(self.table + index * 8, 0);
            }
            self.active = self.active - 1;
        }
        ptr
    }
}

fn release_process(frames: &mut Frames, ptr: u64) {
    if ptr == 0 {
        return;
    }
    // Nach detach besitzt nur noch dieser Aufrufer den isolierten Prozess.
    let proc = unsafe { &mut *(ptr as *mut Process) };
    let pid = proc.vm.owner;
    proc.vm.destroy(frames);
    frames.put(pid, ptr);
}

mod checks;
mod live;
pub use self::checks::{capacity, pressure, test};
pub use self::live::live;

mod parallel;
pub use self::parallel::run as run_parallel;

mod weights;
pub use self::weights::test as weights;

pub unsafe fn poll_uart() -> u64 {
    uart_try()
}

mod intent;
pub use self::intent::{infer, infer_test};
