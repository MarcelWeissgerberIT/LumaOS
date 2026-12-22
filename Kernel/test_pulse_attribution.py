"""Reconcile per-instance resource accounting against offline ARM64 transfers."""
from pathlib import Path
import re
import secrets
import socket
import tempfile
import threading
import time
from typing import NamedTuple

import test_network as net
import test_pulse_io as io
from test_db_growth import guest as expanded_guest, wait_swap
from test_fly import PROMPT, ask
from test_system import require


ROW = re.compile(r'role=(\d+) serial=(\d+) ram_KiB=(\d+) peak_KiB=(\d+) '
                 r'rx=(\d+) tx=(\d+) read=(\d+) write=(\d+)(?: .*)?')
SPEED = re.compile(r'rx_Bps=(\d+) tx_Bps=(\d+) read_Bps=(\d+) write_Bps=(\d+)')
ZERO = (0, 0, 0, 0)


class Record(NamedTuple):
    serial: int
    ram: int
    peak: int
    totals: tuple
    rates: tuple


def records(lines):
    rows = {}
    for i, line in enumerate(lines):
        if line.startswith('role='):
            row = ROW.fullmatch(line)
            rates = SPEED.fullmatch(lines[i + 1]) if i + 1 < len(lines) else None
            require(row and rates, lines)
            role, serial, ram, peak, *totals = map(int, row.groups())
            require(role not in rows and 0 <= role <= 13 and ram <= peak, lines)
            rows[role] = Record(serial, ram, peak, tuple(totals), tuple(map(int, rates.groups())))
    require(rows, lines)
    return rows


def reconcile(ledger, devices):
    amounts = tuple(sum(row.totals[k] for row in ledger.values()) for k in range(4))
    require(amounts == tuple(devices[k].total for k in ('rx', 'tx', 'read', 'write')),
            (ledger, devices))


def speeds(uart, latest):
    # One owner and no additional traffic. Compare both reports with the
    # device in the same sampling interval, then wait for idle decay.
    deadline = time.monotonic() + 10
    seen = False
    while True:
        before = io.report(uart, 1, 0)
        current = records(io.command(uart, b'pulse resources'))
        ledger = records(io.command(uart, b'pulse ledger'))
        after = io.report(uart, 1, 0)
        if before == after:
            expected = tuple(after[k].rate for k in ('rx', 'tx', 'read', 'write'))
            require(ledger[10].rates == expected, (ledger, after))
            require(current[10].rates == (expected if latest else ZERO), (current, after))
            require(current[0].rates == ledger[0].rates == ZERO, (current, ledger))
            if min(expected[:2]) > 0:
                seen = True
            if seen and expected == ZERO:
                return
        require(time.monotonic() < deadline, (current, ledger, after))
        time.sleep(.1)


def browser():
    server, nic = socket.socketpair()
    with server, nic:
        tap = io.Tap(server)
        peer = net.Peer(tap)
        thread = threading.Thread(target=peer.serve, daemon=True)
        thread.start()
        try:
            with net.guest(f'socket,id=web,fd={nic.fileno()}', nic) as uart:
                def check(last, previous):
                    current = records(io.command(uart, b'pulse resources'))
                    detail = records(io.command(uart, b'pulse process 10'))[10]
                    ledger = records(io.command(uart, b'pulse ledger'))
                    reconcile(ledger, io.report(uart, 1, 0))
                    total = (sum(tap.rx), sum(tap.tx), 0, 0)
                    delta = tuple(n - old for n, old in zip(total, previous))
                    web = current[10]
                    # Zunder owns 1568 application pages, 16 stack pages and
                    # seven pages of context and page tables until exit.
                    require(web.serial > last and web.ram == 0 and web.peak == 1591 * 4, web)
                    require(web.totals == delta and detail[:4] == web[:4], (detail, web, delta))
                    require(ledger[10].totals == total and ledger[10].peak == web.peak, ledger)
                    require(current[0].serial == 0 and current[0].ram > 0
                            and current[0].totals == ZERO, current)
                    return web, total

                net.fetch(uart, 'http://test.invalid/page', 200, len(net.HTML))
                first, one = check(0, ZERO)
                require(min(one[:2]) > 0, first)
                speeds(uart, latest=True)
                net.fetch(uart, 'http://203.0.113.8:8080/', 4)
                second, two = check(first.serial, one)
                require(min(second.totals[:2]) > 0, second)
                # Rejected before any I/O. Neither the previous instance's
                # totals nor a sample of its traffic can appear here.
                net.fetch(uart, 'http://10.0.2.2:65536/', 2)
                third, _ = check(second.serial, two)
                require(third.totals == third.rates == ZERO, third)
                speeds(uart, latest=False)
                require(records(io.command(uart, b'pulse resources'))[10] == third, third)
        finally:
            nic.close()
            thread.join(timeout=3)
            if peer.error:
                raise peer.error
    print('PULSE WEB PASS | exact frames, session vs. serial, release, peak, no stale rates')


def disk(path):
    secret = secrets.token_hex(18)
    with expanded_guest(path, lambda _: secret) as uart:
        def read(cmd):
            return ask(uart, cmd).removesuffix(PROMPT.decode()).splitlines()

        def counters():
            ledger = records(read('pulse ledger'))
            reconcile(ledger, io.parse(read('pulse io'), 0, 1))
            system = records(read('pulse resources'))[0]
            require(system.totals == ledger[0].totals and system.totals[:2] == (0, 0), ledger)
            require(all(row.totals == ZERO for role, row in ledger.items() if role), ledger)
            return system.totals[2:]

        boot = counters()
        require(min(boot) > 0, boot)
        ask(uart, 'db put key1 abc', 'Saved #1')
        ask(uart, 'db put key2 def', 'Saved #2')
        before = counters()
        require(before[1] > boot[1], (boot, before))
        ask(uart, 'db compact async', 'Done.')
        wait_swap(uart, 1, timeout=15)
        after = counters()
        require((after[0] - before[0], after[1] - before[1]) == (14 * 512, 5 * 512),
                (before, after))
    print('PULSE SYSTEM PASS | boot, encrypted LumaDB, asynchronous compaction, exact ledger')


if __name__ == '__main__':
    browser()
    with tempfile.TemporaryDirectory(prefix='luma-pulse-owners-') as name:
        disk(Path(name) / 'private.img')
