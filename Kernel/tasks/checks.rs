//! Prüfungen des Schedulers, der EL0-Ausnahmen und der Speichergrenzen.
use super::*;

// Absichtlich außerhalb der Scheduling- und Trap-Logik. Die Fehler der
// Testprogramme sind erwartete Ergebnisse, keine Sonderpfade im Scheduler.
fn check_fault(proc: &Process, va: u64, expected: u64) {
    say!(b"FAULT pid=\0");
    hex(proc.vm.owner);
    say!(b" esr=\0");
    hex(proc.syndrome);
    say!(b" far=\0");
    hex(proc.address);
    newline();
    ensure(
        proc.event == FAULT
            && proc.address == va
            && (proc.syndrome & 0xfc00007f) == (expected & 0xfc00007f),
        0x310 + proc.vm.owner,
    );
}

fn validate(proc: &Process, peer: u64) {
    if proc.event == BAD_EXIT {
        say!(b"USER ERROR pid=\0");
        hex(proc.vm.owner);
        say!(b" test=\0");
        hex(proc.syndrome);
        newline();
        fail(0x320 + proc.vm.owner);
    }
    match proc.vm.owner - 1 {
        0 | 1 => {
            say!(b"PROCESS pid=\0");
            hex(proc.vm.owner);
            say!(b" threads=\0");
            hex(proc.exited);
            say!(b" timer=\0");
            hex(proc.timer_irqs);
            say!(b" yield=\0");
            hex(proc.yields);
            say!(b" waits=\0");
            hex(proc.waits);
            say!(b" wakes=\0");
            hex(proc.wakes);
            say!(b" cycles_denied=\0");
            hex(proc.cycles);
            newline();
            ensure(
                proc.event == EXITED
                    && proc.created == 2
                    && proc.exited == 2
                    && proc.timer_irqs >= 2
                    && proc.yields == 1
                    && proc.waits == 1
                    && proc.wakes == 1
                    && proc.cycles == 1,
                0x330 + proc.vm.owner,
            );
        }
        2 => check_fault(proc, 0x40080000, 0x9200000f),
        3 => check_fault(proc, 0x80000000, 0x9200004f),
        4 => check_fault(proc, 0x80001000, 0x8200000f),
        5 => check_fault(proc, 0x80010000, 0x92000007),
        6 => check_fault(proc, 0x801fefff, 0x92000047),
        7 => check_fault(proc, 0x80010000, 0x92000007),
        8 => check_fault(proc, 0x09000000, 0x9200000e),
        9 => {
            ensure(proc.event == QUOTA && proc.timer_irqs == 8, 0x340);
            say!(b"BUDGET PASS infinite loop stopped after 8 IRQs\r\n\0");
        }
        10 => check_fault(proc, peer, 0x9200000e),
        11 => {
            ensure(
                proc.event == QUOTA && proc.calls > 0 && proc.calls <= 512,
                0x342,
            );
            say!(b"BUDGET PASS syscall loop stopped calls=\0");
            hex(proc.calls);
            newline();
        }
        12 => {
            ensure(proc.live == 2, 0x343);
            check_fault(proc, 0x40080000, 0x9200000f);
            say!(b"GROUP PASS stopping both threads\r\n\0");
        }
        _ => fail(0x341),
    }
}

pub fn test(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    let mut queue = Queue::create(frames, kernel);
    let slice = timer_ticks();
    let mut mode = 0u64;
    let mut peer = 0u64;
    while mode <= 12 {
        let program = if mode >= 11 { mode + 1 } else { mode };
        let ptr = queue.add(
            frames,
            program,
            peer,
            if mode == 9 || mode == 11 { 8 } else { 256 },
        );
        ensure(ptr != 0, 0x350);
        let proc = unsafe { &mut *(ptr as *mut Process) };
        if mode == 0 {
            // Der Angriffsversuch von PID 11 muss eine noch belegte Seite treffen.
            proc.paused = 1;
            peer = proc.vm.data_frame();
            say!(b"EL0 private VA=0x80001000 frameA=\0");
            hex(peer);
        } else if mode == 1 {
            ensure(peer != proc.vm.data_frame(), 0x351);
            say!(b" frameB=\0");
            hex(proc.vm.data_frame());
            newline();
        }
        mode = mode + 1;
    }
    unsafe {
        timer_init();
    }
    while queue.active != 0 {
        let ptr = queue.step(frames, slice);
        if ptr != 0 {
            let p = unsafe { &*(ptr as *const Process) };
            if p.vm.owner == 11 {
                ensure(queue.get(0) != 0, 0x352);
                unsafe {
                    (*(queue.get(0) as *mut Process)).paused = 0;
                }
            }
            validate(p, peer);
            release_process(frames, ptr);
        }
    }
    unsafe {
        timer_stop();
    }
    frames.put(SYSTEM, queue.table);
    ensure(frames.free == before, 0x353);
    say!(b"EL0 PASS processes=13 faults=9 workers=2 dispatches=\0");
    hex(queue.visits);
    say!(b" restored=\0");
    hex(frames.free);
    newline();
}

// Der Pooltest hat bis auf acht Frames alle freien Seiten belegt. So testen
// wir die Vergabe an echte Prozesse und Threads unter Speicherdruck.
pub fn pressure(frames: &mut Frames, kernel: u64) {
    ensure(frames.free == 8, 0x370);
    let mut queue = Queue::create(frames, kernel);
    let a = frames.need(SYSTEM);
    let b = frames.need(SYSTEM);
    ensure(
        queue.add(frames, 0, 0, 1) == 0 && queue.active == 0 && frames.free == 5,
        0x371,
    );
    frames.put(SYSTEM, a);
    let ptr = queue.add(frames, 0, 0, 1);
    ensure(ptr != 0 && frames.free == 0, 0x372);
    let proc = unsafe { &mut *(ptr as *mut Process) };
    ensure(proc.vm.alloc(frames) == 0, 0x373);
    ensure(
        proc.spawn(frames, CODE, 0) == 0 && frames.free == 0 && proc.live == 1,
        0x374,
    );
    frames.put(SYSTEM, b);
    let page = proc.vm.alloc(frames);
    ensure(
        page != 0 && frames.free == 0 && proc.vm.free(frames, page),
        0x375,
    );
    ensure(proc.spawn(frames, CODE, 0) == 2 && frames.free == 0, 0x376);
    // TLS und ein Allzweckregister beim Recycling desselben Slots prüfen.
    unsafe {
        write(proc.context(1) + 272, 9);
        write(proc.context(1) + 56, 1);
    }
    proc.exit_thread(frames, 1, 0);
    ensure(proc.spawn(frames, CODE, 123) == 2, 0x378);
    ensure(
        unsafe {
            read(proc.context(1) + 272) == 0
                && read(proc.context(1) + 56) == 0
                && read(proc.context(1)) == 123
        },
        0x379,
    );
    release_process(frames, queue.detach(0));
    frames.put(SYSTEM, queue.table);
    ensure(frames.free == 8 && queue.active == 0, 0x377);
}

// Bei einer pausierten virtuellen CPU kann eine Zeitscheibe bereits vor
// dem ersten EL0-Schreibzugriff enden. Eine Unterbrechung allein belegt
// keinen Fortschritt. Wir prüfen deshalb zwei vollständige Stichproben
// und verlängern nur das Messfenster, nie das Zeitbudget eines Threads.
pub(super) fn measure(
    queue: &mut Queue,
    frames: &mut Frames,
    slice: u64,
    processes: u64,
    code: u64,
) -> u64 {
    let round = processes * THREADS;
    let mut phase = 0u64;
    let mut irqs = 0u64;
    while phase < 2 {
        let start = queue.visits;
        let mut target = start + 2 * round;
        loop {
            while queue.visits < target {
                ensure(queue.step(frames, slice) == 0, code);
            }
            // Bis alle Zähler fortgeschritten sind, bleibt die letzte
            // vollständige Stichprobe unverändert im privaten EL1-Speicher.
            let mut ready = true;
            let mut p = 0u64;
            while p < processes {
                let proc = unsafe { &*(queue.get(p) as *const Process) };
                if proc.live != THREADS || proc.timer_irqs < (phase + 1) * THREADS {
                    ready = false;
                }
                let mut t = 0u64;
                while t < THREADS {
                    let before = queue.table + 2048 + (p * THREADS + t) * 8;
                    unsafe {
                        if read(proc.vm.data_frame() + t * 8) <= read(before) {
                            ready = false;
                        }
                    }
                    t = t + 1;
                }
                p = p + 1;
            }
            if ready {
                break;
            }
            ensure(target - start < 16 * round, code + 2);
            target = target + round;
        }
        let mut p = 0u64;
        irqs = 0;
        while p < processes {
            let proc = unsafe { &*(queue.get(p) as *const Process) };
            irqs = irqs + proc.timer_irqs;
            let mut t = 0u64;
            while t < THREADS {
                let save = queue.table + 2048 + (p * THREADS + t) * 8;
                unsafe {
                    write(save, read(proc.vm.data_frame() + t * 8));
                }
                t = t + 1;
            }
            p = p + 1;
        }
        phase = phase + 1;
    }
    irqs
}

// Belege alle Slots. Die Test-Threads zählen ohne freiwillige Unterbrechung.
// Zwei Messpunkte zeigen, ob auch nach dem Start jeder Thread weiterläuft.
pub fn capacity(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    let mut queue = Queue::create(frames, kernel);
    let slice = timer_ticks();
    let mut pid = 0u64;
    while pid < MAX_PROCESSES {
        ensure(queue.add(frames, 11, 0, 128) != 0, 0x380);
        pid = pid + 1;
    }
    let full = frames.free;
    ensure(
        queue.add(frames, 11, 0, 128) == 0 && frames.free == full,
        0x381,
    );
    unsafe {
        timer_init();
    }
    measure(&mut queue, frames, slice, MAX_PROCESSES, 0x382);
    unsafe {
        timer_stop();
    }
    let used = before - frames.free;
    ensure(used == 1 + MAX_PROCESSES * (5 + THREADS), 0x385);
    pid = 0;
    while pid < MAX_PROCESSES {
        release_process(frames, queue.detach(pid));
        pid = pid + 1;
    }
    frames.put(SYSTEM, queue.table);
    ensure(queue.active == 0 && frames.free == before, 0x386);
    say!(b"CAPACITY PASS processes=16 threads=64 dispatches=\0");
    hex(queue.visits);
    say!(b" frames=\0");
    hex(used);
    say!(b" restored=\0");
    hex(frames.free);
    newline();
}
