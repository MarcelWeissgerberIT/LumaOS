"""Verify LumaFLY's reversible pressure response on real ARM64 LumaDB traffic."""

from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import time

from test_db_growth import fill, guest, stats, wait_swap
from test_fly import PROMPT, ask
from test_pulse_attribution import records
from test_pulse_io import parse
from test_pulse_restart import copy_inputs
from test_scheduler import replace_once
from test_system import require


def build(tree):
    copy_inputs(tree)
    # Exercise exact boundaries in an isolated first Pulse session. The
    # regular init then resets all samples before the real memory/I/O test.
    init = '    pulse::init();'
    replace_once(tree / 'kernel.rs', init, init + '\n    pulse_cpu::check_policy();\n' + init)
    with (tree / 'pulse_cpu.rs').open('a') as f:
        f.write(r'''
pub fn check_policy() {
    use crate::{ensure, pulse, pulse_io as io, pulse_opt as opt, pulse_resources as res};
    fn window(busy: u64, channel: u64, amount: u64, cpu: u64, used: u64) {
        let previous = res::enter(10);
        res::completed(channel, amount);
        res::leave(previous);
        res::sample(hz(), 16384);
        charge(0, 10, cpu);
        add(CPU, 1000 - busy);
        sample(unsafe { read(START) } + 1000, used);
        opt::sample(16384);
    }
    pulse::created(10, 1590, 1);
    clear(10, 1000);
    let mut i = 0u64;
    while i < 3 {
        // Sustained traffic without contention is harmless.
        window(649, io::RX, 8 << 20, 0, 0);
        i = i + 1;
    }
    ensure(opt::mode() == 1, 0xdec);
    window(650, io::TX, 8 << 20, 0, 0);
    window(650, io::TX, 8 << 20, 0, 0);
    window(650, io::READ, 32 << 20, 0, 0);
    window(650, io::WRITE, 32 << 20, 0, 0);
    ensure(opt::mode() == 1, 0xded);
    window(650, io::READ, 32 << 20, 0, 0);
    ensure(opt::mode() == 2 && opt::reason() == 4 && opt::target() == 10, 0xdee);
    window(450, io::WRITE, 16 << 20, 0, 0);
    ensure(opt::reason() == 4 && opt::target() == 10, 0xdef);
    window(650, io::RX, 8 << 20, 0, 0);
    ensure(opt::reason() == 3 && opt::target() == 10, 0xdf0);
    pulse::released(10);
    pulse::created(10, 1590, 1);
    ensure(opt::target() == 0, 0xdf1);
    window(850, io::RX, 0, 850, 0);
    ensure(opt::reason() == 1 && opt::target() == 10, 0xdf2);
    window(850, io::RX, 0, 850, 900000);
    // A full browser is above 4 MiB. A smaller replacement just below
    // the same threshold must not inherit that attribution.
    ensure(opt::reason() == 2 && opt::target() == 10, 0xdf6);
    pulse::released(10);
    pulse::created(10, 1023, 1);
    window(850, io::RX, 0, 850, 900000);
    ensure(opt::reason() == 2 && opt::target() == 0, 0xdf3);
    window(0, io::RX, 0, 0, 800000);
    i = 0;
    while i < 3 {
        window(0, io::RX, 0, 0, 799999);
        i = i + 1;
    }
    ensure(opt::mode() == 2, 0xdf4);
    window(0, io::RX, 0, 0, 799999);
    ensure(opt::mode() == 1 && opt::actions() == 0, 0xdf5);
}
''')
    # Only this disposable kernel has two extra console commands. Borrow
    # actual frames from the allocator and return the exact list later.
    # Do not fake the measurements, timers, policy, or disk operations.
    marker = '    let args = parse(buf, n);'
    replace_once(tree / 'agent/pulse.rs', marker, marker + r'''
    let loan = crate::pulse::BASE + 9 * 4096 + 512;
    if word!(args, b"borrow\0") {
        crate::ensure(unsafe { crate::memory::read(loan) } == 0 && frames.free > 3584, 0xdea);
        let count = frames.free - 3584;
        let head = frames.lend(count);
        unsafe {
            crate::memory::write(loan, head);
            crate::memory::write(loan + 8, count);
        }
        say!(b"LOAN READY\r\n\0");
        return true;
    }
    if word!(args, b"reclaim\0") {
        let head = unsafe { crate::memory::read(loan) };
        let count = unsafe { crate::memory::read(loan + 8) };
        crate::ensure(head != 0 && count != 0, 0xdeb);
        frames.reclaim(head, count);
        crate::vault::clear(loan, 16);
        say!(b"LOAN RETURNED\r\n\0");
        return true;
    }
''')
    subprocess.run(['sh', 'build.sh'], cwd=tree, check=True, stdout=subprocess.DEVNULL, timeout=180)
    return tree / 'build/kernel.elf'


def policy(u, command='pulse optimize'):
    reply = ask(u, command)
    result = re.search(r'optimize=(\w+) reason=(\w+) target=(\d+) actions=(\d+)', reply)
    require(result, reply)
    return result[1], result[2], int(result[3]), int(result[4])


def wait_policy(u, state):
    deadline = time.monotonic() + 18
    while time.monotonic() < deadline:
        reading = policy(u)
        if reading[0] == state:
            return reading
        time.sleep(.15)
    raise RuntimeError(f'No transition to {state}, last status {reading}')


def disk_io(u):
    devices = parse(ask(u, 'pulse io').removesuffix(PROMPT.decode()).splitlines(), 0, 1)
    ledger = records(ask(u, 'pulse ledger').removesuffix(PROMPT.decode()).splitlines())
    # No app issued I/O. Background work must stay in the system row
    # even when a transfer completes during an interactive request.
    require(ledger[0].totals[2:] == (devices['read'].total, devices['write'].total), ledger)
    return devices['read'][:2] + devices['write'][:2]


def compact(u, epoch):
    before = disk_io(u)
    ask(u, 'db compact async', 'Done.')
    wait_swap(u, epoch, timeout=20)
    stats(u, 320, epoch, 320)
    ask(u, 'db get item.320', 'item.320 = marker320')
    return tuple(b - a for a, b in zip(before, disk_io(u)))


def run(tmp, password):
    kernel = build(tmp / 'source')
    disk = tmp / 'test.img'
    with guest(disk, password, kernel) as u:
        require(policy(u) == ('balanced', 'none', 0, 0), 'Unexpected initial policy')
        fill(u, 0, 320, 'item')
        normal = compact(u, 1)
        require(normal[0] > 0 and normal[2] > 0, 'No actual disk traffic')
        require(policy(u)[3] == 0, 'Background traffic throttled itself')
        ask(u, 'pulse borrow', 'LOAN READY')
        require(policy(u)[0] == 'balanced', 'One short event activated pressure handling')
        require(wait_policy(u, 'pressure') == ('pressure', 'ram', 0, 0), 'Wrong pressure source')
        paced = compact(u, 2)
        # 320 live records fit in 3 normal or 10 shorter transfers in
        # each direction. The same bytes must still be written and verified.
        require(paced[::2] == normal[::2] and
                paced[1::2] == tuple(n + 7 for n in normal[1::2]), (normal, paced))
        actions = policy(u)[3]
        require(actions == 18, 'Expected nine shortened slices per direction')
        # Manual override must restore the ordinary transfer budget
        # immediately, even while the frame loan remains outstanding.
        require(policy(u, 'pulse optimize off') == ('off', 'none', 0, actions), 'Disable failed')
        require(compact(u, 3) == normal, 'Disabled governor still affected I/O')
        require(policy(u, 'pulse optimize on') == ('balanced', 'none', 0, actions), 'Enable failed')
        require(wait_policy(u, 'pressure')[1] == 'ram', 'Pressure not detected again')
        ask(u, 'pulse reclaim', 'LOAN RETURNED')
        require(policy(u)[0] == 'pressure', 'Recovery lacked hysteresis')
        require(wait_policy(u, 'balanced') == ('balanced', 'none', 0, actions), 'Failed to recover')
        require(compact(u, 4) == normal, 'Transfer sizes did not return to normal')
    with guest(disk, password, kernel) as u:
        stats(u, 320, 4, 320)
        ask(u, 'db get item.1', 'item.1 = marker1')
        require(policy(u)[3] == 0, 'Telemetry survived a reboot')
    print(f'PULSE OPT PASS | CPU, net, disk, RAM, normal={normal} paced={paced} actions={actions} recovery and replay')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-opt-') as name:
        secret = secrets.token_hex(18)
        run(Path(name), lambda _: secret)
