//! Linux/AArch64. Check every guest pointer page by page before access. A single
//! process on CPU 0 shares memory across up to 64 threads.
use super::{error, events, get, runtime, session, set, tty, vault};
use crate::memory::{read, write};

const RANDOM: u64 = 0xcf020000;
const LEFT: u64 = RANDOM - 8;
const SEED: u64 = 0xcf00a000;
const STATE: u64 = 0xcf040000;
const BRK: u64 = STATE + 8;
const NEXT: u64 = STATE + 16;
const SIGACT: u64 = STATE + 4096;
const THREADS: u64 = STATE + 8192;
const HEAP: u64 = 0x20000000;
const MMAP: u64 = 0x22000000;

// Context bytes [0,1040) hold GPRs, PC, SP, TLS and private SIMD state.
// Switching leaves the kernel register image at offset 1536 intact.
const STATUS: u64 = 1040;
const WAIT_ADDR: u64 = STATUS + 8;
const CLEAR_TID: u64 = STATUS + 16;
const MASK: u64 = STATUS + 24;
const ALT: u64 = STATUS + 32;
const NAME: u64 = ALT + 24;
const READY: u64 = 1;
const FUTEX: u64 = 2;
const EPOLL: u64 = 3;
const MAX_THREADS: u64 = 64;
const TTY: u64 = 4;
const SLEEP: u64 = 5;
const TIMER: u64 = 1128;
const TTY_TIME: u64 = 1120;

fn val(p: u64) -> u64 {
    unsafe { read(p) }
}
fn put(p: u64, x: u64) {
    unsafe { write(p, x) }
}
fn thread(i: u64) -> u64 {
    THREADS + (i << 12)
}
pub(super) fn valid(table: u64, p: u64, n: u64, writable: bool) -> bool {
    if n == 0 {
        return true;
    }
    if p >= 0x40000000 || n > 0x40000000 - p {
        return false;
    }
    let mut at = p;
    while at < p + n {
        if runtime::resolve(table, at, writable) == 0 {
            return false;
        }
        at = (at | 4095) + 1;
    }
    true
}
pub(super) fn load(table: u64, p: u64, n: u64) -> u64 {
    if n > 8 || !valid(table, p, n, false) {
        return 0;
    }
    let mut i = 0u64;
    let mut x = 0u64;
    while i < n {
        x = x | (get(runtime::resolve(table, p + i, false)) << (8 * i));
        i = i + 1;
    }
    x
}
pub(super) fn store(table: u64, p: u64, n: u64, x: u64) -> bool {
    if n > 8 || !valid(table, p, n, true) {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        set(runtime::resolve(table, p + i, true), (x >> (8 * i)) & 255);
        i = i + 1;
    }
    true
}
pub(super) fn transfer(table: u64, p: u64, local: u64, n: u64, output: bool) -> bool {
    if !valid(table, p, n, output) {
        return false;
    }
    let mut i = 0u64;
    while i < n {
        let pa = runtime::resolve(table, p + i, output);
        let chunk = 4096 - ((p + i) & 4095);
        let len = if n - i < chunk { n - i } else { chunk };
        if output {
            vault::copy(pa, local + i, len);
        } else {
            vault::copy(local + i, pa, len);
        }
        i = i + len;
    }
    true
}

pub(super) fn reset() {
    vault::clear(STATE, 0x42000);
    vault::clear(0xcf120000, 0x41000);
    vault::clear(0xcf100000, 0x10000);
    vault::clear(SEED, 16);
}
pub(super) fn begin(name: u64, n: u64) {
    reset();
    // ABI state, signal table, first thread, executable path and seed.
    crate::pulse_ram::allocate(5 * 4096);
    vault::copy(0xcf120000, b"/bin/" as *const _ as u64, 5);
    vault::copy(0xcf120005, name, n);
    put(BRK, HEAP);
    put(NEXT, MMAP);
    put(THREADS + STATUS, READY);
    put(THREADS + ALT + 8, 2);
    // Per-VM random bytes independent of the volume key.
    let left = val(LEFT);
    if left >= 16 && left <= 65536 {
        vault::copy(SEED, RANDOM + left - 16, 16);
        vault::clear(RANDOM + left - 16, 16);
        put(LEFT, left - 16);
    }
}
fn random(t: u64, p: u64, n: u64, flags: u64) -> u64 {
    if flags > 7 {
        return error(22);
    }
    let left = val(LEFT);
    if n == 0 {
        return 0;
    }
    if left == 0 || left > 65536 {
        return error(11);
    }
    let amount = if n < left { n } else { left };
    let src = RANDOM + left - amount;
    if !transfer(t, p, src, amount, true) {
        return error(14);
    }
    vault::clear(src, amount);
    put(LEFT, left - amount);
    amount
}

fn round(n: u64) -> u64 {
    (n + 4095) & 0xfffffffffffff000
}
fn memory(nr: u64, t: u64, addr: u64, len: u64, prot: u64, flags: u64) -> u64 {
    if nr == 214 {
        let old = val(BRK);
        if addr < HEAP || addr > MMAP {
            return old;
        }
        let a = round(old);
        let b = round(addr);
        if (b > a && !runtime::map(t, a, b - a, 3)) || (a > b && !runtime::unmap(t, b, a - b)) {
            return old;
        }
        put(BRK, addr);
        return addr;
    }
    if len == 0 || len > runtime::end() - HEAP {
        return error(22);
    }
    let size = round(len);
    if nr == 215 {
        return if runtime::unmap(t, addr, size) {
            0
        } else {
            error(22)
        };
    }
    if prot != 0 && prot != 1 && prot != 3 {
        return error(13);
    }
    if nr == 226 {
        return if runtime::protect(t, addr, size, prot) {
            0
        } else {
            error(12)
        };
    }
    // Private anonymous pages only. No file mappings or executable heaps.
    if flags & 0x22 != 0x22 || flags & 0x24032 != flags {
        return error(22);
    }
    let fixed = flags & 16 != 0;
    let base = if fixed {
        addr
    } else if session::active() {
        runtime::free_range(t, size)
    } else {
        val(NEXT)
    };
    if base < HEAP || base >= runtime::end() || size > runtime::end() - base || base & 4095 != 0 {
        return error(12);
    }
    if fixed && !runtime::unmap(t, base, size) {
        return error(22);
    }
    if !runtime::map(t, base, size, prot) {
        return error(12);
    }
    if base + size > val(NEXT) {
        put(NEXT, base + size);
    }
    base
}

fn clone_thread(ctx: u64, t: u64, flags: u64, sp: u64, parent: u64, tls: u64, child: u64) -> u64 {
    // Share the process, signals, file descriptors and address space.
    if flags & 0x10f00 != 0x10f00 || flags & 0x17d0f00 != flags || sp < 16 || sp & 15 != 0 {
        return error(22);
    }
    if !valid(t, sp - 16, 16, true)
        || (flags & 0x100000 != 0 && !valid(t, parent, 4, true))
        || (flags & 0x1200000 != 0 && !valid(t, child, 4, true))
    {
        return error(14);
    }
    let mut i = 1u64;
    while i < MAX_THREADS && val(thread(i) + STATUS) != 0 {
        i = i + 1;
    }
    if i == MAX_THREADS {
        return error(11);
    }
    let slot = thread(i);
    let tid = i + 1;
    vault::clear(slot, 4096);
    vault::copy(slot, ctx, STATUS);
    put(slot, 0);
    put(slot + 248, sp);
    if flags & 0x80000 != 0 {
        put(slot + 272, tls);
    }
    put(slot + MASK, val(thread(val(STATE)) + MASK));
    put(slot + ALT + 8, 2);
    if flags & 0x100000 != 0 {
        store(t, parent, 4, tid);
    }
    if flags & 0x1000000 != 0 {
        store(t, child, 4, tid);
    }
    if flags & 0x200000 != 0 {
        put(slot + CLEAR_TID, child);
    }
    put(slot + STATUS, READY);
    crate::pulse_ram::allocate(4096);
    let mut live = 0u64;
    let mut index = 0u64;
    while index < MAX_THREADS {
        if val(thread(index) + STATUS) != 0 {
            live = live + 1;
        }
        index = index + 1;
    }
    crate::pulse::external_threads(live);
    tid
}

fn wake(addr: u64, n: u64) -> u64 {
    let mut i = 0u64;
    let mut woken = 0u64;
    while i < MAX_THREADS && woken < n {
        let b = thread(i);
        if val(b + STATUS) == FUTEX && val(b + WAIT_ADDR) == addr {
            put(b + STATUS, READY);
            put(b, 0);
            woken = woken + 1;
        }
        i = i + 1;
    }
    woken
}

fn frequency() -> u64 {
    let hz: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    hz
}
fn after(t: u64, p: u64, absolute: bool, realtime: bool) -> u64 {
    if !valid(t, p, 16, false) {
        return 0;
    }
    let mut s = load(t, p, 8);
    let ns = load(t, p + 8, 8);
    if ns >= 1000000000 {
        return 0;
    }
    if absolute && realtime {
        if s < session::epoch() {
            return 1;
        }
        s = s - session::epoch();
    }
    if s > 86400 * 365 {
        return 0xffffffffffffffff;
    }
    let hz = frequency();
    let base = if absolute { 1u64 } else { runtime::now() };
    base + s * hz + crate::paint::div(ns * hz, 1000000000)
}

// The same deadline covers UART, network and timer waits.
pub(super) fn schedule(ctx: u64, t: u64, deadline: u64) -> u64 {
    let id = val(STATE);
    let cur = thread(id);
    if val(cur + STATUS) != 0 {
        vault::copy(cur, ctx, STATUS);
        put(cur + TTY_TIME, val(ctx + TTY_TIME));
    }
    loop {
        let now = runtime::now();
        if now >= deadline {
            return 2;
        }
        let mut j = 1u64;
        while j <= MAX_THREADS {
            let i = (id + j) & (MAX_THREADS - 1);
            let b = thread(i);
            let state = val(b + STATUS);
            let timeout = val(b + TIMER);
            if state == EPOLL || state == TTY {
                let r = if state == EPOLL {
                    events::call(22, b, t)
                } else {
                    tty::call(val(b + 64) & 0xffffffff, b, t)
                };
                if r != events::WAIT {
                    put(b, r);
                    put(b + STATUS, READY);
                } else if state == EPOLL && timeout != 0 && now >= timeout {
                    put(b, 0);
                    put(b + STATUS, READY);
                }
            } else if (state == FUTEX || state == SLEEP) && timeout != 0 && now >= timeout {
                put(b, if state == FUTEX { error(110) } else { 0 });
                put(b + STATUS, READY);
            }
            if val(b + STATUS) == READY {
                put(STATE, i);
                vault::copy(ctx, b, STATUS);
                put(ctx + TTY_TIME, val(b + TTY_TIME));
                return 0;
            }
            j = j + 1;
        }
        if !session::active() {
            return 2;
        }
        runtime::idle(frequency() >> 9);
    }
}

fn signals(nr: u64, t: u64, cur: u64, a: u64, b: u64, c: u64, d: u64) -> u64 {
    if nr == 132 {
        if b != 0 && !transfer(t, b, cur + ALT, 24, true) {
            return error(14);
        }
        if a != 0 && !transfer(t, a, cur + ALT, 24, false) {
            return error(14);
        }
        return 0;
    }
    if d != 8 {
        return error(22);
    }
    if nr == 134 {
        if a == 0 || a > 64 || a == 9 || a == 19 {
            return error(22);
        }
        let slot = SIGACT + 32 * a;
        if c != 0 && !transfer(t, c, slot, 32, true) {
            return error(14);
        }
        if b != 0 && !transfer(t, b, slot, 32, false) {
            return error(14);
        }
        return 0;
    }
    let old = val(cur + MASK);
    if b != 0 && !valid(t, b, 8, false) {
        return error(14);
    }
    let mask = load(t, b, 8);
    if c != 0 && !store(t, c, 8, old) {
        return error(14);
    }
    if b != 0 {
        let m = match a {
            0 => old | mask,
            1 => old & (0xffffffffffffffff - mask),
            2 => mask,
            _ => return error(22),
        };
        put(cur + MASK, m & 0xfffffffffffbfeff);
    }
    0
}

fn clock(t: u64, id: u64, p: u64) -> u64 {
    if (id != 0 || !session::active()) && id != 1 && id != 4 && id != 6 && id != 7 {
        return error(22);
    }
    let ticks: u64;
    let hz: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0","mrs {},cntfrq_el0",out(reg) ticks,out(reg) hz,options(nostack));
    }
    let s = crate::paint::div(ticks, hz);
    let ns = crate::paint::div((ticks - s * hz) * 1000000000, hz);
    if !valid(t, p, 16, true)
        || !store(t, p, 8, if id == 0 { s + session::epoch() } else { s })
        || !store(t, p + 8, 8, ns)
    {
        return error(14);
    }
    0
}

fn poll(t: u64, p: u64, n: u64, timeout: u64) -> u64 {
    if n > 64
        || timeout == 0
        || !valid(t, timeout, 16, false)
        || load(t, timeout, 8) != 0
        || load(t, timeout + 8, 8) != 0
    {
        return error(38);
    }
    if !valid(t, p, n * 8, true) {
        return error(14);
    }
    let mut count = 0u64;
    let mut i = 0u64;
    while i < n {
        let at = p + i * 8;
        let fd = load(t, at, 4);
        let requested = load(t, at + 4, 2);
        let result = if fd == 0 {
            requested & 1
        } else if fd <= 2 {
            requested & 4
        } else if fd >= 0x80000000 {
            0
        } else {
            32
        };
        store(t, at + 6, 2, result);
        if result != 0 {
            count = count + 1;
        }
        i = i + 1;
    }
    count
}

pub(super) fn call(nr: u64, ctx: u64, t: u64, deadline: u64) -> u64 {
    let a = val(ctx);
    let b = val(ctx + 8);
    let c = val(ctx + 16);
    let d = val(ctx + 24);
    let e = val(ctx + 32);
    let id = val(STATE);
    let cur = thread(id);
    let mut switch = false;
    let fd = a & 0xffffffff;
    let result = match nr {
        23 | 25 | 29 | 57 | 62 | 63 | 73 | 80
            if (session::interactive() || session::asking())
                && (nr == 73 || fd <= 2 || (fd >= 48 && fd <= 55)) =>
        {
            put(ctx + TTY_TIME, 0);
            let r = tty::call(nr, ctx, t);
            if r == tty::WAIT {
                put(cur + STATUS, TTY);
                return schedule(ctx, t, deadline);
            }
            r
        }
        101 | 115 if session::active() => {
            let until = if nr == 101 {
                after(t, a, false, false)
            } else {
                after(t, c, b & 1 != 0, a == 0)
            };
            if until == 0 {
                error(22)
            } else {
                put(cur + TIMER, until);
                put(cur + STATUS, SLEEP);
                switch = true;
                0
            }
        }
        93 => {
            let p = val(cur + CLEAR_TID);
            if p != 0 && store(t, p, 4, 0) {
                wake(p, 1);
            }
            put(cur + STATUS, 0);
            crate::pulse_ram::release(4096);
            let mut i = 0u64;
            while i < MAX_THREADS && val(thread(i) + STATUS) == 0 {
                i = i + 1;
            }
            if i == MAX_THREADS {
                return 1;
            }
            return schedule(ctx, t, deadline);
        }
        94 => return 1,
        96 => {
            put(cur + CLEAR_TID, a);
            id + 1
        }
        98 => {
            if a & 3 != 0 {
                error(22)
            } else if !valid(t, a, 4, false) {
                error(14)
            } else if b == 1 || b == 129 || b == 10 || b == 138 {
                wake(a, c & 0xffffffff)
            } else if (b == 0 || b == 128 || b & 0x7f == 9) && (d == 0 || session::active()) {
                let until = if d == 0 {
                    0u64
                } else {
                    after(t, d, b & 0x7f == 9, b & 256 != 0)
                };
                if d != 0 && until == 0 {
                    put(ctx, error(22));
                    return 0;
                }
                put(cur + TIMER, until);
                if load(t, a, 4) != c & 0xffffffff {
                    error(11)
                } else {
                    put(cur + WAIT_ADDR, a);
                    put(cur + STATUS, FUTEX);
                    switch = true;
                    0
                }
            } else {
                error(38)
            }
        }
        113 => clock(t, a, b),
        123 => {
            if a != 0 && a != id + 1 {
                error(3)
            } else if b < 8 || b & 7 != 0 {
                error(22)
            } else if store(t, c, 8, 1) {
                8
            } else {
                error(14)
            }
        }
        124 => {
            switch = true;
            0
        }
        132 | 134 | 135 => signals(nr, t, cur, a, b, c, d),
        167 => {
            if a == 15 {
                if transfer(t, b, cur + NAME, 16, false) {
                    set(cur + NAME + 15, 0);
                    0
                } else {
                    error(14)
                }
            } else if a == 16 {
                if transfer(t, b, cur + NAME, 16, true) {
                    0
                } else {
                    error(14)
                }
            } else {
                error(22)
            }
        }
        160 if session::active() => {
            if !valid(t, a, 390, true) {
                error(14)
            } else {
                let mut i = 0u64;
                while i < 390 {
                    store(t, a + i, 1, 0);
                    i = i + 1;
                }
                transfer(t, a, b"LumaOS" as *const _ as u64, 6, true);
                transfer(t, a + 65, b"luma" as *const _ as u64, 4, true);
                transfer(t, a + 130, b"0.9.3" as *const _ as u64, 5, true);
                transfer(t, a + 260, b"aarch64" as *const _ as u64, 7, true);
                0
            }
        }
        261 if session::active() && (a == 0 || a == 1) && c == 0 && (b == 3 || b == 7) => {
            let limit = if b == 3 { 2097152u64 } else { 96u64 };
            if d == 0
                || (valid(t, d, 16, true) && store(t, d, 8, limit) && store(t, d + 8, 8, limit))
            {
                0
            } else {
                error(14)
            }
        }
        172 => 1,
        173 => 0,
        174 | 175 | 176 | 177 => 1000,
        178 => id + 1,
        222 if session::active() && d == 1 && super::home::descriptor(e) => {
            let at = runtime::shared(t, b, e, c, val(ctx + 40));
            if at == 0 {
                error(19)
            } else {
                at
            }
        }
        214 | 215 | 222 | 226 => memory(nr, t, a, b, c, d),
        220 => {
            let r = clone_thread(ctx, t, a, b, c, d, e);
            switch = r <= MAX_THREADS;
            r
        }
        278 => random(t, a, b, c),
        73 => poll(t, a, b, c),
        17 | 34 | 35 | 36 | 38 | 43 | 48 | 53 | 56 | 61 | 78 | 79 | 80 | 276 | 291 | 439 => {
            super::home::call(nr, ctx, t)
        }
        25 | 32 | 44 | 46 | 52 | 57 | 62 | 63 | 64 | 67 | 68 | 82 | 83
            if super::home::descriptor(fd) =>
        {
            super::home::call(nr, ctx, t)
        }
        29 if fd < 16 || super::home::descriptor(fd) => error(25),
        19 | 20 | 21 | 22 | 23 | 25 | 29 | 57 | 63 | 64 | 65 | 66 | 198 | 199 | 203 | 204 | 205
        | 206 | 207 | 208 | 209 | 210 | 211 | 212 => {
            let r = events::call(nr, ctx, t);
            if nr == 22 && r == events::WAIT {
                let ms = d & 0xffffffff;
                put(
                    cur + TIMER,
                    if ms < 0x80000000 {
                        runtime::now() + crate::paint::div(ms * frequency(), 1000)
                    } else {
                        0
                    },
                );
                put(cur + STATUS, EPOLL);
                return schedule(ctx, t, deadline);
            }
            r
        }

        _ => error(38),
    };
    put(ctx, result);
    if switch {
        schedule(ctx, t, deadline)
    } else {
        0
    }
}

// Synchronous ISA probes may use siglongjmp from their registered SIGILL
// handler. There is no general signal trampoline. Only a simple handler on an
// executable EL0 page is allowed.
pub(super) fn illegal(ctx: u64, table: u64) -> bool {
    let action = SIGACT + 4 * 32;
    let handler = val(action);
    let flags = val(action + 8);
    let cur = thread(val(STATE));
    let mask = val(cur + MASK);
    if flags & 4 != 0 || mask & 8 != 0 || !runtime::executable(table, handler) {
        return false;
    }
    let sp = val(ctx + 248);
    if sp < 16 || sp & 15 != 0 || !valid(table, sp - 16, 16, true) {
        return false;
    }
    let blocked = if flags & 0x40000000 == 0 { 8u64 } else { 0u64 };
    put(cur + MASK, mask | blocked | val(action + 24));
    if flags & 0x80000000 != 0 {
        put(action, 0);
    }
    put(ctx, 4);
    put(ctx + 240, 0);
    put(ctx + 256, handler);
    true
}
