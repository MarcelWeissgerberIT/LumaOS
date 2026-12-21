"""Exercise both languages in the same ARM64 guest and after a cold restart."""
import contextlib
import io
from pathlib import Path
import secrets
import tempfile
import time
from unittest.mock import patch

import boot
import desktop
from guest import Guest
import launch
from locales import selection


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def terminal(disk, password):
    def answer(uart, query, expected):
        uart.send(query.encode('ascii') + b'\r')
        reply = uart.updates.filter(uart.until(b'Luma > ', 15))
        require(expected.encode('ascii') in reply, f'{query!r} returned {reply!r}')
        require(b'\x1e' not in reply, 'Internal event leaked to the terminal')

    def first(uart, tty):
        require(tty and b'| help |' in uart.until(b'Luma > '), 'English default')
        answer(uart, 'What is a kernel?', 'The kernel manages memory')
        answer(uart, 'create a project Aurora', 'Project is active.')
        answer(uart, 'What about questions?', 'Open questions')
        answer(uart, 'lang xx', 'Type lang followed by')
        require(selection.saved(disk) is None, 'Invalid preference committed')
        answer(uart, 'lang de', 'Deutsch ist jetzt aktiv.')
        answer(uart, 'zeige das Projekt', 'Aurora')
        answer(uart, 'Was ist ein Kernel?', 'Der Kernel verwaltet Speicher')
        answer(uart, 'lies Aurora/Plan.md', 'Open questions')

    def second(uart, tty):
        require(tty and b'| hilfe |' in uart.until(b'Luma > '), 'German after restart')
        answer(uart, 'arbeite mit Aurora', 'Aktives Projekt')
        answer(uart, 'lang en', 'Language set to English.')
        answer(uart, 'show the project', 'Aurora')
        answer(uart, 'read file Plan.md', 'Open questions')
        answer(uart, 'What is a kernel?', 'The kernel manages memory')

    for dialog, lang in ((first, 'de'), (second, 'en')):
        with patch.object(launch, 'relay', side_effect=dialog) as relay, contextlib.redirect_stdout(io.StringIO()):
            launch.start(launch.options(True).parse_args([]), disk, password)
            relay.assert_called_once()
        require(selection.saved(disk) == lang, 'Missing or incorrect preference')
    print('LANGUAGE TERMINAL PASS | two local models, live project, unchanged file, restart')


def graphical(tmp, disk, password):
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp) + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            def event(action, marker):
                desktop.expect_event(vm, action, marker)

            def heading():
                return desktop.crop(desktop.capture(vm), 166, 211, 170, 28)

            event(lambda: vm.key('f3'), 'WM OPEN id=0x2')
            vm.click(862, 225)  # Third System tab, across localized tab widths.
            time.sleep(.25)
            english = heading()
            event(lambda: vm.click(702, 422), 'WM LANGUAGE id=0x1')
            deadline = time.monotonic() + 4
            while heading() == english:
                require(time.monotonic() < deadline, 'Background window did not switch')
                time.sleep(.04)
            event(lambda: vm.key('e'), 'WM LANGUAGE id=0x0')
            require(desktop.wait_crop(vm, 166, 211, english), 'Original heading not restored')
            event(lambda: vm.key('esc'), 'WM CLOSE id=0x2')
            event(lambda: vm.key('spc', 'ctrl'), 'WM SEARCH')
            vm.type('File')
            event(lambda: vm.key('ret'), 'WM OPEN id=0x4')
            event(lambda: vm.key('esc'), 'WM CLOSE id=0x4')
            vm.click(428, 481)
            vm.type('Sol')
            event(lambda: vm.key('ret'), 'WM OPEN id=0x4')
            log = vm.log()
            require('APP STOP' not in log and 'WM AGENT op=0x20' in log, 'English quick action failed')
    print('LANGUAGE DESKTOP PASS | click, keyboard, redraw, English search and quick project')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-lang-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        disk = tmp / 'sample.img'
        terminal(disk, lambda _: secret)
        graphical(tmp, disk, lambda _: secret)
