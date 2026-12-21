//! Direct, local commands shared by the Luma prompt and LumaFLY.
//! Do not route model output, file contents or stored facts into this parser.
use super::*;
use crate::pulse_accel as accel;
use crate::pulse_io as io;
use crate::{
    pulse as stats, pulse_ai as ai, pulse_cpu as cpu, pulse_history as history,
    pulse_watch as watch, text::desktop,
};
use crate::{pulse_opt as opt, pulse_resources as res};

macro_rules! word {
    ($span:expr,$name:literal) => {{
        let item = $span;
        let literal = $name as *const _ as u64;
        let mut i = 0u64;
        while i < item.n && get(literal + i) != 0 && fold(get(item.p + i)) == get(literal + i) {
            i = i + 1;
        }
        i == item.n && get(literal + i) == 0
    }};
}

fn parse(p: u64, n: u64) -> Span {
    let mut input = Span { p, n }.after(0);
    if word!(input.word(), b"fly\0") || word!(input.word(), b"lumafly\0") {
        input = input.rest();
    }
    if !word!(input.word(), b"pulse\0") {
        return Span { p: 0, n: 0 };
    }
    input = input.rest();
    while input.n > 0 && get(input.p + input.n - 1) == 32 {
        input.n = input.n - 1;
    }
    input
}
fn name(out: &mut Text, id: u64) {
    if id == stats::INTENT {
        add!(out, b"Intent\0");
        return;
    }
    out.msg(match id {
        NOTES => desktop::APP_NOTES,
        SYSTEM_APP => desktop::APP_SYSTEM,
        HELP => desktop::APP_HELP,
        FILES => desktop::APP_FILES,
        LUMA => desktop::APP_LUMA,
        LM => desktop::PULSE_LM,
        PLANNER => desktop::PULSE_PLAN,
        WEB_PROCESS => desktop::APP_WEB,
        SCRIPT_A_PROCESS => desktop::PULSE_A,
        SCRIPT_B_PROCESS => desktop::PULSE_B,
        _ => desktop::PULSE_EXTERNAL,
    });
}
fn reason(out: &mut Text, code: u64) {
    out.msg(match code {
        1 => desktop::PULSE_SLOW,
        2 => desktop::PULSE_REPEATED,
        3 => desktop::PULSE_TIMEOUT,
        4 => desktop::PULSE_FAULT,
        _ => desktop::PULSE_CLEAR,
    });
}
fn watcher(out: &mut Text) {
    add!(out, b"LumaFLY  \0");
    if !watch::enabled() {
        out.msg(desktop::PULSE_PAUSED);
        return;
    }
    if watch::pending() == 0 {
        out.msg(messages::PULSE_WATCHING);
        return;
    }
    out.number(watch::pending());
    add!(out, b"  #\0");
    out.number(watch::last_id());
    out.space();
    name(out, watch::last_id());
    add!(out, b" / \0");
    reason(out, watch::reason());
    add!(out, b"\nus=\0");
    out.number(watch::elapsed_us());
    add!(out, b" baseline_us=\0");
    out.number(watch::baseline_us());
    add!(out, b"\npulse watch ack\0");
}
fn model(out: &mut Text) {
    match ai::model() {
        2 => add!(out, b"GGUF\0"),
        3 => out.msg(desktop::FLY_NAME),
        4 => out.msg(desktop::SCRIPT_NAME),
        _ => out.msg(desktop::PULSE_LM),
    }
}
fn inference(out: &mut Text) {
    model(out);
    add!(out, b"  bytes=\0");
    out.number(ai::bytes());
    add!(out, b" CPU=\0");
    out.number(ai::workers());
    add!(out, b"\nruns=\0");
    out.number(ai::runs());
    add!(out, b" errors=\0");
    out.number(ai::errors());
    add!(out, b" empty=\0");
    out.number(ai::empty());
    add!(out, b"\ntokens=\0");
    out.number(ai::tokens());
    add!(out, b" total=\0");
    out.number(ai::total());
    add!(out, b"\nus=\0");
    out.number(ai::elapsed_us());
    add!(out, b" tok/s=\0");
    let r = ai::rate();
    out.number(div(r, 10));
    out.push(46);
    out.number(r - div(r, 10) * 10);
    add!(out, b"\nrows=\0");
    let mut i = 0u64;
    while i < ai::workers() && i < 4 {
        if i != 0 {
            out.push(47);
        }
        out.number(ai::rows(i));
        i = i + 1;
    }
}
fn percent(out: &mut Text, n: u64) {
    let whole = div(n, 10);
    out.number(whole);
    out.push(46);
    out.number(n - whole * 10);
    out.push(37);
}
fn cores(out: &mut Text) {
    let mut i = 0u64;
    while i < 4 {
        if i != 0 {
            out.space();
        }
        add!(out, b"CPU\0");
        out.number(i);
        out.push(61);
        if cpu::window_us() == 0 {
            add!(out, b"--\0");
        } else {
            percent(out, cpu::core_load(i));
        }
        i = i + 1;
    }
    add!(out, b"\nwindow_us=\0");
    out.number(cpu::window_us());
}
fn recovery(out: &mut Text) {
    add!(out, b"restarts=\0");
    out.number(watch::restarts(0));
    add!(out, b" blocked=\0");
    out.number(watch::blocked());
}
fn memory(out: &mut Text, free: u64) {
    let mut live = 0u64;
    let mut i = 1u64;
    while i <= stats::LAST {
        if stats::known(i) {
            let item = stats::sample(i, 0);
            if item.frames > 0 {
                live = live + 1;
            }
        }
        i = i + 1;
    }
    add!(out, b"resident=\0");
    out.number(live);
    add!(out, b" private_KiB=\0");
    out.number(res::private_total() >> 10);
    add!(out, b"\npool_free_KiB=\0");
    out.number(free * 4);
    add!(out, b" pool_KiB=\0");
    out.number((crate::memory::END - crate::memory::BASE) >> 10);
    let s = crate::pulse_ram::snapshot(free);
    add!(out, b"\nRAM_KiB=\0");
    out.number(s.used >> 10);
    add!(out, b" total_KiB=\0");
    if crate::pulse_ram::total() == 0 {
        add!(out, b"-- reserved_KiB=--\0");
    } else {
        out.number(crate::pulse_ram::total() >> 10);
        add!(out, b" reserved_KiB=\0");
        out.number(s.reserved >> 10);
    }
}
fn breakdown(out: &mut Text, free: u64) {
    let s = crate::pulse_ram::snapshot(free);
    memory(out, free);
    print(out);
    add!(out, b"KiB kernel=\0");
    out.number(s.kernel >> 10);
    add!(out, b" frames=\0");
    out.number(s.frames >> 10);
    add!(out, b" graphics=\0");
    out.number(s.graphics >> 10);
    add!(out, b" models=\0");
    out.number(s.models >> 10);
    add!(out, b" files=\0");
    out.number(s.files >> 10);
    add!(out, b" db=\0");
    out.number(s.db >> 10);
    add!(out, b" drivers=\0");
    out.number(s.drivers >> 10);
    add!(out, b" external=\0");
    out.number(s.external >> 10);
    print(out);
}
fn summary(out: &mut Text, free: u64) {
    add!(out, b"Luma Pulse  /  CPU 4\n\0");
    memory(out, free);
    out.line();
    model(out);
    add!(out, b"  runs=\0");
    out.number(ai::runs());
    out.line();
    watcher(out);
    if watch::pending() == 0 {
        add!(out, b"\npulse help\0");
    }
}
// A bare number selects a stable role. The desktop suffix #N selects
// exactly that incarnation, even when N also names a different role.
fn requested_role(arg: Span) -> u64 {
    if arg.n == 0 || get(arg.p) != 35 {
        return arg.number();
    }
    if arg.n < 2 || arg.n > 19 {
        return 0;
    }
    let mut serial = 0u64;
    let mut i = 1u64;
    while i < arg.n {
        let digit = get(arg.p + i);
        if digit < 48 || digit > 57 {
            return 0;
        }
        serial = serial * 10 + digit - 48;
        i = i + 1;
    }
    let mut id = 1u64;
    while id <= stats::LAST {
        if stats::known(id) && stats::sample(id, 0).serial == serial {
            return id;
        }
        id = id + 1;
    }
    stats::LAST + 1
}
fn process(out: &mut Text, id: u64, details: bool) {
    if !stats::known(id) {
        out.msg(messages::PULSE_NONE);
        return;
    }
    let s = stats::sample(id, stats::now());
    out.push(35);
    out.number(id);
    out.space();
    name(out, id);
    add!(out, b"  \0");
    out.msg(match s.state {
        1 => desktop::PULSE_ACTIVE,
        2 => desktop::PULSE_FAILED,
        3 => desktop::PULSE_DONE,
        _ => desktop::PULSE_IDLE,
    });
    if details {
        out.line();
    } else {
        out.space();
    }
    add!(out, b"calls=\0");
    out.number(s.calls);
    add!(out, b" us=\0");
    out.number(s.total_us);
    add!(out, b" KiB=\0");
    out.number(res::current(id) >> 10);
    add!(out, b" CPU=\0");
    if cpu::window_us() == 0 {
        add!(out, b"--\0");
    } else {
        percent(out, cpu::load(id));
    }
    if details {
        add!(out, b"\nserial=\0");
        out.number(s.serial);
        add!(out, b" starts=\0");
        out.number(s.starts);
        add!(out, b" threads=\0");
        out.number(s.threads);
        add!(out, b"\ninstance_us=\0");
        out.number(cpu::instance_us(id));
        add!(out, b" instance_cpu=\0");
        if cpu::window_us() == 0 {
            add!(out, b"--\0");
        } else {
            percent(out, cpu::instance_load(id));
        }
        add!(out, b"\nlast_us=\0");
        out.number(s.last_us);
        add!(out, b" alloc_KiB=\0");
        out.number(s.allocated * 4);
        add!(out, b" errors=\0");
        out.number(s.errors);
        add!(out, b"\ncore_us=\0");
        let mut i = 0u64;
        while i < 4 {
            if i != 0 {
                out.push(47);
            }
            out.number(cpu::user_us(i, id));
            i = i + 1;
        }
        add!(out, b" restarts=\0");
        out.number(watch::restarts(id));
    }
    if watch::reason_for(id) != 0 {
        if details {
            out.line();
        } else {
            out.space();
        }
        reason(out, watch::reason_for(id));
    }
}

fn optimizer(out: &mut Text) {
    add!(out, b"LumaFLY optimize=\0");
    match opt::mode() {
        0 => add!(out, b"off\0"),
        2 => add!(out, b"pressure\0"),
        _ => add!(out, b"balanced\0"),
    }
    add!(out, b" reason=\0");
    match opt::reason() {
        1 => add!(out, b"cpu\0"),
        2 => add!(out, b"ram\0"),
        3 => add!(out, b"network\0"),
        4 => add!(out, b"disk\0"),
        _ => add!(out, b"none\0"),
    }
    add!(out, b" target=\0");
    out.number(opt::target());
    add!(out, b" actions=\0");
    out.number(opt::actions());
    out.line();
    out.msg(match opt::mode() {
        0 => desktop::PULSE_OPT_OFF,
        2 => desktop::PULSE_PRESSURE,
        _ => desktop::PULSE_BALANCED,
    });
}

// One command line in the GUI is at most 256 bytes. The serial monitor
// emits each row separately through the same bounded formatter.
pub(in crate::agent) fn command(out: &mut Text, p: u64, n: u64, free: u64, gui: bool) -> u64 {
    let args = parse(p, n);
    if args.p == 0 {
        return 0;
    }
    let verb = args.word();
    let arg = args.rest();
    let devices = word!(args, b"io\0")
        || word!(args, b"hardware\0")
        || word!(args, b"gpu\0")
        || word!(args, b"npu\0");
    let history = word!(args, b"history\0");
    if word!(args, b"resources\0") || word!(args, b"resources live\0") {
        optimizer(out);
        return OPEN_RESOURCES;
    } else if word!(verb, b"optimize\0") {
        if word!(arg, b"on\0") {
            opt::set_enabled(true);
        } else if word!(arg, b"off\0") {
            opt::set_enabled(false);
        } else if arg.n != 0 {
            out.msg(messages::PULSE_HELP);
            return GUIDE;
        }
        optimizer(out);
    } else if args.n == 0
        || word!(args, b"live\0")
        || word!(args, b"processes\0")
        || history
        || devices
    {
        summary(out, free);
        if gui {
            return if devices {
                OPEN_DEVICES
            } else if history {
                OPEN_HISTORY
            } else {
                OPEN_PULSE
            };
        }
    } else if word!(args, b"cpu\0") {
        cores(out);
        out.line();
        recovery(out);
    } else if word!(args, b"memory\0") {
        memory(out, free);
    } else if word!(args, b"ai\0") {
        inference(out);
    } else if word!(verb, b"process\0") && requested_role(arg) > 0 {
        process(out, requested_role(arg), true);
    } else if word!(verb, b"watch\0") {
        if word!(arg, b"on\0") {
            watch::set_enabled(true);
        } else if word!(arg, b"off\0") {
            watch::set_enabled(false);
        } else if word!(arg, b"ack\0") {
            watch::ack();
        } else if arg.n != 0 {
            out.msg(messages::PULSE_HELP);
            return GUIDE;
        }
        watcher(out);
        out.line();
        recovery(out);
        if watch::pending() == 0 {
            add!(out, b"\npulse watch on / off / ack\0");
        }
    } else {
        out.msg(messages::PULSE_HELP);
    }
    GUIDE
}
fn print(out: &mut Text) {
    let mut i = 0u64;
    while i < out.n {
        let c = get(out.p + i);
        if c == 10 {
            crate::newline();
        } else {
            unsafe {
                crate::uart_byte(c);
            }
        }
        i = i + 1;
    }
    crate::newline();
    out.n = 0;
}
fn table(out: &mut Text) {
    let mut i = 1u64;
    let mut any = false;
    while i <= stats::LAST {
        if stats::known(i) {
            process(out, i, false);
            print(out);
            any = true;
        }
        i = i + 1;
    }
    if !any {
        out.msg(messages::PULSE_NONE);
        print(out);
    }
}
fn resource_row(out: &mut Text, id: u64, session: bool) {
    add!(out, b"role=\0");
    out.number(id);
    add!(out, b" serial=\0");
    out.number(if id == 0 {
        0
    } else {
        stats::sample(id, 0).serial
    });
    add!(out, b" ram_KiB=\0");
    out.number(res::current(id) >> 10);
    add!(out, b" peak_KiB=\0");
    out.number(
        if session {
            res::session_peak(id)
        } else {
            res::peak(id)
        } >> 10,
    );
    let mut k = 0u64;
    while k < 4 {
        match k {
            0 => add!(out, b" rx=\0"),
            1 => add!(out, b" tx=\0"),
            2 => add!(out, b" read=\0"),
            _ => add!(out, b" write=\0"),
        }
        out.number(res::bytes(id, k, session));
        k = k + 1;
    }
    out.space();
    if id == 0 {
        out.msg(desktop::PULSE_SYSTEM_WIDE);
    } else {
        name(out, id);
    }
    print(out);
    k = 0;
    while k < 4 {
        match k {
            0 => add!(out, b"rx_Bps=\0"),
            1 => add!(out, b" tx_Bps=\0"),
            2 => add!(out, b" read_Bps=\0"),
            _ => add!(out, b" write_Bps=\0"),
        }
        out.number(if session {
            res::session_rate(id, k)
        } else {
            res::rate(id, k)
        });
        k = k + 1;
    }
    print(out);
}
// A supervised CLI can ask for its live snapshot while still resident.
// The formatter writes at most 256 bytes into the unused EL1 context tail.
pub(crate) fn supervised(buf: u64) {
    let mut out = Text { p: buf, n: 0 };
    crate::newline();
    resource_row(&mut out, stats::EXTERNAL, false);
}
fn resources(out: &mut Text, free: u64, session: bool) {
    res::system(free);
    if session {
        add!(out, b"Luma Pulse / scope=session\0");
    } else {
        add!(out, b"Luma Pulse / scope=instance\0");
    }
    add!(out, b" window_us=\0");
    out.number(cpu::window_us());
    print(out);
    optimizer(out);
    print(out);
    let mut i = 0u64;
    while i <= stats::LAST {
        if i == 0 || stats::known(i) {
            resource_row(out, i, session);
        }
        i = i + 1;
    }
}
fn reading(out: &mut Text, ppm: u64) {
    if ppm > 0 && ppm < 1000 {
        add!(out, b"<0.1%\0");
    } else {
        percent(out, div(ppm + 500, 1000));
    }
}
fn accelerators(out: &mut Text) {
    let mut id = accel::GPU;
    while id <= accel::NPU {
        if id == accel::GPU {
            add!(out, b"GPU=\0");
        } else {
            add!(out, b"  NPU=\0");
        }
        if accel::valid(id) {
            reading(out, accel::ppm(id));
        } else {
            out.msg(desktop::PULSE_ABSENT);
            if accel::present(id) {
                add!(out, b" (\0");
                out.msg(desktop::PULSE_NO_METER);
                out.push(41);
            }
        }
        id = id + 1;
    }
    print(out);
}
fn transfers(out: &mut Text) {
    add!(out, b"network=\0");
    out.number(io::network());
    add!(out, b" disks=\0");
    out.number(io::disks());
    print(out);
    let mut i = 0u64;
    while i < 4 {
        match i {
            0 => add!(out, b"rx\0"),
            1 => add!(out, b"tx\0"),
            2 => add!(out, b"read\0"),
            _ => add!(out, b"write\0"),
        }
        add!(out, b" bytes=\0");
        out.number(io::bytes(i));
        add!(out, b" ops=\0");
        out.number(io::ops(i));
        add!(out, b" B/s=\0");
        out.number(io::rate(i));
        add!(out, b" max=\0");
        out.number(history::peak(i + 3));
        print(out);
        i = i + 1;
    }
}
// One printable character per completed interval, oldest on the left.
fn trends(out: &mut Text) {
    let count = history::count();
    add!(out, b"samples=\0");
    out.number(count);
    add!(out, b" span_s=\0");
    out.number(div(history::span() + 500000, 1000000));
    print(out);
    let mut s = 0u64;
    while s < 7 {
        match s {
            0 => add!(out, b"CPU \0"),
            1 => add!(out, b"RAM \0"),
            2 => add!(out, b"AI  \0"),
            3 => add!(out, b"RX  \0"),
            4 => add!(out, b"TX  \0"),
            5 => add!(out, b"RD  \0"),
            _ => add!(out, b"WR  \0"),
        }
        if (s == 1 && crate::pulse_ram::total() == 0)
            || (s >= 3 && s < 5 && io::network() == 0)
            || (s >= 5 && io::disks() == 0)
        {
            add!(out, b"--\0");
            print(out);
            s = s + 1;
            continue;
        }
        let high = history::peak(s);
        out.push(91);
        let mut i = 0u64;
        while i < count {
            let v = history::value(i, s);
            let k = if v == 0 { 0 } else { 1 + div(v * 8, high) };
            out.push(get(b" .:-=+*#%@" as *const _ as u64 + k));
            i = i + 1;
        }
        out.push(93);
        if count != 0 && s < 3 {
            out.space();
            reading(out, history::latest(s));
            add!(out, b" max=\0");
            reading(out, high);
        } else if count != 0 {
            out.space();
            out.number(history::latest(s));
            add!(out, b" B/s max=\0");
            out.number(high);
        }
        print(out);
        s = s + 1;
    }
}
pub(in crate::agent) fn terminal(frames: &mut Frames, kernel: u64, buf: u64, n: u64) -> bool {
    let args = parse(buf, n);
    if args.p == 0 {
        return false;
    }
    let mut out = Text { p: buf + 256, n: 0 };
    if word!(args, b"resources\0") || word!(args, b"ledger\0") {
        cpu::poll(frames);
        resources(&mut out, frames.free, word!(args, b"ledger\0"));
        return true;
    }
    if word!(args.word(), b"process\0") {
        let id = requested_role(args.rest());
        if id == 0 {
            return false;
        }
        cpu::poll(frames);
        process(&mut out, id, true);
        print(&mut out);
        if stats::known(id) {
            resource_row(&mut out, id, false);
        }
        return true;
    }
    if word!(args, b"gpu\0") || word!(args, b"npu\0") {
        cpu::poll(frames);
        accelerators(&mut out);
        return true;
    }
    if word!(args, b"memory\0") {
        cpu::poll(frames);
        breakdown(&mut out, frames.free);
        return true;
    }
    if word!(args, b"io\0") || word!(args, b"hardware\0") {
        cpu::poll(frames);
        if word!(args, b"hardware\0") {
            breakdown(&mut out, frames.free);
            accelerators(&mut out);
        }
        transfers(&mut out);
        return true;
    }
    if word!(args, b"history\0") {
        cpu::poll(frames);
        trends(&mut out);
        return true;
    }
    if word!(args.word(), b"run\0") {
        let command = args.rest();
        crate::linux::supervise(frames, kernel, command.p, command.n);
        return true;
    }
    if word!(args, b"processes\0") {
        cpu::poll(frames);
        table(&mut out);
        return true;
    }
    let by_process = word!(args, b"resources live\0");
    if !by_process && !word!(args, b"live\0") {
        return false;
    }
    let mut next = 0u64;
    let mut sample = 0u64;
    let period = stats::hz();
    loop {
        let now = stats::now();
        if now >= next {
            next = now + period;
            sample = sample + 1;
            say!(b"\x1b[2J\x1b[H\0");
            cpu::poll(frames);
            if by_process {
                resources(&mut out, frames.free, false);
            } else {
                summary(&mut out, frames.free);
                print(&mut out);
                cores(&mut out);
                out.space();
                recovery(&mut out);
                print(&mut out);
                accelerators(&mut out);
                trends(&mut out);
                table(&mut out);
                inference(&mut out);
                print(&mut out);
                add!(out, b"LumaFLY due=\0");
                out.number(super::due());
                if crate::lumadb::mounted() {
                    add!(out, b"  LumaDB phase=\0");
                    out.number(crate::lumadb::phase());
                    add!(out, b" scanned=\0");
                    out.number(crate::lumadb::scanned());
                    out.push(47);
                    out.number(crate::lumadb::target());
                }
                print(&mut out);
            }
            add!(out, b"q / Esc  #\0");
            out.number(sample);
            print(&mut out);
        }
        if super::super::ready() {
            let c = unsafe { crate::uart_get() };
            if c == 113 || c == 81 || c == 27 || c == 3 {
                return true;
            }
        }
        super::super::tick(frames, kernel);
        if !crate::lumadb::service() {
            crate::desktop::idle();
        }
    }
}
