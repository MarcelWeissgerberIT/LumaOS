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
        ask(u, 'pulse cpu', 'CPU0=', 'CPU3=', 'window_us=', 'restarts=0 blocked=0')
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
        loads = re.findall(rb'CPU0=(\d+\.\d)% CPU1=0.0% CPU2=0.0% CPU3=0.0%\r\nwindow_us=(\d+)', live)
        require(len(loads) >= 5 and all(0 <= float(p) <= 100 and int(w) >= 1000000 for p, w in loads),
                f'Invalid idle samples {loads!r}')
        require(b'KiB=0 CPU=0.0%' in live, 'Completed process still consuming CPU')
        for key in (b'samples=', b'CPU [', b'RAM [', b'AI  ['):
            require(live.count(key) == 7, f'Missing live history {key!r}')
        u.send(b'q')
        u.until(PROMPT)
        history = ask(u, 'pulse history', 'CPU [', 'RAM [', 'AI  [', 'max=')
        count = int(re.search(r'samples=(\d+)', history)[1])
        series = re.findall(r'\[([ .:\-=+*#%@]+)\]', history)
        require(5 <= count <= 60 and len(series) == 5 and
                all(len(s) == count for s in series) and all('@' in s for s in series[:3]), history)
        ask(u, 'pulse watch', 'Monitoring on.')
        for code in ('de', 'fr', 'it', 'fi', 'zh', 'en'):
            ask(u, 'lang ' + code)
            ask(u, 'pulse help', 'pulse live', 'history', 'pulse run APP', 'Ctrl+P')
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
            ask(u, 'pulse memory', 'external=0')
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
            ask(u, 'pulse memory', 'external=0')
            ask(u, 'pulse watch', 'Time limit')
            report = ask(u, 'pulse process 11', 'restarts=0')
            match = re.search(r'core_us=(\d+)/0/0/0', report)
            load = re.search(r'CPU=(\d+\.\d)%', report)
            require(match and int(match[1]) >= 950000 and load and 0 < float(load[1]) <= 100, report)
            cpu = ask(u, 'pulse cpu', 'CPU1=0.0% CPU2=0.0% CPU3=0.0%', 'restarts=0 blocked=0')
            require(float(re.search(r'CPU0=(\d+\.\d)%', cpu)[1]) >= float(load[1]), cpu)
            back()
            apps([(b'probe f', b'Program exception')])
            ask(u, 'pulse watch', 'Crashed')
            ask(u, 'pulse watch ack', 'No alerts.')
            back()
    require(digest(disk) == before, 'Watching ephemeral programs wrote to disk')
    with guest(disk, password) as u:
        ask(u, 'pulse watch', 'No alerts.')
        ask(u, 'pulse process 11', 'No matching process')
        ask(u, 'pulse run missing', 'App not installed')
        ask(u, 'pulse process 11', 'No matching process')
        ask(u, 'pulse run summe 17 25', '42', 'OK')
        u.send(b'pulse run probe t\r')
        u.until(b'Ctrl+R', 10)
        u.send(b'\x12')
        u.until(b'Press R within', 10)
        u.send(b'r')
        u.until(b'Ctrl+R', 10)
        u.send(b'\x18')
        require(b'Stopped.' in u.until(PROMPT, 10), 'Manual stop failed')
        ask(u, 'pulse process 11', 'calls=3', 'starts=3', 'errors=0', 'KiB=0', 'restarts=1')
        u.send(b'pulse run probe t\r')
        u.until(b'Ctrl+R', 10)
        u.send(b'\x12')
        u.until(b'Press R within', 10)
        u.send(b'c')
        u.until(PROMPT, 10)
        ask(u, 'pulse process 11', 'starts=4', 'errors=0', 'restarts=1')
        ask(u, 'pulse watch', 'No alerts.')
        ask(u, 'pulse run probe t', 'Time limit reached')
        ask(u, 'pulse process 11', 'starts=5', 'errors=1', 'restarts=1')
        ask(u, 'pulse watch', 'Time limit')
    require(digest(disk) == before, 'Manual process controls wrote to disk')
    with guest(disk, password) as u:
        ask(u, 'fly remember command pulse run probe t', 'Remembered')
        ask(u, 'fly memory command', 'pulse run probe t')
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

            def cards(rgb, x=200, y=72, w=960):
                area = desktop.crop(rgb, x+24, y+118, w-48, 54)
                return (area.count(bytes.fromhex('e7f0ff')) > 9000
                        and area.count(bytes.fromhex('e1f6ed')) > 9000
                        and desktop.crop(rgb, x+w-40, y+130, 5, 5) == bytes.fromhex('e1f6ed')*25)

            def calls(rgb):
                return desktop.crop(rgb, 869, 424, 52, 22)

            def plots(rgb):
                return [desktop.crop(rgb, 236 + 308 * i, 229, 272, 85) for i in range(3)]

            def history(rgb):
                return all(plot.count(bytes.fromhex(c)) > 130 for plot, c in
                           zip(plots(rgb), ('008778', '4863cf', '904bb8')))

            # At least two real intervals. All three paths must be drawn.
            graph = wait_frame(vm, history)
            wait_frame(vm, lambda f: history(f) and plots(f) != plots(graph))
            vm.click(380, 349)
            first = wait_frame(vm, cards)
            # No input between these frames. System's own invocation
            # counter changes on the automatic redraw.
            second = wait_frame(vm, lambda f: cards(f) and calls(f) != calls(first))
            for core in range(4):
                stripe = desktop.crop(second, 236 + 228 * core, 309, 204, 6)
                require(sum(stripe.count(bytes.fromhex(c)) for c in ('d5e4e9', '008778', 'ce681b')) > 1100,
                        f'Missing core meter {core}')
            vm.key('f11')
            wait_frame(vm, lambda f: cards(f, 70, 68, 1220))
            vm.key('f11')
            wait_frame(vm, cards)
            vm.key('h')
            wait_frame(vm, history)
            vm.key('d')
            wait_frame(vm, cards)
            desktop.expect_event(vm, lambda: vm.drag(1150, 660, 774, 463), 'WM RESIZE w=0x248 h=0x193')
            def compact(f):
                return cards(f, 200, 72, 584) and not cards(f)
            small = wait_frame(vm, compact)
            vm.key('down')
            labels = desktop.crop(small, 230, 380, 141, 33)
            wait_frame(vm, lambda f: compact(f) and desktop.crop(f, 230, 380, 141, 33) != labels)
            vm.key('up')
            vm.key('left')
            wait_frame(vm, lambda f: not compact(f))
            vm.key('right')
            wait_frame(vm, compact)
            vm.key('esc')
            vm.key('f5')
            vm.click(210, 609)
            vm.type('pulse')
            desktop.expect_event(vm, lambda: vm.key('ret'), 'WM PULSE')
            wait_frame(vm, compact)
            vm.key('f6')
            vm.wait('WM SPACE id=0x2')
            vm._move(560, 35)
            def preview(frame):
                screen = desktop.crop(frame, 434, 70, 272, 153)
                return screen.count(bytes.fromhex('d8e8ed')) > 4200
            wait_frame(vm, preview)
            vm._move(1010, 360)
            wait_frame(vm, lambda f: not preview(f))
            require(not any(t in vm.log() for t in ('APP STOP', 'WM DENIED', 'Was ist ein Kernel')),
                    'Desktop error or prompt in log')
    print('PULSE DESKTOP PASS | 3 live plots, four meters, timed refresh, paging, resize, tabs, command, workspace preview')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-pulse-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)

        def password(_):
            return secret

        console(tmp/'console.img', password)
        watcher(tmp, tmp/'watch.img', password)
        gui(tmp, tmp/'watch.img', password)
