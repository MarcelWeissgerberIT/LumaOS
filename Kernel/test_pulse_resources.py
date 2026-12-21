"""Per-process RAM, supervised snapshots, release and disk accounting on ARM64."""
from pathlib import Path
import re
import secrets
import tempfile

import launch
import test_apps
from test_fly import PROMPT, ask, guest
from test_pulse_attribution import records, reconcile
from test_pulse_io import parse
from test_system import require
from test_vault import digest


def rows(u, cmd='pulse resources'):
    reply = ask(u, cmd)
    return records(reply.splitlines())


def check(u):
    totals = rows(u, 'pulse ledger')
    devices = parse(ask(u, 'pulse io').removesuffix(PROMPT.decode()).splitlines(), 0, 1)
    reconcile(totals, devices)
    memory = ask(u, 'pulse memory', 'external=0')
    used = int(re.search(r'RAM_KiB=(\d+)', memory)[1])
    require(sum(record.ram for record in totals.values()) == used, (totals, memory))
    return totals


def run(tmp):
    test_apps.build(tmp)
    disk = tmp / 'test.img'
    secret = secrets.token_hex(18)
    password = lambda _: secret
    opts = launch.options(True).parse_args(['--language', 'en', '--install-app', str(tmp / 'probe')])
    launch.start(opts, disk, password)
    before = digest(disk)
    with guest(disk, password) as u:
        require(set(check(u)) == {0}, 'Unexpected startup process')
        ask(u, 'pulse run missing', 'App not installed')
        require(11 not in rows(u), 'Phantom launch')
        ask(u, 'pulse run probe h', 'OK')
        first = rows(u, 'pulse process 11')[11]
        require(rows(u, f'pulse process #{first.serial}')[11][:4] == first[:4], first)
        require(first.ram == 0 and first.peak > 2048 and first.totals[2] > 0, first)
        require(first.totals[:2] == (0, 0) and first.totals[3] == 0, first)
        require(first[:4] == check(u)[11][:4], 'First launch misattributed')

        # The same executable spins without a home file. Ctrl+P captures
        # memory before the terminal requests a graceful manual stop.
        u.send(b'pulse run probe t\r')
        u.until(b'Ctrl+P', 10)
        u.send(b'\x10')
        text = u.until(b'write_Bps=', 10) + u.until(b'\r\n', 10)
        live = records(text.decode().splitlines())[11]
        require(live.serial > first.serial and live.ram == live.peak == first.peak - 4, (live, first))
        require(first.totals == live.totals, 'Package transfer counts changed')
        u.send(b'\x18')
        require(b'Stopped.' in u.until(PROMPT, 10), 'Manual stop failed')
        ended = rows(u)[11]
        ask(u, f'pulse process #{first.serial}', 'No matching process')
        require(rows(u, f'pulse process #{live.serial}')[11][:4] == ended[:4], ended)
        require(ended.serial == live.serial and ended.ram == 0 and ended.peak == live.peak, ended)
        ledger = check(u)[11]
        require(ledger.peak == first.peak and ledger.totals[2] == 2 * first.totals[2], ledger)

        # A trap cannot leave live pages in the next incarnation.
        ask(u, 'pulse run probe f')
        crashed = rows(u, 'pulse process 11')[11]
        require(crashed.serial > ended.serial and crashed.ram == 0, crashed)
        require(check(u)[11].totals[2] == 3 * first.totals[2], crashed)
        ask(u, 'pulse watch ack')
        ask(u, 'ask Kernel')
        table = rows(u, 'fly pulse resources')
        require(all(table[i].peak > 0 and table[i].ram == 0 for i in (6, 9)), table)
        check(u)
        u.send(b'pulse resources live\r')
        u.until(b'scope=instance', 10)
        u.until(b'role=11 serial=', 10)
        u.until(b'q / Esc  #2', 10)
        u.send(b'q')
        u.until(PROMPT)
        ask(u, 'pulse optimize off', 'optimize=off')
        ask(u, 'pulse optimize on extra', 'pulse resources')
        ask(u, 'fly pulse optimize', 'optimize=off')
        ask(u, 'lumafly pulse optimize on', 'optimize=balanced')
    require(before == digest(disk), 'Resource monitoring wrote to disk')
    with guest(disk, password) as u:
        require(set(check(u)) == {0}, 'Accounting survived reboot')
        ask(u, 'pulse optimize', 'optimize=balanced', 'actions=0')
    print(f'PULSE PROCESS PASS | live={live.ram} KiB, home peak={first.peak} KiB, '
          f'package={first.totals[2]} B, serials, trap, release, ledger, restart')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-pulse-ram-') as name:
        run(Path(name))
