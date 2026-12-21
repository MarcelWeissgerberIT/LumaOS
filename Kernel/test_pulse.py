"""Exercise Pulse using real EL0 programs, local AI and an offline ARM64 desktop."""
from pathlib import Path
import re
import secrets
import tempfile
import time

import boot
import desktop
from guest import Guest
import launch
import test_apps
from test_fly import PROMPT, ask, guest
from test_system import require
from test_vault import digest


def console(disk, password):
    with guest(disk, password) as u:
        ask(u, 'pulse processes', 'No matching process')
        ask(u, 'pulse memory', 'resident=0 private_KiB=0', 'pool_KiB=129024')
        ask(u, 'pulse ai', 'runs=0', 'total=0')
        ask(u, 'status', '4 CPUs')
        ask(u, 'pulse process 9', '#9 Planner', 'starts=1', 'KiB=0', 'alloc_KiB=112')
        ask(u, 'ask Kernel')
        report = ask(u, 'fly pulse ai', 'LumaLM', 'runs=1', 'errors=0', 'tokens=9 total=9')
        require('Kernel' not in report and re.search(r'us=[1-9]\d* tok/s=[1-9]', report), report)
        require(ask(u, 'pulse ai') == report, 'Reading counters triggered new inference')
        ask(u, 'pulse process 6', '#6 LumaLM', 'Ended', 'calls=1', 'KiB=0')
        ask(u, 'pulse processes', '#6 LumaLM', '#9 Planner', 'calls=2')
        ask(u, 'pulse process 14', 'No matching process')
        ask(u, 'pulse watch off extra', 'pulse watch [on / off / ack]')
        ask(u, 'pulse watch', 'Monitoring on.')
        ask(u, 'fly remember command pulse watch off', 'Remembered')
        ask(u, 'fly memory command', 'pulse watch off')
        ask(u, 'pulse watch', 'Monitoring on.')
        ask(u, 'LumaFLY pulse watch off', 'Monitoring off')
        ask(u, 'pulse watch on', 'Monitoring on.')
        ask(u, 'fly in 5s PrivateReminder', 'Scheduled')
        u.send(b'pulse live\r')
        live = u.until(b'q / Esc  #7', 25)
        require(live.count(b'Luma Pulse') == 7 and live.count(b'#9 Planner') == 7, repr(live))
        require(b'LumaFLY due=1  LumaDB phase=' in live and b'PrivateReminder' not in live, repr(live))
        u.send(b'q')
        u.until(PROMPT)
        ask(u, 'pulse watch', 'Monitoring on.')
        for code in ('de', 'fr', 'it', 'fi', 'zh', 'en'):
            ask(u, 'lang ' + code)
            ask(u, 'pulse help', 'pulse live', 'Ctrl+P')
    print('PULSE CONSOLE PASS | roles, planner lifetime, LumaLM, live refresh, literal facts, locales')


def watcher(tmp, disk, password):
    test_apps.build(tmp)
    for path in (test_apps.SAMPLES / 'summe', tmp / 'probe'):
        opts = launch.options(True).parse_args(['--language', 'en', '--install-app', str(path)])
        launch.start(opts, disk, password)
    before = digest(disk)
    with launch.volume(disk, password) as (actual, key, _, _):
        args = boot.machine(tmp=tmp) + ['-display', 'none'] + launch.drive(actual)
        require('-netdev' not in args, 'Expected offline guest')
        with launch.running(args, tmp, key) as u:
            u.until(b'READY h help')

            def apps(commands):
                u.send(b'A')
                u.until(b'Apps > ')
                for command, expected in commands:
                    u.send(command + b'\r')
                    response = u.until(b'Apps > ', 15)
                    require(expected in response, repr(response))
                u.send(b'exit\ro')
                u.until(PROMPT)

            def back():
                u.send(b'exit\ri')
                u.until(b'FREE FRAMES=0x7dfc', 10)

            # Exit 3 from ordinary checked arithmetic, with no fabricated alerts.
            bad = (b'summe 18446744073709551615 1', b'Exit 0x3')
            good = (b'summe 17 25', b'42\r\nOK')
            apps([bad, bad])
            ask(u, 'pulse watch', 'No alerts.')
            back()
            apps([bad])
            u.until(b'LumaFLY detected an issue', 8)
            u.until(PROMPT)
            report = ask(u, 'fly pulse watch', '#11 Linux', 'Repeated errors')
            require('184467' not in report and 'summe' not in report, 'Command data exposed')
            ask(u, 'pulse process 11', 'calls=3', 'starts=3', 'errors=3', 'Repeated errors')
            ask(u, 'pulse watch ack', 'No alerts.')
            back()
            apps([bad])
            ask(u, 'pulse watch', 'No alerts.')
            back()
            apps([good, bad, bad, bad])
            ask(u, 'pulse watch', 'Repeated errors')
            ask(u, 'pulse watch off', 'Monitoring off')
            back()
            apps([bad, bad, bad])
            ask(u, 'pulse watch', 'Monitoring off')
            ask(u, 'pulse watch on', 'No alerts.')
            back()
            apps([(b'probe t', b'Time limit')])
            ask(u, 'pulse watch', 'Time limit')
            back()
            apps([(b'probe f', b'Program exception')])
            ask(u, 'pulse watch', 'Crashed')
            ask(u, 'pulse watch ack', 'No alerts.')
            back()
    require(digest(disk) == before, 'Watching ephemeral programs wrote to disk')
    with guest(disk, password) as u:
        ask(u, 'pulse watch', 'No alerts.')
        ask(u, 'pulse process 11', 'No matching process')
    print('PULSE WATCH PASS | failure streak, ack, recovery, off/on, timeout, fault, no disk writes')


def wait_frame(vm, predicate):
    until = time.monotonic() + 8
    while time.monotonic() < until:
        image = desktop.capture(vm)
        if predicate(image):
            return image
        time.sleep(.05)
    raise RuntimeError('Pulse was not redrawn as expected')


def gui(tmp, disk, password):
    with launch.volume(disk, password) as (actual, key, _, _):
        ctrl = tmp / 'pulse-control.raw'
        ctrl.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp, language='de') + launch.graphics(tmp)
                + launch.drive(actual) + boot.blob(0xc300c008, ctrl))
        require('-netdev' not in args, 'Expected offline desktop')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            vm.type('Was ist ein Kernel?')
            desktop.expect_event(vm, lambda: vm.key('ret'), 'WM TEXT bytes=')
            desktop.expect_event(vm, lambda: vm.key('p', 'ctrl'), 'WM PULSE')

            def cards(rgb, x=575, y=133, w=584):
                area = desktop.crop(rgb, x+24, y+118, w-48, 54)
                return (area.count(bytes.fromhex('e7f0ff')) > 9000
                        and area.count(bytes.fromhex('e1f6ed')) > 9000)

            def calls(rgb):
                return desktop.crop(rgb, 886, 371, 52, 23)

            first = wait_frame(vm, cards)
            # No input between these frames. System's own invocation
            # counter changes on the automatic redraw.
            second = wait_frame(vm, lambda f: cards(f) and calls(f) != calls(first))
            vm.key('down')
            labels = desktop.crop(second, 605, 341, 144, 130)
            wait_frame(vm, lambda f: cards(f) and desktop.crop(f, 605, 341, 144, 130) != labels)
            vm.key('up')
            vm.key('f11')
            wait_frame(vm, lambda f: cards(f, 70, 68, 1220))
            vm.key('f11')
            vm.key('left')
            wait_frame(vm, lambda f: not cards(f))
            vm.key('right')
            wait_frame(vm, cards)
            vm.key('esc')
            vm.key('f5')
            vm.click(210, 609)
            vm.type('pulse')
            desktop.expect_event(vm, lambda: vm.key('ret'), 'WM PULSE')
            wait_frame(vm, cards)
            require(not any(t in vm.log() for t in ('APP STOP', 'WM DENIED', 'Was ist ein Kernel')),
                    'Desktop error or prompt in log')
    print('PULSE DESKTOP PASS | Ctrl+P, timed refresh, paging, maximize, tabs and Luma command')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-pulse-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)

        def password(_):
            return secret

        console(tmp/'console.img', password)
        watcher(tmp, tmp/'watch.img', password)
        gui(tmp, tmp/'watch.img', password)
