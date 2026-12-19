//! Derselbe präemptive Scheduler arbeitet parallel auf jeder CPU.
//! Jeder Prozess ist für seine gesamte Lebensdauer an eine Queue gebunden.
use super::*;
use crate::ipc::Endpoint;
pub fn run(frames: &mut Frames, kernel: u64, cpu: u64, page: u64, epoch: u64) -> u64 {
    let free = frames.free;
    let mut local = Queue::create(frames, kernel);
    let slice = timer_ticks();
    let mut i = 0u64;
    while i < 4 {
        ensure(local.add(frames, 11, 0, 0xffffffffffffffff) != 0, 0x420);
        i = i + 1;
    }
    unsafe {
        timer_init();
    }
    if page == 0 {
        loop {
            ensure(local.step(frames, slice) == 0, 0x428);
            if !crate::smp::checkpoint(cpu, local.visits) {
                break;
            }
        }
        unsafe {
            timer_stop();
        }
        i = 0;
        while i < 4 {
            release_process(frames, local.detach(i));
            i = i + 1;
        }
        frames.put(SYSTEM, local.table);
        ensure(frames.free == free, 0x429);
        return 0;
    }
    let mut irqs = 0u64;
    let mut phase = 0u64;
    while phase < 2 {
        i = 0;
        while i < 32 {
            ensure(local.step(frames, slice) == 0, 0x421);
            i = i + 1;
        }
        let mut p = 0u64;
        while p < 4 {
            let proc = unsafe { &*(local.get(p) as *const Process) };
            ensure(proc.live == 4 && proc.timer_irqs >= 4, 0x422);
            let mut t = 0u64;
            while t < 4 {
                let save = local.table + 2048 + (p * 4 + t) * 8;
                unsafe {
                    let n = read(proc.vm.data_frame() + t * 8);
                    ensure(n > read(save), 0x423);
                    write(save, n);
                }
                t = t + 1;
            }
            if phase == 1 {
                irqs = irqs + proc.timer_irqs;
            }
            p = p + 1;
        }
        phase = phase + 1;
    }
    ensure(local.visits == 64, 0x424);
    i = 0;
    while i < 4 {
        release_process(frames, local.detach(i));
        i = i + 1;
    }
    // Nur zwei Prozesse erhalten einen Endpunkt. Die beiden übrigen
    // kennen die Nummer, besitzen aber kein Recht.
    let role = if cpu == 1 { 1u64 } else { 0u64 };
    let mode = if cpu < 2 { 20 + cpu } else { 22u64 };
    let ptr = local.add(frames, mode, epoch + role, 0x100000);
    ensure(ptr != 0, 0x425);
    if cpu < 2 {
        unsafe {
            (*(ptr as *mut Process)).endpoint = Endpoint::grant(page, epoch + role);
        }
    }
    run_to_exit(&mut local, frames, slice);
    // Wiederverwendung derselben PID gibt dem Nachfolger keine Rechte.
    ensure(local.add(frames, 22, epoch + role, 128) != 0, 0x426);
    run_to_exit(&mut local, frames, slice);
    unsafe {
        timer_stop();
    }
    frames.put(SYSTEM, local.table);
    ensure(frames.free == free, 0x427);
    irqs
}
fn run_to_exit(q: &mut Queue, frames: &mut Frames, slice: u64) {
    while q.active != 0 {
        let done = q.step(frames, slice);
        if done != 0 {
            let p = unsafe { &*(done as *const Process) };
            ensure(p.event == EXITED && p.exited == 1, 0x430 + p.vm.owner);
            release_process(frames, done);
        }
    }
}
