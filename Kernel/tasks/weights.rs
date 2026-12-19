//! EL0-Selbsttest. Nur CPU 0 benutzt Modellpool und Scheduler.
//! Alle Daten sind synthetisch. Es läuft keine Modellinferenz.
use super::*;
use crate::model::{Model, BASE, BLOCK, SIZE};

const MIDDLE: u64 = 0x1_0000_0000 + BLOCK;
const LAST: u64 = SIZE - BLOCK;
const PATTERN: u64 = 0x3c00_3c00_3c00_3c00;

fn load(model: &mut Model, offset: u64) {
    ensure(crate::lumafs::stage(model, offset), 0x610);
    ensure(!model.seal(offset) && !model.store(offset, 0), 0x613);
}

fn vm(queue: &Queue, slot: u64) -> &Space {
    let ptr = queue.get(slot);
    ensure(ptr != 0, 0x614);
    unsafe { &(*(ptr as *const Process)).vm }
}

fn pause(queue: &mut Queue, slot: u64, value: u64) {
    let ptr = queue.get(slot);
    ensure(ptr != 0, 0x615);
    unsafe {
        (*(ptr as *mut Process)).paused = value;
    }
}

// Nur der ausgewählte Prozess ist hier lauffähig. Auch bei einer frühen
// Timer-IRQ ist der nächste freiwillige Yield der Synchronisationspunkt.
fn until_yield(queue: &mut Queue, frames: &mut Frames, slot: u64, count: u64) {
    pause(queue, slot, 0);
    let ptr = queue.get(slot);
    let slice = timer_ticks();
    while unsafe { (*(ptr as *const Process)).yields } < count {
        ensure(queue.step(frames, slice) == 0, 0x616 + slot);
    }
    pause(queue, slot, 1);
}

fn finish(
    queue: &mut Queue,
    frames: &mut Frames,
    model: &mut Model,
    slot: u64,
    address: u64,
    syndrome: u64,
) {
    pause(queue, slot, 0);
    let ptr = queue.get(slot);
    let slice = timer_ticks();
    loop {
        let ended = queue.step(frames, slice);
        if ended == 0 {
            continue;
        }
        ensure(ended == ptr, 0x618);
        break;
    }
    let proc = unsafe { &*(ptr as *const Process) };
    if syndrome == 0 {
        ensure(
            proc.event == EXITED && proc.exited == 1 && proc.yields == 2,
            0x619,
        );
    } else {
        say!(b"MODEL FAULT esr=\0");
        hex(proc.syndrome);
        say!(b" far=\0");
        hex(proc.address);
        newline();
        ensure(
            proc.event == FAULT
                && proc.address == address
                && (proc.syndrome & 0xfc00007f) == (syndrome & 0xfc00007f),
            0x61a,
        );
    }
    ensure(model.detach(frames, &proc.vm), 0x61b);
    ensure(!model.detach(frames, &proc.vm), 0x61c);
    release_process(frames, ptr);
}

fn check_scrub(pa: u64) {
    let mut i = 0u64;
    while i < BLOCK {
        ensure(crate::memory::zero(pa + i), 0x61d);
        i = i + 4096;
    }
}

pub fn test(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    let mut model = Model::new();
    ensure(
        !model.reserve(frames, 0)
            && !model.reserve(frames, BLOCK + 1)
            && !model.reserve(frames, 0x1_0020_0000),
        0x620,
    );
    ensure(model.reserve(frames, 3 * BLOCK), 0x621);
    ensure(
        !Model::new().reserve(frames, BLOCK) && model.resident() == 0,
        0x622,
    );
    let mut queue = Queue::create(frames, kernel);
    let middle_va = BASE + MIDDLE;
    ensure(
        queue.add(frames, 30, middle_va, 1024) != 0 && queue.add(frames, 30, middle_va, 1024) != 0,
        0x623,
    );
    let a = vm(&queue, 0);
    let b = vm(&queue, 1);
    ensure(
        model.attach(a) && model.attach(b) && !model.attach(a),
        0x624,
    );
    ensure(
        !model.close(frames)
            && !model.commit(SIZE)
            && !model.commit(8)
            && !model.commit(0xffff_ffff_ffe0_0000)
            && !model.seal(0)
            && !model.store(0, 1)
            && !model.evict(0),
        0x625,
    );

    // Ein unvollständiger Upload wird nie für einen Leser sichtbar.
    ensure(
        model.commit(0)
            && !model.commit(0)
            && !model.store(1, 1)
            && !model.store(SIZE, 1)
            && model.store(BLOCK - 8, 123)
            && !model.map(frames, a, 0)
            && model.evict(0),
        0x626,
    );
    check_scrub(0x1_0000_0000);
    load(&mut model, 0);
    load(&mut model, MIDDLE);
    load(&mut model, LAST);
    ensure(model.resident() == 3 * BLOCK && !model.commit(BLOCK), 0x627);
    // Nachweis des ersten und letzten physischen Blocks sowie des letzten
    // Wortes in der Reservierung. Die spätere Nullprüfung nutzt dieselben PAs.
    ensure(
        unsafe {
            read(0x1_0000_0000) == BASE + PATTERN
                && read(0x1_0020_0000) == BASE + MIDDLE + PATTERN
                && read(0x1_ffff_fff8) == BASE + SIZE - 8 + PATTERN
        },
        0x635,
    );
    ensure(
        !model.map(frames, a, BLOCK) && !model.map(frames, a, 8) && !model.map(frames, a, SIZE),
        0x628,
    );
    ensure(
        model.map(frames, a, 0)
            && model.map(frames, b, 0)
            && model.map(frames, a, MIDDLE)
            && model.map(frames, b, MIDDLE)
            && model.map(frames, a, LAST)
            && model.map(frames, b, LAST),
        0x629,
    );
    ensure(
        !model.map(frames, a, 0)
            && !model.evict(MIDDLE)
            && !model.unmap(a, BLOCK)
            && !model.unmap(a, SIZE),
        0x62a,
    );
    say!(b"MODEL shared VA=0x1000000000 offsets=0,0x100200000,0x1ffe00000 resident=\0");
    hex(model.resident());
    newline();

    unsafe {
        timer_init();
    }
    pause(&mut queue, 1, 1);
    until_yield(&mut queue, frames, 0, 1);
    until_yield(&mut queue, frames, 1, 1);
    let a = vm(&queue, 0);
    ensure(
        model.unmap(a, MIDDLE) && !model.unmap(a, MIDDLE) && !model.evict(MIDDLE),
        0x62b,
    );
    // Ein vormals gültiger Zugriff scheitert jetzt in L2. B liest weiter.
    finish(&mut queue, frames, &mut model, 0, middle_va, 0x92000006);
    until_yield(&mut queue, frames, 1, 2);

    // Alle drei Prozesse verwenden erneut die ASID von A. Der erste hat
    // keinen freigegebenen Block und muss bereits auf L1 scheitern.
    ensure(
        queue.add(frames, 33, BASE, 64) != 0 && model.attach(vm(&queue, 0)),
        0x62c,
    );
    finish(&mut queue, frames, &mut model, 0, BASE, 0x92000005);
    ensure(
        queue.add(frames, 31, BASE, 64) != 0
            && model.attach(vm(&queue, 0))
            && model.map(frames, vm(&queue, 0), 0),
        0x62d,
    );
    finish(&mut queue, frames, &mut model, 0, BASE, 0x9200004e);
    ensure(
        queue.add(frames, 32, BASE + LAST, 64) != 0
            && model.attach(vm(&queue, 0))
            && model.map(frames, vm(&queue, 0), LAST),
        0x62e,
    );
    finish(&mut queue, frames, &mut model, 0, BASE + LAST, 0x8200000e);

    ensure(
        model.unmap(vm(&queue, 1), MIDDLE)
            && model.evict(MIDDLE)
            && !model.evict(MIDDLE)
            && model.resident() == 2 * BLOCK,
        0x62f,
    );
    check_scrub(0x1_0020_0000);
    // Eine andere logische Position erhält denselben physischen Platz.
    // Platz 0 ist durch den ersten Block belegt, daher folgt Platz 1.
    ensure(
        model.commit(MIDDLE - BLOCK)
            && model.store(MIDDLE - BLOCK, 456)
            && unsafe { read(0x1_0020_0000) } == 456
            && model.evict(MIDDLE - BLOCK),
        0x630,
    );
    ensure(!model.evict(0) && !model.evict(LAST), 0x631);
    // Der verbleibende Leser prüft beide übrigen Blöcke noch einmal komplett.
    finish(&mut queue, frames, &mut model, 1, 0, 0);
    unsafe {
        timer_stop();
    }
    ensure(
        queue.active == 0
            && !model.close(frames)
            && model.evict(0)
            && model.evict(LAST)
            && model.resident() == 0,
        0x632,
    );
    check_scrub(0x1_0000_0000);
    check_scrub(0x1_0020_0000);
    check_scrub(0x1_ffe0_0000);
    ensure(
        model.close(frames) && !model.commit(0) && !model.close(frames),
        0x633,
    );
    frames.put(SYSTEM, queue.table);
    ensure(frames.free == before, 0x634);
    say!(b"MODEL PASS virtual=8GiB pool=4GiB block=2MiB peak=6MiB readers=2 faults=4 restored=\0");
    hex(frames.free);
    newline();
}
