//! Serielle Überwachung zweier laufender EL0-Prozesse.
use super::*;

fn snapshot(queue: &Queue) {
    let mut slot = 0u64;
    while slot < 2 {
        let ptr = queue.get(slot);
        if slot == 0 {
            say!(b"LIVE A \0");
        } else {
            say!(b"LIVE B \0");
        }
        if ptr == 0 {
            say!(b"off\r\n\0");
        } else {
            let p = unsafe { &*(ptr as *const Process) };
            if p.paused == 1 {
                say!(b"paused\0");
            } else {
                say!(b"running\0");
            }
            say!(b" irqs=\0");
            hex(p.timer_irqs);
            say!(b" counters=\0");
            let mut k = 0u64;
            while k < THREADS {
                if k != 0 {
                    say!(b",\0");
                }
                hex(unsafe { read(p.vm.data_frame() + k * 8) });
                k = k + 1;
            }
            newline();
        }
        slot = slot + 1;
    }
}

fn live_help() {
    say!(b"LIVE s snapshot | p pause A | c continue A | f fault A | k kill A | n new A | x leave\r\n\0");
}

pub fn live(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    let slice = timer_ticks();
    let mut queue = Queue::create(frames, kernel);
    ensure(queue.add(frames, 11, 0, 0xffffffffffffffff) != 0, 0x360);
    ensure(queue.add(frames, 11, 0, 0xffffffffffffffff) != 0, 0x361);
    unsafe {
        timer_init();
    }
    live_help();
    loop {
        let ended = queue.step(frames, slice);
        if ended != 0 {
            let p = unsafe { &*(ended as *const Process) };
            say!(b"LIVE stopped pid=\0");
            hex(p.vm.owner);
            say!(b" threads=\0");
            hex(p.live);
            say!(b" esr=\0");
            hex(p.syndrome);
            say!(b" far=\0");
            hex(p.address);
            newline();
            release_process(frames, ended);
            if queue.get(1) == 0 {
                break;
            }
        }
        let a = queue.get(0);
        let c = unsafe { uart_try() };
        match c {
            256 | 10 | 13 => {}
            115 => snapshot(&queue),
            120 => break,
            104 => live_help(),
            110 => {
                if a == 0 {
                    ensure(queue.add(frames, 11, 0, 0xffffffffffffffff) != 0, 0x362);
                    say!(b"LIVE A created\r\n\0");
                } else {
                    say!(b"LIVE A exists\r\n\0");
                }
            }
            112 | 99 | 102 | 107 => {
                if a == 0 {
                    say!(b"LIVE A off\r\n\0");
                    continue;
                }
                if c == 107 {
                    release_process(frames, queue.detach(0));
                    say!(b"LIVE A killed\r\n\0");
                    continue;
                }
                let proc = unsafe { &mut *(a as *mut Process) };
                if c == 112 {
                    proc.paused = 1;
                    say!(b"LIVE A paused\r\n\0");
                } else if c == 99 {
                    proc.paused = 0;
                    say!(b"LIVE A continued\r\n\0");
                } else {
                    unsafe {
                        write(proc.vm.data_frame() + 64, 1);
                    }
                    proc.paused = 0;
                    say!(b"LIVE A fault requested\r\n\0");
                }
            }
            _ => live_help(),
        }
    }
    unsafe {
        timer_stop();
    }
    release_process(frames, queue.detach(0));
    release_process(frames, queue.detach(1));
    frames.put(SYSTEM, queue.table);
    ensure(frames.free == before, 0x363);
    say!(b"LIVE closed restored=\0");
    hex(frames.free);
    newline();
}
