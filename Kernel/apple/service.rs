//! Two fixed, cooperative EL0 services with private data. The call accepts
//! register values only and never follows EL0 pointers.
use crate::phys::{read, write};
use crate::screen::Video;
use crate::{ensure, ipc, mmu};
extern "C" {
    static __el0: u8;
    static clock_start: u8;
    static clock_resume: u8;
    static format_start: u8;
    static format_resume: u8;
    static denied_read: u8;
    static denied_write: u8;
    static denied_exec: u8;
    static denied_call: u8;
    static denied_fp: u8;
    fn dispatch(ctx: u64);
    fn wait_until(time: u64);
}
const SP: u64 = mmu::STACK + mmu::PAGE - 16;
fn code(symbol: u64) -> u64 {
    let relative = symbol - (&raw const __el0) as u64;
    ensure(relative < mmu::PAGE && relative & 3 == 0, 0xa20);
    mmu::TEXT + relative
}
fn switch(id: u64) {
    let table = mmu::table(id);
    unsafe {
        asm!("dsb ish","msr ttbr0_el1,{}","isb",in(reg)table,options(nostack));
    }
}
pub(crate) struct Task {
    id: u64,
    ctx: u64,
}
impl Task {
    #[cfg(system_image)]
    pub(crate) fn foreground(ctx: u64) -> Self {
        Self { id: 4, ctx }
    }

    #[cfg(system_image)]
    pub(crate) fn application(id: u64, ctx: u64, disk: u64) -> Self {
        ensure(id == 3 || id == 4, 0xb09);
        let task = Self { id, ctx };
        task.reset(mmu::TEXT, 0);
        switch(task.id);
        let protected = mmu::user_mapping(mmu::TEXT, false) == crate::system::code(id)
            && mmu::user_mapping(mmu::TEXT, true) == 0
            && mmu::user_mapping(mmu::STACK, true) == mmu::data(task.id)
            && mmu::user_mapping(mmu::STACK - mmu::PAGE, false) == 0
            && mmu::user_mapping(disk, false) == 0
            && mmu::user_mapping(ctx, false) == 0
            && mmu::user_mapping(mmu::data(1), false) == 0
            && mmu::user_mapping(mmu::data(7 - id), false) == 0
            && mmu::user_mapping(crate::system::code(7 - id), false) == 0;
        switch(0);
        ensure(protected, 0xb08);
        task
    }

    #[cfg(system_image)]
    pub(crate) fn request(&self, a: u64, b: u64, call: u64, expected: u64, len: u64) {
        let esr = self.enter(a, b);
        unsafe {
            let pc = read(self.ctx + 256);
            ensure(
                ((self.id == 3 && call >= 8 && call <= 11)
                    || (self.id == 4 && (call == 12 || call == 13)))
                    && esr >> 26 == 0x15
                    && esr & 65535 == call
                    && pc > mmu::TEXT
                    && pc < mmu::TEXT + len
                    && pc & 3 == 0
                    && read(self.ctx) == expected
                    && read(self.ctx + 248) == SP,
                0xb10 + call,
            );
        }
    }

    fn init(&self, entry: u64, initial: u64) {
        self.reset(code(entry), initial);
    }
    fn reset(&self, pc: u64, initial: u64) {
        unsafe {
            let mut off = 0u64;
            while off < 304 {
                write(self.ctx + off, 0);
                off = off + 8;
            }
            write(self.ctx + 248, SP);
            write(self.ctx + 256, pc);
            write(self.ctx + 19 * 8, initial);
            write(self.ctx + 272, initial);
            write(mmu::data(self.id) + mmu::PAGE - 16, initial);
        }
    }
    fn enter(&self, a: u64, b: u64) -> u64 {
        unsafe {
            write(self.ctx, a);
            write(self.ctx + 8, b);
            switch(self.id);
            dispatch(self.ctx);
            switch(0);
            let mode = read(self.ctx + 264) & 15;
            ensure(mode == 0, 0xa21);
            read(self.ctx + 280)
        }
    }
    fn step(&self, a: u64, b: u64, pc: u64, calls: u64) -> u64 {
        let esr = self.enter(a, b);
        let tag = if self.id == 1 { 6u64 } else { 7u64 };
        let expected = (self.id << 48) + calls;
        unsafe {
            ensure(
                esr >> 26 == 0x15 && esr & 65535 == tag && read(self.ctx + 256) == code(pc),
                0xa22,
            );
            ensure(
                read(self.ctx + 248) == SP
                    && read(self.ctx + 19 * 8) == expected
                    && read(self.ctx + 272) == expected
                    && read(mmu::data(self.id) + mmu::PAGE - 16) == expected,
                0xa23,
            );
            read(self.ctx)
        }
    }
    fn deny(&self, entry: u64, target: u64, class: u64, status: u64, index: u64) {
        self.init(entry, 0);
        let esr = self.enter(target, 0xdeadbeef);
        let fault = class == 0x24 || class == 0x20;
        ensure(
            esr >> 26 == class
                && (!fault || (esr & 127 == status && unsafe { read(self.ctx + 288) } == target))
                && (class != 0x15 || esr & 65535 == status),
            0xa30 + index,
        );
        unsafe {
            write((&raw const crate::__report) as u64 + 512 + index * 8, esr);
        }
    }
    fn probes(&self, report: u64, fb: u64) {
        let load = (&raw const denied_read) as u64;
        let store = (&raw const denied_write) as u64;
        self.deny(load, report, 0x24, 15, 0);
        self.deny(store, mmu::TEXT, 0x24, 79, 1);
        self.deny(load, mmu::STACK - 8, 0x24, 7, 2);
        self.deny((&raw const denied_exec) as u64, mmu::STACK, 0x20, 15, 3);
        self.deny((&raw const denied_call) as u64, 0, 0x15, 99, 4);
        self.deny((&raw const denied_fp) as u64, 0, 7, 0, 5);
        self.deny(load, mmu::data(2), 0x24, 15, 6);
        self.deny(store, fb, 0x24, 79, 7);
    }
}
fn now() -> u64 {
    let n: u64;
    unsafe {
        asm!("isb","mrs {},cntvct_el0",out(reg)n,options(nostack));
    }
    n
}
fn valid(text: u64) -> bool {
    let mut i = 0u64;
    while i < 8 {
        let c = (text >> (8 * i)) & 255;
        if i == 2 || i == 5 {
            if c != 58 {
                return false;
            }
        } else if c < 48 || c > 57 {
            return false;
        }
        i = i + 1;
    }
    true
}
pub fn run(fb: &Video, report: u64, input: u64) -> ! {
    let el: u64;
    let hz: u64;
    let isa: u64;
    unsafe {
        asm!("mrs {},currentel","mrs {},cntfrq_el0","mrs {},S3_0_C0_C6_2",
        out(reg)el,out(reg)hz,out(reg)isa,options(nostack));
    }
    ensure(el == 4 && hz >= 1000 && hz <= 0xffffffff, 0xa40);
    let clock = Task {
        id: 1,
        ctx: report + 1024,
    };
    let display = Task {
        id: 2,
        ctx: report + 1536,
    };
    clock.probes(report, fb.pa);
    clock.init((&raw const clock_start) as u64, 1u64 << 48);
    display.init((&raw const format_start) as u64, 2u64 << 48);
    let channel = report + 2048;
    ipc::preflight(channel, 4);
    let tx = ipc::Endpoint::grant(channel, 4);
    let rx = ipc::Endpoint::grant(channel, 5);
    unsafe {
        write(report + 160, el >> 2);
        write(report + 168, 8);
        write(report + 200, hz);
        write(report + 208, isa & 15);
    }
    let mut receiver = crate::mtp::Receiver::new(input);
    receiver.show(fb, report);
    let start = now();
    let mut target = start;
    let mut count = 0u64;
    loop {
        while now() < target {
            // J713 has no power-state restoration path yet. Avoid entering
            // device-specific idle states during this early display probe.
            if fb.air {
                receiver.poll(now(), hz, fb, report);
                unsafe {
                    asm!("yield", options(nostack));
                }
            } else {
                unsafe {
                    wait_until(target);
                }
            }
        }
        count = count + 1;
        let ticks = now() - start;
        let seconds = clock.step(ticks, hz, (&raw const clock_resume) as u64, count);
        ensure(seconds * hz <= ticks && ticks - seconds * hz < hz, 0xa41);
        let mut received = 0u64;
        ensure(
            tx.call(1, 6, 4, seconds, &mut received) == 1
                && rx.call(17, 7, 5, 0, &mut received) == 1
                && received == seconds,
            0xa42,
        );
        let text = display.step(received, 0, (&raw const format_resume) as u64, count);
        ensure(valid(text), 0xa43);
        if fb.air && count == 1 {
            fb.progress(report, 4);
        }
        #[cfg(system_image)]
        crate::system::present(fb, report, text, count);
        #[cfg(not(system_image))]
        fb.clock(text);
        // Update the sequence only after a complete frame.
        unsafe {
            write(report + 184, seconds);
            write(report + 192, text);
            asm!("dsb sy", options(nostack));
            write(report + 176, count);
            if count == 1 {
                asm!("dsb sy", options(nostack));
                write(report, 0x414d554c);
            }
        }
        target = start + (seconds + 1) * hz;
    }
}
