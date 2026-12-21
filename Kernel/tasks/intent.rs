//! One EL0 job per input. CPU 0 starts it only from the kernel address
//! space after every previous monitor job has finished.
//! The classifier lives in intent.inc.
use super::*;
use crate::memory::{byte, PAGE};
use crate::model::{Model, BASE, BLOCK};
use crate::text::fixtures;

extern "C" {
    static __stack_guard: u8;
    static __intent_weights: u8;
    static __intent_end: u8;
    static __kernel_literals_start: u8;
    static __kernel_literals_end: u8;
}

const CLASSIFY: u64 = 40;
const WRITE_PROBE: u64 = 41;
const NO_RESULT: u64 = 0xff;

// The caller owns the input buffer. Embedded examples live on separate
// EL1-only literal pages beyond the regular frame pool.
fn valid_text(text: u64, len: u64) -> bool {
    if len == 0 || len > 64 {
        return false;
    }
    let literal = text >= (&raw const __kernel_literals_start) as u64
        && text <= (&raw const __kernel_literals_end) as u64 - len;
    if !literal && (text < 0x40080000 || text > crate::memory::END - len) {
        return false;
    }
    let mut guard = (&raw const __stack_guard) as u64;
    let mut i = 0u64;
    while i < 4 {
        if text < guard + PAGE && text + len > guard {
            return false;
        }
        guard = guard + 0x11000;
        i = i + 1;
    }
    i = 0;
    while i < len {
        let c = unsafe { byte(text + i) };
        if c < 32 || c > 126 {
            return false;
        }
        i = i + 1;
    }
    true
}

// Entries from the embedded read-only image. The upper half holds
// the trigram index and the lower half holds four weights. Gaps stay zero.
fn stage(model: &mut Model) {
    ensure(model.commit(0), 0x710);
    let mut at = (&raw const __intent_weights) as u64;
    let end = (&raw const __intent_end) as u64;
    ensure(at < end && (end - at) & 7 == 0, 0x711);
    while at < end {
        let row = unsafe { read(at) };
        let index = row >> 32;
        ensure(
            index < 19683 && model.store(index * 8, row & 0xffffffff),
            0x712,
        );
        at = at + 8;
    }
    ensure(model.seal(0) && !model.store(0, 1), 0x713);
}

fn run(frames: &mut Frames, kernel: u64, text: u64, len: u64, mode: u64) -> u64 {
    // Nine frames for the directory, one for the queue, six for the process
    // and one for the L2 table. The block lives in the model pool.
    let before = frames.free;
    let mut model = Model::new();
    if before < 17 || !model.reserve(frames, BLOCK) {
        return NO_RESULT;
    }
    stage(&mut model);
    let mut queue = Queue::create(frames, kernel);
    let ptr = queue.add(frames, mode, BASE, 32);
    ensure(ptr != 0, 0x714);
    let page = unsafe {
        let vm = &(*(ptr as *const Process)).vm;
        ensure(model.attach(vm) && model.map(frames, vm, 0), 0x715);
        vm.data_frame()
    };
    unsafe {
        write(page, NO_RESULT);
        write(page + 8, len);
        // At most 64 bytes. Neither the kernel pointer nor any other part of
        // the input buffer reaches the user process.
        let mut i = 0u64;
        while i < len {
            let c = byte(text + i);
            asm!("strb {0:w}, [{1}]", in(reg)c, in(reg)(page + 16 + i), options(nostack,preserves_flags));
            i = i + 1;
        }
        timer_init();
    }
    let slice = timer_ticks();
    let start = crate::pulse::now();
    if mode == CLASSIFY {
        crate::pulse::created(crate::pulse::INTENT, before - frames.free, 1);
    }
    while queue.active != 0 {
        queue.step(frames, slice);
    }
    unsafe {
        timer_stop();
    }

    let proc = unsafe { &*(ptr as *const Process) };
    let mut answer = NO_RESULT;
    if mode == WRITE_PROBE {
        ensure(
            proc.event == FAULT
                && proc.address == BASE
                && (proc.syndrome & 0xfc00007f) == 0x9000004e,
            0x716,
        );
    } else if proc.event == EXITED && proc.exited == 1 && proc.calls == 1 {
        answer = unsafe { read(page) };
    }
    if mode == CLASSIFY {
        crate::pulse_cpu::charge(0, crate::pulse::INTENT, proc.user_ticks);
        crate::pulse::completed(
            crate::pulse::INTENT,
            start,
            answer == NO_RESULT,
            false,
            proc.event == FAULT,
        );
        crate::pulse::released(crate::pulse::INTENT);
    }
    // Remove L2 access and TLB entries before returning private frames and
    // clearing the model block. Do this even if the quota expires.
    ensure(model.detach(frames, &proc.vm), 0x717);
    release_process(frames, ptr);
    frames.put(SYSTEM, queue.table);
    ensure(
        model.evict(0) && model.close(frames) && frames.free == before,
        0x718,
    );
    answer
}

/// The classifier returns a suggestion. It never triggers an action.
/// 1 Notes, 2 System, 3 Help, 4 Files, 0 unknown or unavailable.
pub fn infer(frames: &mut Frames, kernel: u64, text: u64, len: u64) -> u64 {
    if !valid_text(text, len) {
        return 0;
    }
    let result = run(frames, kernel, text, len, CLASSIFY);
    if result <= 4 {
        result
    } else {
        0
    }
}

pub fn infer_test(frames: &mut Frames, kernel: u64) {
    let before = frames.free;
    macro_rules! check {
        ($message:expr, $len:expr, $expected:literal) => {{
            let ptr = $message as *const _ as *const u8 as u64;
            ensure(valid_text(ptr, $len), 0x719);
            ensure(
                run(frames, kernel, ptr, $len, CLASSIFY) == $expected,
                0x720 + $expected,
            );
        }};
    }
    check!(fixtures::INTENT_NOTE_RAW, fixtures::INTENT_NOTE_LEN, 1);
    check!(fixtures::INTENT_MEMORY_RAW, fixtures::INTENT_MEMORY_LEN, 2);
    check!(fixtures::INTENT_HELP_RAW, fixtures::INTENT_HELP_LEN, 3);
    check!(fixtures::INTENT_FILES_RAW, fixtures::INTENT_FILES_LEN, 4);
    check!(
        fixtures::INTENT_UNKNOWN_RAW,
        fixtures::INTENT_UNKNOWN_LEN,
        0
    );
    // A separate process tries to modify the sealed weights.
    run(frames, kernel, 0, 0, WRITE_PROBE);
    ensure(
        super::infer(frames, kernel, 0, 0) == 0 && super::infer(frames, kernel, 0, 65) == 0,
        0x725,
    );
    ensure(frames.free == before, 0x726);
    say!(b"INTENT PASS classes=4 el0=4 unknown=1 readonly=1 restored=\0");
    hex(frames.free);
    newline();
}
