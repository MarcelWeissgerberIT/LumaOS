//! QEMU virt mit vier CPUs und einer nur in EL1 sichtbaren Steuerseite.
use crate::memory::{read, write, Frames, SYSTEM};
use crate::{ensure, hex, ipc, mmu, newline, tasks};
extern "C" {
    static __smp_state: u8;
    fn gic_init();
    fn start_cpu(cpu: u64, root: u64) -> u64;
}
const CPUS: u64 = 4;
const PAGES: u64 = 128;
const IDLE: u64 = 1;
const RUN: u64 = 2;
const DONE: u64 = 3;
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
fn await_state(s: u64, state: u64) {
    while load(s) != state {
        unsafe {
            asm!("wfe", options(nostack));
        }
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
    signal(s, IDLE);
    loop {
        await_state(s, RUN);
        execute(cpu, root);
        signal(s, DONE);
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

// Fortlaufender Betrieb auf allen CPUs. Der Monitor liest nur die von den
// jeweiligen Besitzern veröffentlichten Zähler, keine fremden Prozessdaten.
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
    execute(0, root);
    cpu = 1;
    while cpu < CPUS {
        await_state(slot(cpu), DONE);
        cpu = cpu + 1;
    }
    // Nach den Acquire-Lesezugriffen sind alle Resultate und Freilisten sichtbar.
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

// CPU 0 teilt nur Registerkontexte und TTBR0 eines schon vollständig
// aufgebauten EL0-Prozesses zu. Die Seitenverwaltung bleibt auf CPU 0.
// Der normale Scheduler und ein solcher synchroner Auftrag überschneiden
// sich nicht. Die 256-Byte-Slots sind für EL0 nicht zugänglich.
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
}

fn model_job(cpu: u64, root: u64, s: u64, ctx: u64) {
    unsafe {
        let data = read(s + 96);
        let ok = crate::program::worker(cpu, root, ctx, read(s + 80), read(s + 88));
        write(s + 32, mpidr());
        write(s + 104, if ok { 1 } else { 0 });
        if !ok {
            // Der Hauptthread erkennt neben jeder erwarteten Quittung
            // auch einen Fehler. Keine Benutzeradresse wird in EL1 übernommen.
            signal(data + 512 + 128 * (cpu + 1), 0xffffffffffffffff);
        }
    }
}

pub fn finish_model(data: u64) -> bool {
    // STOP ist auch bei fehlerhafter Eingabe oder frühem Ende des
    // Hauptthreads erforderlich. Erst nach allen DONE ist Abbau erlaubt.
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
