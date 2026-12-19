#!/usr/bin/env python3
"""LumaOS 0.5 mit Tastatur, Maus, RAM-Framebuffer und privatem LumaFS starten."""
import argparse
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile
import time

import pixels
from guest import Guest
from volume import KERNEL, ROOT, SIZE, emulator

PNG = ROOT.parent / 'Desktop' / 'LumaOS-Desktop.png'
DISK = ROOT / 'data' / 'LumaFS-0.5.img'
PREVIOUS = DISK.with_name('LumaFS-0.4.img')


def validate_disk(path, info):
    if (not stat.S_ISREG(info.st_mode) or info.st_size != SIZE or info.st_nlink != 1
            or info.st_uid != os.getuid()):
        raise ValueError(f'Bitte das LumaFS-Abbild prüfen. Unangetastet geblieben ist {path}')


def image(path, previous=None):
    """Einmalig ein privates Abbild anlegen. Die 0.4-Datei bleibt unangetastet."""
    if path.parent.is_symlink():
        raise ValueError('Kein symbolischer Link als Datenverzeichnis erlaubt.')
    path.parent.mkdir(mode=0o700, exist_ok=True)
    if os.path.lexists(path):
        validate_disk(path, path.lstat())
        return
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix='.lumafs-') as stream:
        if previous is not None and os.path.lexists(previous):
            validate_disk(previous, previous.lstat())
            fd = os.open(previous, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
            with os.fdopen(fd, 'rb') as source:
                before = os.fstat(fd)
                validate_disk(previous, before)
                for _ in range(SIZE // 65536):
                    stream.write(source.read(65536))
                if stream.tell() != SIZE or before.st_mtime_ns != os.fstat(fd).st_mtime_ns:
                    raise ValueError('0.4-Abbild geändert. Bitte QEMU beenden und erneut starten.')
        else:
            stream.truncate(SIZE)
        stream.flush()
        os.fsync(stream.fileno())
        # Die vollständige Datei ohne Überschreiben veröffentlichen.
        os.link(stream.name, path)


def machine(disk):
    # JSON statt zusammengesetzter Dateinamen mit QEMU-Optionszeichen.
    file_node = dict(driver='file', filename=str(disk))
    drive = json.dumps({'driver': 'raw', 'file': file_node, 'node-name': 'luma'})
    return [emulator(), '-machine', 'virt,gic-version=2', '-cpu', 'cortex-a72',
            '-accel', 'tcg,thread=multi', '-m', '8192', '-smp', '4',
            '-nodefaults', '-monitor', 'none', '-nic', 'none', '-kernel', str(KERNEL),
            '-device', 'ramfb', '-device', 'loader,file=screen.raw,addr=0xc4000000,force-raw=on',
            '-device', 'loader,addr=0xc2000010,data=0x4c554d41,data-len=8',
            '-global', 'virtio-mmio.force-legacy=false',
            '-device', 'virtio-keyboard-device', '-device', 'virtio-tablet-device',
            '-blockdev', drive, '-device', 'virtio-blk-device,drive=luma']


def capture(vm):
    frame = vm.snap()
    header = b'P6\n1360 768\n255\n'
    if not frame.startswith(header) or len(frame) != len(header) + 1360*768*3:
        raise RuntimeError('Falscher Gast-Bildschirmmodus')
    return frame[len(header):]


def crop(rgb, x, y, w, h):
    return b''.join(rgb[(j*1360+x)*3:(j*1360+x+w)*3] for j in range(y, y+h))


def check(ok, message):
    if not ok:
        raise RuntimeError(message)


def wait_crop(vm, x, y, expected):
    # WM-Meldungen entstehen vor dem Zeichnen. Auch auf langsamen Hosts
    # muss der Bildvergleich noch auf den nächsten Frame warten können.
    until = time.monotonic() + 3
    while time.monotonic() < until:
        if crop(capture(vm), x, y, 170, 28) == expected:
            return True
        time.sleep(0.03)
    return False


def expect_event(vm, action, marker):
    previous = len(vm.log())
    action()
    end = time.monotonic() + 8
    while time.monotonic() < end:
        log = vm.log()[previous:]
        if marker in log:
            return
        if 'APP STOP' in log or 'FATAL' in log or 'FAIL ' in log:
            break
        time.sleep(.025)
    raise RuntimeError(f'Meldung {marker} fehlt. Letzte Ereignisse\n{vm.log()[-640:]}')


def file_action(vm, key, op, status=1):
    expect_event(vm, lambda: vm.key(key), f'WM FS op={op:#x} status={status:#x}')


def test(args, tmp, disk):
    # Die Testprozesse verwenden ausschließlich ein privates Wegwerfabbild.
    ready = 'READY desktop devices=0x2 apps=5 isolated=5'
    with Guest(args, tmp) as vm:
        vm.wait(ready)
        check('STORAGE NEW' in vm.log(), 'LumaFS fehlt')
        start = capture(vm)
        vm.type('Was ist ein Kernel?')
        expect_event(vm, lambda: vm.key('ret'), 'WM TEXT bytes=0x34')
        check(crop(start, 154, 396, 538, 60) != crop(capture(vm), 154, 396, 538, 60),
              'Generierter Text fehlt im Gastbild')
        expect_event(vm, lambda: vm.drag(740, 642, 790, 672), 'WM RESIZE w=0x29e h=0x22c')
        vm.click(210, 641)
        vm.type('Schreib eine Notiz')
        expect_event(vm, lambda: vm.key('f7'), 'WM INTENT id=0x1')
        check('WM OPEN id=0x1' not in vm.log(), 'Modell darf keine App selbst starten')
        expect_event(vm, lambda: vm.click(528, 641), 'WM OPEN id=0x1')
        vm.type('LumaOS 05!')
        vm.key('left')
        vm.key('left')
        vm.type('.')
        vm.key('right')
        vm.key('right')
        expect_event(vm, lambda: vm.key('s', 'ctrl'), 'WM SAVED bytes=0xb')
        saved = crop(capture(vm), 661, 270, 170, 28)
        expect_event(vm, lambda: vm.drag(713, 187, 479, 145), 'WM MOVE x=0x18a y=0x7a')
        check(wait_crop(vm, 427, 228, saved), 'Text bewegt sich nicht mit dem Fenster')
        expect_event(vm, lambda: vm.click(670, 40), 'WM SPACE id=0x2')
        check(crop(capture(vm), 427, 228, 170, 28) != saved, 'Falsche Arbeitsfläche')
        expect_event(vm, lambda: vm.click(536, 38), 'WM SPACE id=0x1')
        check(wait_crop(vm, 427, 228, saved), 'Fenster ging beim Wechsel verloren')
        expect_event(vm, lambda: vm.click(887, 150), 'WM SNAP x=0x6e')
        expect_event(vm, lambda: vm.click(599, 180), 'WM SNAP x=0x2e2')
        expect_event(vm, lambda: vm.click(1267, 180), 'WM MAX')
        check(wait_crop(vm, 143, 182, saved), 'Maximierung fehlerhaft')
        vm.key('f11')
        check(wait_crop(vm, 771, 259, saved), 'Fensterposition nicht wiederhergestellt')
        expect_event(vm, lambda: vm.key('esc'), 'WM CLOSE id=0x1')
        expect_event(vm, lambda: vm.key('f3'), 'WM OPEN id=0x2')
        expect_event(vm, lambda: vm.key('tab'), 'WM OPEN id=0x5')
        vm.key('f6')
        vm.key('f6')
        vm.wait('WM SPACE id=0x3', 5)
        vm.key('f1')
        vm.wait('WM OPEN id=0x3', 5)
        check('APP STOP' not in vm.log(), 'Ein EL0-Fenster ist ausgefallen')
        print('DESKTOP PASS | local text, suggestion, drag, resize, snap, maximize, restore, focus, workspaces')
        vm.click(51, 319)
        vm.wait('WM OPEN id=0x4', 5)
        vm.click(536, 281)  # + Ordner
        vm.type('Projekte')
        file_action(vm, 'ret', 7)
        vm.key('n')
        vm.type('Plan.txt')
        file_action(vm, 'ret', 6)
        vm.key('down')
        vm.key('down')
        file_action(vm, 'ret', 5)
        vm.type('Plan 05')
        vm.key('f4')
        vm.key('up')
        vm.key('up')
        file_action(vm, 'ret', 5, 3)  # Ungesicherte Arbeit nicht überschreiben.
        vm.key('f2')
        expect_event(vm, lambda: vm.key('s', 'ctrl'), 'WM SAVED bytes=0x7')
        text = crop(capture(vm), 771, 259, 170, 28)
        vm.key('f4')
        vm.key('down')
        vm.key('down')
        vm.key('r')
        vm.type('Arbeit.txt')
        file_action(vm, 'ret', 8)
        file_action(vm, 'c', 9, 4)
        vm.key('up')
        file_action(vm, 'ret', 5)
        vm.key('v')
        file_action(vm, 'ret', 11)
        vm.key('down')
        file_action(vm, 'x', 10, 5)
        file_action(vm, 'backspace', 13)
        file_action(vm, 'v', 11, 2)  # Namenskonflikt
        vm.key('down')
        file_action(vm, 'ret', 5)
        vm.key('down')
        vm.key('r')
        vm.type('Kopie.txt')
        file_action(vm, 'ret', 8)
        file_action(vm, 'backspace', 13)
        file_action(vm, 'v', 11)
        for _ in range(3):
            vm.key('down')
        vm.key('delete')
        vm.key('esc') # Löschdialog abbrechen
        vm.key('delete')
        file_action(vm, 'ret', 12)
        check('APP STOP' not in vm.log(), 'Dateiverwaltung ist ausgefallen')
        print('FILES UI PASS | create, edit, save, rename, copy, cut, paste, conflict, cancel, delete')
    with disk.open('rb') as src:
        src.seek(0x802000)
        check(src.read(11) == b'LumaOS 0.5!', 'Unerwartete Daten in NOTE.TXT')
    with Guest(args, tmp) as vm:
        vm.wait(ready)
        check('STORAGE OPEN' in vm.log(), 'Datenträger wurde nicht wieder eingelesen')
        vm.key('f2')
        check(wait_crop(vm, 661, 270, saved), 'Andere Notiz nach Neustart')
        vm.key('backspace')
        expect_event(vm, lambda: vm.click(1170, 585), 'WM SAVED bytes=0xa')
        vm.key('f4')
        vm.click(994, 196)  # Suche ab NOTE.TXT, erster Treffer ist Arbeit.txt.
        vm.type('TXT')
        vm.key('ret')
        vm.key('f')
        vm.key('ret')  # Nächster Treffer nach dem Listenende ist NOTE.TXT.
        vm.key('f')
        vm.type('BeIt.')
        vm.key('ret')
        vm.key('f')
        vm.type('Fehlt')
        vm.key('ret')  # Erfolglos. Auswahl muss auf Arbeit.txt bleiben.
        file_action(vm, 'ret', 5)
        check(wait_crop(vm, 661, 270, text), 'Benutzerdatei nach Neustart verändert')
        print('PERSISTENCE PASS | restart, NOTE.TXT, Arbeit.txt, folder search, pixel comparisons, save via mouse')

    sample = bytearray(disk.read_bytes())
    check(sample[0x802000:0x80200a] == b'LumaOS 0.5', 'Zweiter Speicherstand fehlt')
    sample[-1] = 1
    disk.write_bytes(sample)
    relative = ['virtio-mouse-device' if a == 'virtio-tablet-device' else a for a in args]
    with Guest(relative, tmp) as vm:
        vm.wait(ready)
        check('STORAGE DENIED' in vm.log(), 'Fremdes Abbild akzeptiert')
        vm.relative_click(-758, -18)
        vm.wait('WM OPEN id=0x1', 5)
        vm.type('nur ram')
        expect_event(vm, lambda: vm.key('s', 'ctrl'), 'WM SAVE DENIED')
        vm.key('f1')
        vm.wait('WM OPEN id=0x3', 5)
        check('WM SAVED' not in vm.log(), 'Fälschlich Erfolg gemeldet')
    check(disk.read_bytes() == sample, 'Abgewiesener Datenträger verändert')
    print('FALLBACK PASS | relative mouse, rejected disk unchanged, volatile editing')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='Drei Teststarts mit temporärer Platte')
    opts = parser.parse_args()
    if not KERNEL.is_file():
        subprocess.run(['sh', 'build.sh'], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix='luma-screen-') as name:
        tmp = Path(name)
        disk = tmp / 'test.img' if opts.check else DISK
        image(disk, None if opts.check else PREVIOUS)
        (tmp / 'screen.raw').write_bytes(pixels.raster(PNG))
        args = machine(disk)
        if opts.check:
            test(args, tmp, disk)
        else:
            print(f'Notizen mit Strg+S speichern. Lokales Abbild {disk}', flush=True)
            result = subprocess.run(args + ['-serial', 'stdio'], cwd=tmp)
            if result.returncode not in (0, -2):
                raise SystemExit(result.returncode)


if __name__ == '__main__':
    try:
        main()
    except KeyboardInterrupt:
        pass
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(f'FAIL {error}') from error
