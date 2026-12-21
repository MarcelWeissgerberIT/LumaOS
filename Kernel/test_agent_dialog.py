"""Lokale Projektfragen, Belege und Dialogwechsel im ARM64-Gast."""
import argparse
from pathlib import Path
import secrets
import tempfile
import time

import boot
import launch
from test_system import require


def ask(uart, text, *expected):
    uart.send(text.encode('ascii') + b'\r')
    response = uart.until(b'Luma > ').split(b'\r\n', 1)[1]
    require(all(word.encode('utf-8') in response for word in expected),
            f'Unerwartete Antwort auf {text!r} {response!r}')
    return response


def first(uart):
    ask(uart, 'Was steht zu Kernel?', 'Projekt waehlen')
    ask(uart, 'Erstelle ein Projekt Aurora', 'Projekt ist aktiv')
    ask(uart, 'Welches Projekt ist aktiv?', 'Aurora', 'Plan.md')
    ask(uart, 'erstelle eine Notiz Idee.md Kernel verwaltet Prozesse', 'Aurora/Idee.md')
    ask(uart, 'notiere Idee.md Versuch', 'Name bereits belegt')
    ask(uart, 'notiere Web.hTMl Text', 'mit oder ohne .md')
    ask(uart, 'notiere ../Raus.md Test', 'notiere NAME')
    ask(uart, 'erstelle einen Ordner Aurora/Doku', 'Ordner angelegt')
    ask(uart, 'notiere Doku/Lesen.md Kernel und Speicher treffen sich hier', 'Notiz gespeichert')
    ask(uart, 'notiere Daten.md Kernel und Threads', 'Notiz gespeichert')
    ask(uart, 'notiere Steuer.md ordner Unerwuenscht', 'Notiz gespeichert')
    ask(uart, 'notiz Fremd.md Kernel GEHEIM', 'Notiz gespeichert')
    ask(uart, 'ordner Beta', 'Ordner angelegt')
    ask(uart, 'notiz Beta/Privat.md Kernel VERTRAULICH', 'Notiz gespeichert')
    ask(uart, 'Oeffne Projekt Beta', 'Aktives Projekt', 'Beta')
    ask(uart, 'Projekt Aurora oeffnen', 'Aktives Projekt', 'Aurora')
    ask(uart, 'Bitte arbeite mit Aurora', 'Aktives Projekt', 'Aurora')
    reply = ask(uart, 'Was steht zu Kernel?', '3 Treffer', 'Idee.md Z1',
                'Doku/Lesen.md Z1', 'mehr', 'lies Treffer 1')
    require(b'GEHEIM' not in reply and b'VERTRAULICH' not in reply, 'Projektgrenze verletzt')
    ask(uart, 'mehr', '3 Daten.md Z1', 'Kernel und Threads')
    ask(uart, 'zurueck', '1 Idee.md')
    ask(uart, 'lies Treffer 2', 'Doku/Lesen.md', 'Speicher treffen sich hier')
    ask(uart, 'Was steht im Projekt Aurora zu Fragen?', 'Plan.md Z7', 'Offene Fragen')
    ask(uart, 'Und zu Speicher?', '1 Treffer', 'Doku/Lesen.md')
    ask(uart, 'Was wissen wir ueber Kernel und Speicher?', '1 Doku/Lesen.md')
    ask(uart, 'Suche nach Unerwuenscht', 'ordner Unerwuenscht')
    ask(uart, 'lies Treffer 1', 'ordner Unerwuenscht')
    ask(uart, 'liste Unerwuenscht', 'nicht gefunden')
    ask(uart, 'lies Datei Doku/Lesen.md', 'Kernel und Speicher')
    ask(uart, 'lies Datei ../Fremd.md', 'Keine passende')
    ask(uart, 'notiere Nachtrag.md Kernel', 'Notiz gespeichert')
    ask(uart, 'lies Treffer 1', 'Projekt geaendert')
    ask(uart, 'erneut suchen', 'Steuer.md')
    ask(uart, 'Was steht zu Kernel im Projekt Beta?', '1 Treffer', 'VERTRAULICH')
    ask(uart, 'zeige das Projekt', 'Beta', 'Privat.md')
    ask(uart, 'arbeite mit Fehlt', 'Projekt waehlen')
    ask(uart, 'lies Treffer 1', 'Projekt waehlen')
    ask(uart, 'Nutze Projekt Aurora', 'Aktives Projekt')
    ask(uart, 'was steht zu Computer?', 'Keine Fundstelle')
    ask(uart, 'sichere dieses Projekt', 'Ziel aktiv')
    uart.until(b'JOB GOAL DONE', 15)
    ask(uart, 'lies Stand-001/Idee.md', 'Kernel verwaltet Prozesse')
    ask(uart, 'ziel Dokument +struktur ' + 'X' * 95, 'Ziel aktiv')
    uart.until(b'JOB GOAL DONE', 15)
    ask(uart, 'arbeite mit Dokument', 'Aktives Projekt')
    # Byte 160 starts a two-byte UTF-8 character. Keep both bytes on
    # the next page, with no omission or replacement at the boundary.
    ask(uart, 'lies Datei Schritte.md', 'Ergebnisse pr\r\nlies weiter')
    ask(uart, 'lies weiter', 'Byte 160\r\nüfen', '- [ ] Offene Fragen notieren')
    ask(uart, 'lies weiter', 'Keine weitere Seite')
    ask(uart, 'vergiss Projekt', 'Projektkontext geloescht')
    ask(uart, 'Und zu Kernel?', 'Projekt waehlen')
    ask(uart, 'Was ist ein Kernel?', 'Der Kernel verwaltet')


def appearance(vm, event):
    import desktop

    def region(x, y):
        return desktop.crop(desktop.capture(vm), x, y, 170, 28)

    def toggle(x, y, marker, left, top):
        before = region(left, top)
        event(lambda: vm.click(x, y), marker)
        # Die Ereignismeldung kommt vor dem nächsten Bildwechsel.
        limit = time.monotonic() + 4
        while time.monotonic() < limit:
            if region(left, top) != before:
                return before
            time.sleep(.04)
        raise RuntimeError(f'Kein sichtbarer Wechsel bei {marker}')

    event(lambda: vm.key('f3'), 'WM OPEN id=0x2')
    time.sleep(.25)
    evening = toggle(710, 337, 'WM STYLE id=0x0', 10, 78)
    event(lambda: vm.click(986, 337), 'WM STYLE id=0x1')
    require(desktop.wait_crop(vm, 10, 78, evening), 'Abendblau wurde nicht wiederhergestellt')
    glass = toggle(1070, 456, 'WM STYLE id=0x3', 250, 566)
    event(lambda: vm.click(1070, 456), 'WM STYLE id=0x1')
    require(desktop.wait_crop(vm, 250, 566, glass), 'Glaseffekt wurde nicht wiederhergestellt')
    toggle(1230, 31, 'WM OPEN id=0x2', 606, 269)
    event(lambda: vm.drag(720, 155, 1, 200), 'WM SNAP x=0x16')
    event(lambda: vm.key('esc'), 'WM CLOSE id=0x2')
    event(lambda: vm.key('spc', 'ctrl'), 'WM SEARCH')
    vm.type('xyz')
    vm.key('ret')  # Kein Treffer. Die Suche muss bis Esc offen bleiben.
    vm.key('esc')
    print('APPEARANCE PASS | wallpaper, transparency, device info, edge snap, empty search')


def graphical(tmp, disk, password):
    from guest import Guest
    import desktop
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp, language='de') + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            # Die drei Karten, die App-Leiste und das Projektfenster bedienen
            # wir über dieselben virtuellen Geräte wie beim normalen Start.
            event = lambda fn, marker: desktop.expect_event(vm, fn, marker)
            appearance(vm, event)
            for x, app in [(230, 1), (604, 4)]:
                event(lambda: vm.click(x, 476), f'WM OPEN id={app:#x}')
                event(lambda: vm.key('esc'), f'WM CLOSE id={app:#x}')
            vm.click(428, 481)
            vm.type('Sonne')
            event(lambda: vm.key('ret'), 'WM OPEN id=0x4')
            # Die Dateiliste liegt rechts und die Luma-Eingabe links.
            event(lambda: vm.click(184, 255), 'WM OPEN id=0x5')
            event(lambda: vm.click(902, 160), 'WM OPEN id=0x4')
            for x, app in [(680, 1), (750, 6), (820, 2), (890, 3), (610, 4), (470, 5)]:
                event(lambda: vm.click(x, 720), f'WM OPEN id={app:#x}')
            # Die Suche darf Tastendrücke nicht an die aktive App weiterreichen.
            event(lambda: vm.key('spc', 'ctrl'), 'WM SEARCH')
            vm.type('DaTe')
            event(lambda: vm.key('ret'), 'WM OPEN id=0x4')
            event(lambda: vm.click(75, 31), 'WM SEARCH')
            vm.type('lu')
            event(lambda: vm.click(650, 276), 'WM OPEN id=0x5')
            print('WORKSPACE PASS | 3 shortcuts, side-by-side project, 6 app targets, app search')
            vm.click(110, 609)
            vm.key('f5')
            for query in ('arbeite mit Aurora', 'Was steht zu Kernel?', 'lies Treffer 2',
                          'notiere Fenster.md Desktopbeleg'):
                vm.type(query)
                event(lambda: vm.key('ret'), 'WM AGENT op=0x27')
            require('APP STOP' not in vm.log() and 'Desktopbeleg' not in vm.log(),
                    'App-Fehler oder vertraulicher Text im seriellen Protokoll')
    print('PROJECT GUI PASS | F5, search, follow-up, scoped note')


def terminal(tmp, disk, password, gui_result=False):
    with launch.volume(disk, password) as (actual, key, new, publish):
        args = boot.machine(tmp=tmp, language='de') + ['-display', 'none'] + launch.drive(actual)
        require('-netdev' not in args and '-nic' in args, 'Netz im Test aktiviert')
        with launch.running(args, tmp, key) as uart:
            uart.until(b'READY h help')
            publish()
            uart.send(b'o')
            uart.until(b'Luma > ')
            if new:
                first(uart)
            if gui_result:
                ask(uart, 'lies Aurora/Fenster.md', 'Desktopbeleg')
            if new:
                # The last explicit 'vergiss Projekt' in first() cleared automatic resumption.
                ask(uart, 'zeige das Projekt', 'Projekt waehlen')
            else:
                ask(uart, 'zeige das Projekt', 'Aktives Projekt', 'Aurora')
            ask(uart, 'Was steht zu Kernel im Projekt Aurora?', '4 Treffer')
            uart.send(b'ende\ri')
            uart.until(b'FREE FRAMES=0x7dfc', 10)
            uart.send(b'o')
            uart.until(b'Luma > ')
            ask(uart, 'lies Treffer 1', 'Projekt waehlen')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--desktop', action='store_true', help='Zusätzlich im Desktop mit F5 prüfen')
    opts = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-dialog-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        disk = tmp / 'dialog.img'
        terminal(tmp, disk, lambda _: secret)
        if opts.desktop:
            graphical(tmp, disk, lambda _: secret)
        terminal(tmp, disk, lambda _: secret, opts.desktop)
    print('PROJECT DIALOG PASS | German, citations, ranking, follow-ups, bounds, isolation, restart')


if __name__ == '__main__':
    main()
