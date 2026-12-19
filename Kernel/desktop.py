#!/usr/bin/env python3
"""LumaOS 0.4 mit Tastatur, Maus, RAM-Framebuffer und privatem LumaFS starten."""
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
DISK = ROOT / 'data' / 'LumaFS-0.4.img'


def image(path):
    """Erstmalig ein leeres privates Image anlegen, bestehende Dateien nie kürzen."""
    if path.parent.is_symlink():
        raise ValueError('Kein symbolischer Link als Datenverzeichnis erlaubt.')
    path.parent.mkdir(mode=0o700, exist_ok=True)
    try:
        fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    except FileExistsError:
        info = path.lstat()
        if (not stat.S_ISREG(info.st_mode) or info.st_size != SIZE or info.st_nlink != 1
                or info.st_uid != os.getuid()):
            raise ValueError(f'Bitte das LumaFS-Abbild prüfen. Unangetastet geblieben ist {path}')
    else:
        with os.fdopen(fd, 'wb') as stream:
            stream.truncate(SIZE)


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


def test(args, tmp, disk):
    # Die Testprozesse verwenden ausschließlich ein privates Wegwerfabbild.
    with Guest(args, tmp) as vm:
        vm.wait('READY desktop devices=0x2 bytes=0x0')
        check('STORAGE NEW' in vm.log(), 'LumaFS fehlt')
        start = capture(vm)
        vm.type('wie wird das wetter morgen')
        vm.key('ret')
        vm.wait('WM INTENT id=0x0', 5)
        vm.click(210, 507)
        vm.type('Schreib eine Notiz')
        vm.key('ret')
        vm.wait('WM INTENT id=0x1', 5)
        check('WM OPEN id=0x1' not in vm.log(), 'Modell darf keine App selbst starten')
        check(crop(start, 160, 330, 480, 155) != crop(capture(vm), 160, 330, 480, 155),
              'Anfrage oder Vorschlag fehlt im Gastbild')
        vm.click(582, 506)
        vm.wait('WM OPEN id=0x1', 5)
        vm.type('LumaOS 04!')
        vm.key('left')
        vm.key('left')
        vm.type('.')
        vm.key('right')
        vm.key('right')  # Gleiche Cursorposition nach einem Kaltstart
        vm.key('s', 'ctrl')
        vm.wait('WM SAVED bytes=0xb', 10)
        before = capture(vm)
        saved = crop(before, 662, 289, 170, 28)
        vm.drag(720, 240, 460, 185)
        vm.wait('WM MOVE x=0x171 y=0x9e', 5)
        check(wait_crop(vm, 402, 234, saved), 'Text bewegt sich nicht mit dem Fenster')
        vm.click(670, 40)
        vm.wait('WM SPACE id=0x2', 5)
        check(crop(capture(vm), 402, 234, 170, 28) != saved, 'Arbeitsfläche wurde nicht gewechselt')
        vm.click(536, 38)
        vm.wait('WM SPACE id=0x1', 5)
        check(wait_crop(vm, 402, 234, saved), 'Fenster ging beim Wechsel verloren')
        vm.click(825, 185)
        vm.wait('WM SNAP x=0x7e', 5)
        vm.click(624, 200)
        vm.wait('WM SNAP x=0x2f3', 5)
        vm.key('esc')
        vm.wait('WM CLOSE id=0x1', 5)
        vm.key('f3')
        vm.wait('WM OPEN id=0x2', 5)
        vm.key('tab')
        check(vm.log().count('WM OPEN id=0x5') >= 2, 'Tab setzt den Fokus nicht zurück')
        vm.key('f6')
        vm.key('f6')
        vm.wait('WM SPACE id=0x3', 5)
        vm.key('f1')
        vm.wait('WM OPEN id=0x3', 5)
        print('DESKTOP PASS | keyboard, pointer, EL0 inference, confirmation, drag, snap, focus, close, workspaces')
    with disk.open('rb') as src:
        src.seek(0x802000)
        check(src.read(11) == b'LumaOS 0.4!', 'Unerwartete Daten in NOTE.TXT')
    with Guest(args, tmp) as vm:
        vm.wait('READY desktop devices=0x2 bytes=0xb')
        check('STORAGE OPEN' in vm.log(), 'Datenträger wurde nicht wieder eingelesen')
        vm.click(51, 319)
        vm.wait('WM OPEN id=0x4', 5)
        vm.key('ret')
        vm.wait('WM OPEN id=0x1', 5)
        check(wait_crop(vm, 662, 289, saved), 'Andere Notiz nach Neustart')
        vm.key('backspace')
        vm.click(1080, 543)
        vm.wait('WM SAVED bytes=0xa', 10)
        print('PERSISTENCE PASS | fresh QEMU process, NOTE.TXT, pixel comparison, second save via mouse')


    # Der separate relative Maustreiber muss ebenfalls Klicks liefern.
    # Der Gast erhält hier eine absichtlich beschädigte Kopie.
    sample = bytearray(disk.read_bytes())
    check(sample[0x802000:0x80200a] == b'LumaOS 0.4', 'Zweiter Speicherstand fehlt')
    sample[-1] = 1
    disk.write_bytes(sample)
    relative = ['virtio-mouse-device' if a == 'virtio-tablet-device' else a for a in args]
    with Guest(relative, tmp) as vm:
        vm.wait('READY desktop devices=0x2 bytes=0x0')
        check('STORAGE DENIED' in vm.log(), 'Fremdes Abbild akzeptiert')
        # Start bei (680,384), etwa 0,83 bzw. 0,47 Pixel pro Schritt.
        vm.relative_click(-758, -18)
        vm.wait('WM OPEN id=0x1', 5)
        vm.type('nur ram')
        vm.key('s', 'ctrl')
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
        image(disk)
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
