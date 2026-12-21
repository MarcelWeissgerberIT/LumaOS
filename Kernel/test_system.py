"""Desktop, EL0-Agent, Startprogramm und LumaFS mit Wegwerfdaten zusammen prüfen."""
import argparse
import hashlib
from pathlib import Path
import secrets
import tempfile

import boot
import desktop
from guest import Guest
import launch


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def command(uart, text, expect):
    uart.send(text.encode('ascii') + b'\r')
    result = uart.until(b'Luma > ').split(b'\r\n', 1)[1]
    require(expect in result, f'Antwort auf {text!r} unerwartet {result!r}')


def terminal(tmp, disk, password, model=None):
    with launch.volume(disk, password) as (actual, key, new, publish):
        args = boot.machine(model, 2, tmp=tmp, language='de') + ['-display', 'none'] + launch.drive(actual)
        if new:
            args += launch.import_previous(disk.parent)
        with launch.running(args, tmp, key) as uart:
            uart.until(b'READY ')
            publish()
            uart.send(b'o')
            uart.until(b'Luma > ')
            command(uart, 'status', b'LumaFS  /  verschluesselt')
            if new:
                command(uart, 'ordner Projekte', b'Ordner angelegt')
                command(uart, 'notiz Projekte/Test.txt Hallo Luma', b'Notiz gespeichert')
                command(uart, 'notiz Projekte/test.TXT Neu', b'Name bereits belegt')
                command(uart, 'notiz Regel.txt ordner Ungewollt', b'Notiz gespeichert')
                command(uart, 'lies Regel.txt', b'ordner Ungewollt')
                command(uart, 'liste', b'2 Eintraege')
                command(uart, 'erstelle Projekt Atlas', b'Projekt angelegt')
                command(uart, 'lies Atlas/Plan.txt', b'Offene Fragen')
                command(uart, 'projekt Atlas', b'Freien Projektnamen')
                command(uart, '/unknown', b'Unbekannter Auftrag')
                command(uart, 'oeffne Dateien', b'Desktop')
                command(uart, 'Was ist ein Kernel?', b'Der Kernel verwaltet')
            else:
                command(uart, 'liste Projekte', b'Test.txt')
                command(uart, 'lies Desktop.txt', b'Vom Desktop')
                if model:
                    command(uart, 'status', b'GGUF')
                    command(uart, 'frage Hi', b'gelb gelb')
            command(uart, 'lies Projekte/TEST.TXT', b'10 Bytes\r\nHallo Luma')
            uart.send(b'ende\ri')
            uart.until(b'AGENT END\r\nFREE FRAMES=0x7dfc')
    print('AGENT PASS | EL0 planner, live status, local generation, paths, no overwrite, frame balance')


def gui(tmp, disk, password, model=None):
    # Die Test-VM erhält einen synthetischen Schlüssel. Der normale
    # Starter verwendet ausschließlich die Pipe in launch.running().
    with launch.volume(disk, password) as (actual, key, _, _):
        return gui_setup(tmp, actual, key, model)


def gui_setup(tmp, actual, key, model=None):
    control = tmp / 'test.raw'
    control.write_bytes(key + secrets.token_bytes(16))
    args = (boot.machine(model, 2, tmp=tmp, language='de') + launch.drive(actual)
            + boot.blob(0xc300c008, control) + launch.graphics(tmp))
    with Guest(args, tmp) as vm:
        vm.wait('READY desktop')
        require('STORAGE OPEN LumaFS06' in vm.log(), 'LumaFS fehlt')
        desktop.expect_event(vm, lambda: vm.key('f8'), 'WM AGENT op=0x15')
        vm.click(210, 609)
        vm.type('notiz Desktop.txt Vom Desktop')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'WM AGENT op=0x19')
        vm.click(210, 609)
        vm.type('oeffne Dateien')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'WM OPEN id=0x4')
        vm.key('f')
        vm.type('Archiv.bin')
        vm.key('ret')
        desktop.file_action(vm, 'ret', 5)
        require('WM LOAD bytes=0x1000' in vm.log(), 'Keine 4-KiB-Vorschau')
        desktop.expect_event(vm, lambda: vm.key('n'), 'WM LOAD bytes=0x1000')
        desktop.expect_event(vm, lambda: vm.key('p'), 'WM LOAD bytes=0x1000')
        vm.key('s', 'ctrl')
        vm.key('f5')
        vm.click(210, 609)
        vm.type('desktop code')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'WM SPACE id=0x2')
        vm.key('f5')
        vm.click(210, 609)
        vm.type('Hi' if model else 'Was ist ein Kernel?')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'WM TEXT bytes=0x9' if model else 'WM TEXT bytes=0x34')
        require(not any(word in vm.log() for word in ('APP STOP', 'WM SAVED', 'Vom Desktop')),
                'App, Vorschau oder Protokollierung fehlerhaft')
    print('GUI AGENT PASS | encrypted disk, create, open, search, preview, switch desktop, text')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fixture', type=Path, help='Pfad zur synthetischen GGUF-Testdatei')
    opts = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-system-') as name:
        tmp = Path(name)
        disk = tmp / 'LumaFS-0.6.img'
        secret = secrets.token_hex(24)
        def password(new):
            return secret

        def run(*args):
            launch.start(launch.options().parse_args(list(args)), disk, password)

        terminal(tmp, disk, password)
        require(disk.stat().st_mode & 0o077 == 0, 'Dateirechte')
        original = tmp / 'Archiv.bin'
        original.write_bytes(secrets.token_bytes(2 * 1024 * 1024 + 314))
        run('--import-file', str(original))
        gui(tmp, disk, password, opts.fixture)
        terminal(tmp, disk, password, opts.fixture)
        output = tmp / 'Kopie.bin'
        run('--export-file', original.name, '--to', str(output))
        require(original.read_bytes() == output.read_bytes(), 'Transfer hat Daten verändert')
        contents = disk.read_bytes()
        for word in (b'Hallo Luma', b'Archiv.bin', b'Desktop.txt', original.read_bytes()[:64]):
            require(word not in contents, 'Klartext im Abbild gefunden')
        before = hashlib.sha256(contents).digest()
        del contents
        try:
            terminal(tmp, disk, lambda new: secrets.token_hex(24))
        except ValueError as exc:
            require('abgewiesen' in str(exc), 'Unerwarteter Entsperrfehler')
        else:
            raise RuntimeError('Falsche Passphrase akzeptiert')
        require(hashlib.sha256(disk.read_bytes()).digest() == before, 'Ablehnung veränderte Abbild')
        print('SYSTEM PASS | shared disk, binary round trip, private permissions, wrong passphrase rejected')


if __name__ == '__main__':
    main()
