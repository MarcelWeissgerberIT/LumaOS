"""Planen, neu entscheiden, Ergebnisse prüfen und ohne Netzwerk neu starten."""
import argparse
from pathlib import Path
import secrets
import tempfile

import boot
import launch
from test_system import command, require


def watch(uart, expected, marker=b'JOB GOAL DONE'):
    log = uart.until(marker, 30)
    steps = [int(line.split(b'JOB GOAL action=')[1], 16)
             for line in log.splitlines() if b'JOB GOAL action=' in line]
    require(steps == expected, f'Unerwartete Schritte {steps}, erwartet {expected}')
    return log


def goals(uart):
    command(uart, 'entwurf Bericht.HtMl Was ist ein Kernel?', b'HTML-Ziel gesperrt')
    command(uart, 'entwurf x.HtM Was ist ein Kernel?', b'HTML-Ziel gesperrt')
    command(uart, 'ziel ../Test Frage', b'Projektname')
    command(uart, 'ziel Neu +kopie', b'BESTEHENDER-ORDNER')
    command(uart, 'ziel Leer', b'Frage angeben')
    command(uart, 'ziel Abbruch +struktur Test', b'Ziel aktiv')
    command(uart, 'stopp', b'Aufgabe beendet')
    command(uart, 'liste Abbruch', b'nicht gefunden')
    command(uart, 'ziel Aurora Was ist ein Kernel?', b'Ziel aktiv')
    command(uart, 'wache Aurora', b'Erst stopp')
    # Ein Benutzer belegt nach dem ersten Schritt beide primären Ziele.
    uart.until(b'JOB GOAL action=0x1', 8)
    command(uart, 'notiz Aurora/Material Belegt', b'Notiz gespeichert')
    command(uart, 'notiz Aurora/Modell.txt Fremdtext', b'Notiz gespeichert')
    log = watch(uart, [3, 4, 6, 7, 9])
    require(b'JOB GOAL REPLAN' in log, 'Fehlende Reaktion auf die Änderung')
    command(uart, 'aufgaben', b'Ziel erreicht')
    command(uart, 'aufgaben', b'Schritte  6  /  Neu geplant  1')
    command(uart, 'aufgaben', b'Stand-001')
    # Derselbe Inhalt kann ohne erneutes Schreiben genutzt werden.
    command(uart, 'ziel Aurora +struktur Was ist ein Kernel?', b'Ziel aktiv')
    watch(uart, [8])
    command(uart, 'ziel Aurora +struktur Was ist ein Kernel?', b'Ziel aktiv')
    watch(uart, [])
    command(uart, 'ziel Aurora +kopie', b'Ziel aktiv')
    watch(uart, [9])
    command(uart, 'aufgaben', b'Stand-002')
    # Reines Strukturziel ohne Inferenz. Vorhandener Ordner zählt als Fakt.
    command(uart, 'ordner Daten', b'Ordner angelegt')
    command(uart, 'ordner Daten/Material', b'Ordner angelegt')
    command(uart, 'ziel Daten +struktur Messung planen', b'Ziel aktiv')
    watch(uart, [7])
    command(uart, 'liste Daten', b'2 Eintraege')
    command(uart, 'lies Daten/Schritte.txt', b'Messung planen')
    command(uart, 'ziel Buch +text Was ist ein Thread?', b'Ziel aktiv')
    watch(uart, [1, 4, 5])
    command(uart, 'liste Buch', b'1 Eintrag')
    command(uart, 'lies Buch/Modell.txt', b'Ein Thread teilt')
    # Ohne freien Zielnamen gibt es keinen Pfad im Zustandsgraphen.
    command(uart, 'notiz Buch/Antwort.txt Reserviert', b'Notiz gespeichert')
    command(uart, 'ziel Buch +text Was ist ein Kernel?', b'Ziel aktiv')
    watch(uart, [], b'JOB GOAL STOP')
    command(uart, 'aufgaben', b'Ziel angehalten')
    command(uart, 'lies Buch/Antwort.txt', b'Reserviert')
    command(uart, 'lies Buch/Modell.txt', b'Ein Thread teilt')
    command(uart, 'ziel Pause Test', b'Ziel aktiv')
    uart.until(b'JOB GOAL action=0x1', 8)
    command(uart, 'stopp', b'Aufgabe beendet')
    command(uart, 'liste Pause', b'0 Eintraege')


def verify(uart):
    command(uart, 'lies Aurora/Material', b'Belegt')
    command(uart, 'lies Aurora/Modell.txt', b'Fremdtext')
    command(uart, 'lies Aurora/Antwort.txt', b'Der Kernel verwaltet')
    command(uart, 'lies Aurora/Schritte.txt', b'Antwort.txt')
    command(uart, 'lies Stand-001/Schritte.txt', b'Sammlung')
    command(uart, 'lies Stand-001/Antwort.txt', b'Der Kernel verwaltet')
    command(uart, 'lies Stand-001/Aufgaben.txt', b'nicht gefunden')
    command(uart, 'lies Stand-002/Aufgaben.txt', b'Ergebnisse pruefen')
    command(uart, 'liste Pause', b'0 Eintraege')
    command(uart, 'lies Bericht.HtMl', b'nicht gefunden')
    command(uart, 'lies x.HtM', b'nicht gefunden')


def graphical(tmp, disk, password):
    import desktop
    from guest import Guest

    with launch.volume(disk, password) as (actual, key, _, _):
        # Nur die synthetischen Testdaten der kurzlebigen VM.
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp, language='de') + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            vm.key('f5')
            vm.type('ziel Fenster Was ist ein Kernel?')
            desktop.expect_event(vm, lambda: vm.key('ret'), 'WM AGENT op=0x25')
            vm.wait('JOB GOAL action=0x1', 10)
            desktop.expect_event(vm, lambda: vm.key('f10'), 'JOB CANCELLED')
            vm.click(210, 609)
            vm.type('ziel Ansicht +struktur Planen')
            desktop.expect_event(vm, lambda: vm.key('ret'), 'WM AGENT op=0x25')
            vm.key('f4')
            vm.wait('JOB GOAL DONE', 12)
            require('APP STOP' not in vm.log() and 'JOB GOAL STOP' not in vm.log(),
                    'Auftrag auf dem Desktop fehlgeschlagen')
    print('GOAL GUI PASS | F5, F10, background completion')


def run(tmp, disk, password, fixture=None, graphical_results=False):
    with launch.volume(disk, password) as (actual, key, new, publish):
        args = boot.machine(fixture, 2, tmp=tmp, language='de') + ['-display', 'none'] + launch.drive(actual)
        require('-netdev' not in args and '-nic' in args, 'Netzwerk im Test aktiviert')
        with launch.running(args, tmp, key) as uart:
            uart.until(b'READY h help')
            publish()
            uart.send(b'o')
            uart.until(b'Luma > ')
            command(uart, 'aufgaben', b'Keine aktive Aufgabe')
            if new:
                goals(uart)
            elif fixture:
                command(uart, 'ziel Extern +text Hi', b'Ziel aktiv')
                watch(uart, [1, 4, 5])
                command(uart, 'lies Extern/Modell.txt', b'gelb gelb')
            if graphical_results:
                command(uart, 'liste Fenster', b'0 Eintraege')
                command(uart, 'lies Ansicht/Schritte.txt', b'Planen')
            verify(uart)
            uart.send(b'ende\ri')
            uart.until(b'FREE FRAMES=0x7dfc', 10)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fixture', type=Path, help='Optional dasselbe Test-GGUF wie in test_agent.py')
    parser.add_argument('--desktop', action='store_true', help='Zusätzlich F5, F10 und Hintergrund testen')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-plan-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        disk = tmp / 'goal.img'
        run(tmp, disk, lambda _: secret)
        if args.desktop:
            graphical(tmp, disk, lambda _: secret)
        run(tmp, disk, lambda _: secret, args.fixture, args.desktop)
    print('GOAL PLAN PASS | EL0 search, local LM, replan, reuse, collision, stop, HTML, reboot, frames')


if __name__ == '__main__':
    main()
