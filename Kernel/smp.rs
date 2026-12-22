//! QEMU virt with four CPUs and a control page visible only to EL1.
use crate::memory::{read, write, Frames, SYSTEM};
use crate::{ensure, hex, ipc, mmu, newline, tasks};
extern "C" {
    static __smp_state: u8;
    fn gic_init();
    fn timer_init();
    fn start_cpu(cpu: u64, root: u64) -> u64;
}
const CPUS: u64 = 4;
const PAGES: u64 = 128;
const IDLE: u64 = 1;
const RUN: u64 = 2;
const DONE: u64 = 3;
const REPLAY: u64 = 4;
fn mpidr() -> u64 {
    let x: u64;
    unsafe {
        asm!("mrs {}, mpidr_el1",out(reg)x,options(nostack));
    }
    x
}
pub fn id() -> u64 {
    mpidr() & 255
}
fn slot(cpu: u64) -> u64 {
    ensure(cpu < CPUS, 0x400);
    (&raw const __smp_state) as u64 + cpu * 256
}
fn load(addr: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldar {}, [{}]",out(reg)v,in(reg)addr,options(nostack));
    }
    v
}
fn signal(addr: u64, v: u64) {
    unsafe {
        asm!("stlr {}, [{}]","dsb ish","sev",in(reg)v,in(reg)addr,options(nostack));
    }
}
// vectors_init records this CPU's private GICv3 SGI page here.
// TCG with GICv2 keeps its existing WFE/SEV path.
fn redistributor() -> u64 {
    let page: u64;
    unsafe {
        asm!("mrs {}, tpidr_el1", out(reg) page, options(nostack));
    }
    page
}

// Every batch uses all three workers. Send one SGI after all three
// release stores. On QEMU virt, Aff1..3 are zero and Aff0 is the CPU ID.
// The next batch cannot start until each worker acknowledged this SGI
// and published DONE, so no two notifications can coalesce.
fn wake_workers() {
    if redistributor() != 0 {
        let sgi = (1u64 << 24) | 0x0e; // SGI 1, CPUs 1..3
        unsafe {
            asm!("dsb ishst", "msr icc_sgi1r_el1, {}", "isb",
                 in(reg) sgi, options(nostack));
        }
    }
}

fn enable_wakeup(page: u64) {
    unsafe {
        // Wake the redistributor and enable Group 1 before publishing IDLE.
        timer_init();
        asm!(
            "ldr w9, [{0}, #0x80]",  // GICR_IGROUPR0
            "orr w9, w9, #2",
            "str w9, [{0}, #0x80]",
            "mov w9, #0x80",
            "strb w9, [{0}, #0x401]", // GICR_IPRIORITYR0, SGI 1
            "mov w9, #2",
            "str w9, [{0}, #0x100]", // GICR_ISENABLER0
            "dsb sy",
            "isb",
            in(reg) page, out("x9") _, options(nostack)
        );
    }
}

fn wait_wakeup() {
    // IRQs stay masked in EL1. Consume SGI 1 before running any EL0 code,
    // even if the request arrived before WFI. Ignore spurious interrupts.
    unsafe {
        asm!(
            "2:",
            "wfi",
            "mrs x9, icc_iar1_el1",
            "cmp x9, #1020",
            "b.hs 2b",
            "msr icc_eoir1_el1, x9",
            "isb",
            "dsb sy",
            "cmp x9, #1",
            "b.ne 2b",
            out("x9") _, options(nostack)
        );
    }
}

fn await_state(s: u64, state: u64) {
    while load(s) != state {
        let start = crate::pulse::now();
        unsafe {
            asm!("wfe", options(nostack));
        }
        crate::pulse_cpu::idle(start);
    }
}
pub fn init(root: u64) {
    ensure(id() == 0, 0x401);
    unsafe {
        gic_init();
    }
    let mut cpu = 1u64;
    while cpu < CPUS {
        ensure(unsafe { start_cpu(cpu, root) } == 0, 0x402 + cpu);
        await_state(slot(cpu), IDLE);
        cpu = cpu + 1;
    }
    say!(b"ONLINE cpus=4\r\n\0");
}
#[no_mangle]
pub extern "C" fn secondary_main(cpu: u64, root: u64) -> ! {
    mmu::enable(root);
    ensure(cpu == id() && cpu > 0, 0x406);
    let s = slot(cpu);
    let page = redistributor();
    if page != 0 {
        enable_wakeup(page);
    }
    signal(s, IDLE);
    loop {
        if page != 0 {
            wait_wakeup();
        }
        let job = loop {
            let state = load(s);
            if state == RUN || state == REPLAY {
                break state;
            }
            unsafe {
                asm!("wfe", options(nostack));
            }
        };
        let start = crate::pulse::now();
        if job == REPLAY {
            crate::lumadb::worker(cpu);
        } else {
            execute(cpu, root);
        }
        crate::pulse_cpu::job(cpu, start);
        signal(s, DONE);
    }
}

// Synchronous EL1 work on disjoint record ranges. A separate state keeps
// replay out of the scheduler and the EL0 model context dispatch path.
pub(crate) fn replay() {
    ensure(id() == 0 && CPUS == 4, 0x433);
    let mut cpu = 1u64;
    while cpu < CPUS {
        let s = slot(cpu);
        let state = load(s);
        ensure((state == IDLE || state == DONE) && load(s + 72) == 0, 0x434);
        signal(s, REPLAY);
        cpu = cpu + 1;
    }
    wake_workers();
    crate::lumadb::worker(0);
    // Always join every worker, including when a sector fails validation.
    // The acquired DONE states precede publishing or wiping the cache.
    cpu = 1;
    while cpu < CPUS {
        await_state(slot(cpu), DONE);
        cpu = cpu + 1;
    }
}

fn execute(cpu: u64, root: u64) {
    let s = slot(cpu);
    ensure(id() == cpu, 0x407);
    let ctx = load(s + 72);
    if ctx != 0 {
        model_job(cpu, root, s, ctx);
        return;
    }
    unsafe {
        let mut pool = Frames::borrowed(read(s + 8), PAGES);
        let mut dispatches = 0u64;
        let irqs = tasks::run_parallel(
            &mut pool,
            root,
            cpu,
            read(s + 16),
            read(s + 24),
            &mut dispatches,
        );
        write(s + 48, dispatches);
        write(s + 32, mpidr());
        write(s + 40, irqs);
        write(s + 8, pool.finish(PAGES));
    }
}
pub fn test(frames: &mut Frames, root: u64) {
    ensure(id() == 0, 0x408);
    let before = frames.free;
    let page = frames.need(SYSTEM);
    let serial = slot(0) + 1024;
    let epoch = unsafe { read(serial) + 2 };
    ensure(epoch >= 2 && epoch < 0x7ffffffffffffffc, 0x409);
    unsafe {
        write(serial, epoch);
    }
    ipc::preflight(page, epoch);
    run_all(frames, root, page, epoch);
    ipc::finish(page, epoch);
    frames.put(SYSTEM, page);
    ensure(before == frames.free, 0x415);
    say!(b"SMP PASS cores=4 queues=4 threads=64 restored=\0");
    hex(frames.free);
    newline();
}

// Run continuously on every CPU. The monitor reads only counters published
// by their owners. Process data remains private.
pub fn checkpoint(cpu: u64, dispatches: u64) -> bool {
    let progress = slot(cpu) + 64;
    unsafe {
        asm!("stlr {}, [{}]",in(reg)dispatches,in(reg)progress,options(nostack));
    }
    let stop = slot(0) + 1032;
    if cpu == 0 {
        let c = unsafe { crate::tasks::poll_uart() };
        if c == 120 {
            signal(stop, 1);
        }
        if c == 115 {
            say!(b"MULTI turns=\0");
            let mut k = 0u64;
            while k < CPUS {
                if k != 0 {
                    say!(b",\0");
                }
                hex(load(slot(k) + 64));
                k = k + 1;
            }
            newline();
        }
    }
    load(stop) == 0
}
pub fn live(frames: &mut Frames, root: u64) {
    let free = frames.free;
    signal(slot(0) + 1032, 0);
    run_all(frames, root, 0, 0);
    ensure(free == frames.free, 0x417);
    say!(b"MULTI closed restored=\0");
    hex(frames.free);
    newline();
}

fn run_all(frames: &mut Frames, root: u64, page: u64, epoch: u64) {
    let mut cpu = 0u64;
    while cpu < CPUS {
        let s = slot(cpu);
        unsafe {
            write(s + 64, 0);
            write(s + 8, frames.lend(PAGES));
            write(s + 16, page);
            write(s + 24, epoch);
        }
        cpu = cpu + 1;
    }
    if page == 0 {
        say!(b"MULTI live cores=4 threads=64 | s counts | x leave\r\n\0");
    }
    cpu = 1;
    while cpu < CPUS {
        signal(slot(cpu), RUN);
        cpu = cpu + 1;
    }
    wake_workers();
    execute(0, root);
    cpu = 1;
    while cpu < CPUS {
        await_state(slot(cpu), DONE);
        cpu = cpu + 1;
    }
    // Acquire loads make all results and free lists visible.
    cpu = 0;
    while cpu < CPUS {
        let s = slot(cpu);
        unsafe {
            frames.reclaim(read(s + 8), PAGES);
            ensure(
                read(s + 32) & 255 == cpu && (page == 0 || read(s + 40) >= 16),
                0x410 + cpu,
            );
        }
        if page != 0 {
            say!(b"CORE id=\0");
            hex(cpu);
            say!(b" mpidr=\0");
            hex(unsafe { read(s + 32) });
            say!(b" processes=4 threads=16 dispatches=\0");
            hex(unsafe { read(s + 48) });
            say!(b" irqs=\0");
            hex(unsafe { read(s + 40) });
            newline();
        }
        cpu = cpu + 1;
    }
}

// CPU 0 distributes only register contexts and TTBR0 for a fully initialized
// EL0 process. Page management remains on CPU 0.
// The regular scheduler never overlaps with a synchronous job of this kind.
// EL0 cannot access the 256-byte slots.
pub fn start_model(ctx: u64, ttbr: u64, deadline: u64, data: u64) {
    ensure(id() == 0, 0x431);
    let mut cpu = 1u64;
    while cpu < CPUS {
        let s = slot(cpu);
        let state = load(s);
        ensure((state == IDLE || state == DONE) && load(s + 72) == 0, 0x432);
        unsafe {
            write(s + 72, ctx + 512 * cpu);
            write(s + 80, ttbr);
            write(s + 88, deadline);
            write(s + 96, data);
            write(s + 104, 0);
        }
        signal(s, RUN);
        cpu = cpu + 1;
    }
    wake_workers();
}

fn model_job(cpu: u64, root: u64, s: u64, ctx: u64) {
    unsafe {
        let data = read(s + 96);
        let ok = crate::program::worker(cpu, root, ctx, read(s + 80), read(s + 88));
        write(s + 32, mpidr());
        write(s + 104, if ok { 1 } else { 0 });
        if !ok {
            // The main thread checks for faults alongside each expected
            // acknowledgement. EL1 never accepts user addresses.
            signal(data + 512 + 128 * (cpu + 1), 0xffffffffffffffff);
        }
    }
}

pub fn finish_model(data: u64) -> bool {
    // STOP is required even for invalid input or early termination of the
    // main thread. Wait for every DONE before teardown.
    signal(data + 512, 0xffffffffffffffff);
    let mut ok = true;
    let mut cpu = 1u64;
    while cpu < CPUS {
        let s = slot(cpu);
        await_state(s, DONE);
        unsafe {
            if read(s + 32) & 255 != cpu || read(s + 104) != 1 {
                ok = false;
            }
            write(s + 72, 0);
        }
        cpu = cpu + 1;
    }
    ok
}
