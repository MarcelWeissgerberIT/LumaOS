"""Switch the bundled languages on an offline ARM64 guest and reopen the same project."""
import contextlib
import io
from pathlib import Path
import secrets
import sys
import tempfile
import time
from unittest.mock import patch

import boot
import desktop
from guest import Guest
import launch
from locales import compile as texts, selection
from test_system import require

# Create, inspect, search and read a real project in each command vocabulary.
CASES = (
    ('zh', 'create a project Han', 'show the project', 'search for questions', 'read result 1',
     '待解决的问题'),
    ('fr', 'creer un projet Aube', 'afficher le projet', 'chercher questions', 'lire le resultat 1',
     'Questions ouvertes'),
    ('it', 'crea un progetto Alba', 'mostra il progetto', 'cerca domande', 'leggi risultato 1',
     'Domande aperte'),
    ('fi', 'luo projekti Aamu', 'nayta projekti', 'etsi kysymykset', 'lue tulos 1',
     'Avoimet kysymykset'),
)


def terminal(disk, password):
    catalogs = texts.translations(texts.ROOT, 'agent')

    def session(uart, tty):
        require(tty, 'Expected a terminal')
        uart.until(b'Luma > ')

        def ask(command, *expected):
            uart.send(command.encode('ascii') + b'\r')
            raw = uart.updates.filter(uart.until(b'Luma > ', 15))
            answer = raw.decode('utf-8').partition('\r\n')[2]
            for phrase in expected:
                require(phrase in answer, f'{command!r} missing {phrase!r} in {answer!r}')

        last = None
        for code, create, show, search, read, heading in CASES:
            def message(key):
                return catalogs[code][key].decode().strip()

            ask('lang ' + code, message('LANGUAGE_CHANGED'))
            require(selection.saved(disk) == code, 'Preference was not persisted')
            if last:
                ask(show, message('ACTIVE_PROJECT'), last)
            last = create.split()[-1]
            ask(create, message('PROJECT_CREATED'), last + '/Plan.md')
            ask(show, message('ACTIVE_PROJECT'), last)
            ask(search, 'Plan.md', heading)
            ask(read, heading)
            print('PACK PASS |', code, last, heading, file=report, flush=True)

    def restart(uart, tty):
        require(tty and b'| ohje |' in uart.until(b'Luma > '), 'Restart did not restore Finnish')
        uart.send(b'avaa projekti Han\r')
        uart.until(b'Luma > ')
        uart.send(b'lue tiedosto Plan.md\r')
        require('待解决的问题' in uart.until(b'Luma > ').decode('utf-8'), 'Lost original UTF-8 plan')

    report = sys.stdout
    for dialog in (session, restart):
        with patch.object(launch, 'relay', side_effect=dialog) as relay, contextlib.redirect_stdout(io.StringIO()):
            launch.start(launch.options(True).parse_args([]), disk, password)
            relay.assert_called_once()
    print('PACK RESTART PASS | Finnish console, Chinese project')


def graphical(tmp, disk, password):
    fixture = tmp / 'Utf8.md'
    prefix = 'Français · città · Suomi · ' + '项目' * 40
    fixture.write_text(prefix + 'é文', encoding='utf-8')
    launch.start(launch.options().parse_args(['--import-file', str(fixture)]), disk, password)
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp, language='fi') + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            desktop.expect_event(vm, lambda: vm.key('f3'), 'WM OPEN id=0x2')
            vm.click(862, 225)  # Third System tab, across localized tab widths.
            headers = set()
            for code, x, y in (('en', 700, 345), ('de', 702, 413), ('fr', 955, 347),
                               ('it', 955, 407), ('fi', 955, 470), ('zh', 702, 470)):
                marker = f'WM LANGUAGE id={selection.LANGUAGES.index(code):#x}'
                desktop.expect_event(vm, lambda: vm.click(x, y), marker)
                time.sleep(.25)
                headers.add(bytes(desktop.crop(desktop.capture(vm), 600, 253, 352, 36)))
            require(len(headers) == len(selection.LANGUAGES), 'Missing or duplicate title')
            desktop.expect_event(vm, lambda: vm.key('esc'), 'WM CLOSE id=0x2')
            desktop.expect_event(vm, lambda: vm.key('spc', 'ctrl'), 'WM SEARCH')
            vm.type('File')
            desktop.expect_event(vm, lambda: vm.key('ret'), 'WM OPEN id=0x4')
            vm.key('f')
            vm.type(fixture.name)
            vm.key('ret')
            desktop.file_action(vm, 'ret', 5)
            # Cross a three-byte scalar, erase the preceding two-byte accent,
            # insert text, cross the scalar again and delete it in one step.
            vm.key('left')
            vm.key('backspace')
            vm.type('OK')
            vm.key('right')
            vm.key('backspace')
            wanted = (prefix + 'OK').encode('utf-8')
            desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), f'WM SAVED bytes={len(wanted):#x}')
            require('APP STOP' not in vm.log(), 'Guest app stopped')
    result = tmp / 'Result.md'
    launch.start(launch.options().parse_args(['--export-file', fixture.name, '--to', str(result)]),
                 disk, password)
    require(result.read_bytes() == wanted, 'Editing corrupted Unicode text')
    print('PACK DESKTOP PASS | six languages, ASCII search, UTF-8 editor and file round trip')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-packs-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        disk = tmp / 'sample.img'
        terminal(disk, lambda _: secret)
        graphical(tmp, disk, lambda _: secret)
