"""Auftrag, Leerlauf, neue Ereignisse und Neustart im echten ARM64-Gast."""
from pathlib import Path
import secrets
import tempfile
import time

import boot
import launch
from test_system import command, require


def test(tmp, disk, password, model=None):
    with launch.volume(disk, password) as (actual, key, new, publish):
        args = boot.machine(model, 2, tmp=tmp, language='de') + ['-display', 'none'] + launch.drive(actual)
        with launch.running(args, tmp, key) as uart:
            uart.until(b'READY h help')
            publish()
            uart.send(b'o')
            uart.until(b'Luma > ')
            command(uart, 'aufgaben', b'Keine aktive Aufgabe')
            if new:
                command(uart, 'projekt Delta', b'Projekt angelegt')
                command(uart, 'schreibe Stand-001 Reserviert', b'Notiz gespeichert')
                command(uart, 'wache fehlt', b'wache PFAD')
                command(uart, 'wache Delta', b'Wache aktiv')
                uart.until(b'JOB SNAPSHOT count=0x1', 12)
                command(uart, 'lies Stand-002/Plan.md', b'Offene Fragen')
                command(uart, 'notiz Andere.md Fremd', b'Notiz gespeichert')
                time.sleep(1.2)
                command(uart, 'aufgaben', b'Sicherungen  1 von 4')
                command(uart, 'entwurf A.md Hi', b'Erst stopp')
                for i in range(2, 5):
                    command(uart, f'notiz Delta/N{i}.md Probe{i}', b'Notiz gespeichert')
                    uart.until(f'JOB SNAPSHOT count={i:#x}'.encode(), 12)
                    command(uart, f'lies Stand-00{i+1}/N{i}.md', f'Probe{i}'.encode())
                    command(uart, f'lies Stand-00{i}/N{i}.md', b'nicht gefunden')
                command(uart, 'aufgaben', b'Abgeschlossen')
                command(uart, 'wache Delta', b'Wache aktiv')
                command(uart, 'stopp', b'Aufgabe beendet')
                time.sleep(.8)
                command(uart, 'liste Stand-006', b'nicht gefunden')
                command(uart, 'entwurf Andere Hi', b'FREIER-PFAD')
                command(uart, 'entwurf Ergebnis.md Was ist ein Kernel?', b'Entwurf geplant')
                # Der Auftrag läuft im Monitor ohne geöffneten Agenten zu Ende.
                uart.send(b'ende\r')
                uart.until(b'AGENT END')
                uart.until(b'JOB DRAFT saved', 20)
                uart.send(b'o')
                uart.until(b'Luma > ')
                command(uart, 'aufgaben', b'Abgeschlossen')
                # Queue the competing write before waiting for host output.
                # The guest starts its 500 ms job timer on the first command.
                uart.send(b'entwurf Schutz.md Hi\rnotiz Schutz.md Belegt\r')
                planned = uart.until(b'Luma > ')
                saved = uart.until(b'Luma > ')
                require(b'Entwurf geplant' in planned and b'Notiz gespeichert' in saved,
                        f'Missing competing write: {planned!r} {saved!r}')
                uart.until(b'JOB STOP', 10)
                command(uart, 'lies Schutz.md', b'Belegt')
            elif model:
                command(uart, 'entwurf GGUF.md Hi', b'Entwurf geplant')
                uart.until(b'JOB DRAFT saved', 20)
                command(uart, 'lies GGUF.md', b'gelb gelb')
            command(uart, 'lies Stand-001', b'Reserviert')
            command(uart, 'lies Stand-005/N4.md', b'Probe4')
            command(uart, 'lies Ergebnis.md', b'Der Kernel verwaltet')
            uart.send(b'ende\ri')
            uart.until(b'FREE FRAMES=0x7dfc', 10)


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fixture', type=Path)
    opts = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-agent-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        disk = tmp / 'agent.img'
        test(tmp, disk, lambda _: secret)
        test(tmp, disk, lambda _: secret, opts.fixture)
    print('AUTONOMY PASS | idle, subtree revisions, 4 snapshots, stop, draft, conflict, reboot, frames')
