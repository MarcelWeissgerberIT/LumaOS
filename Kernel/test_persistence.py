"""LumaFS 0.5 mit getrennten QEMU-Starts und temporären Rohabbildern testen."""
import argparse
import os
import plistlib
from pathlib import Path
import selectors
import shutil
import struct
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parent
KERNEL = ROOT / 'build' / 'kernel.elf'
SIZE = 32 * 1024 * 1024
NOTE = 0x802000
STATE = NOTE + 4096
INDEX = STATE + 4096
DATA = INDEX + 16384
END = DATA + 256 * 4096
SAMPLE = b'LumaOS 0.4\n'


def require(ok, message):
    if not ok:
        raise SystemExit('FAIL ' + message)


def boot(image, mode, result, cpu='cortex-a72', readonly=False, tree=None):
    """Nur die private, selbst erzeugte Datei im temporären Verzeichnis anschließen."""
    name = os.environ.get('QEMU') or 'qemu-system-aarch64'
    qemu = shutil.which(name)
    require(qemu, 'QEMU fehlt')
    drive = 'if=none,file=' + image.name.replace(',', ',,') + ',format=raw,id=disk,cache=writeback'
    if readonly:
        drive += ',readonly=on'
    cmd = [str(Path(qemu).resolve()), '-machine', 'virt,gic-version=2',
           '-accel', 'tcg,thread=multi', '-cpu', cpu, '-m', '8192', '-smp', '4',
           '-global', 'virtio-mmio.force-legacy=false', '-drive', drive,
           '-device', 'virtio-blk-device,drive=disk', '-display', 'none',
           '-nodefaults', '-monitor', 'none', '-serial', 'stdio', '-nic', 'none',
           '-kernel', str(KERNEL)]
    if tree:
        cmd.extend(['-device', 'loader,addr=0xc300b000,data=1,data-len=8'])
    proc = subprocess.Popen(cmd, cwd=image.parent, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT)
    log = bytearray()
    sent = False
    try:
        deadline = time.monotonic() + 40
        with selectors.DefaultSelector() as sel:
            sel.register(proc.stdout, selectors.EVENT_READ)
            while time.monotonic() < deadline:
                if not sel.select(max(0, deadline - time.monotonic())):
                    break
                chunk = os.read(proc.stdout.fileno(), 8192)
                if not chunk:
                    break
                log.extend(chunk)
                if len(log) > 262144 or b'FATAL ' in log or b'FAIL code=' in log:
                    break
                if b'READY ' in log and not sent:
                    proc.stdin.write(b'pzq' if tree else b'pq')
                    proc.stdin.flush()
                    sent = True
                if b'PARKED' in log:
                    break
    finally:
        if proc.poll() is None:
            proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    text = log.decode('utf-8', errors='replace')
    require(sent and 'PARKED' in text and 'LUMAFS PASS' in text and 'MODEL PASS' in text,
            'Boot oder Monitor fehlgeschlagen\n' + text)
    if tree:
        require('FILES ' + tree + ' PASS' in text, 'Dateibaum ' + tree + ' fehlgeschlagen\n' + text)
    lines = [line for line in text.splitlines() if line.startswith('STORAGE ')]
    if tree == 'WRITE':
        require(lines.pop() == 'STORAGE SAVED note bytes=0xb', 'Notiz nach Upgrade')
    require(len(lines) == 2 and lines[0].startswith('STORAGE ' + mode + ' ')
            and lines[1] == 'STORAGE ' + result, f'{mode} erwartet, erhalten {lines}')


def inspect(raw):
    """Die Nutzdatei unabhängig von der Kernel-API aus dem exFAT-Verzeichnis lesen."""
    require(len(raw) == SIZE and raw[3:11] == b'EXFAT   ', 'Format oder Größe')
    sector, cluster = 1 << raw[108], 1 << (raw[108] + raw[109])
    heap, count, root_number = struct.unpack_from('<III', raw, 88)
    root = heap * sector + (root_number - 2) * cluster
    require((sector, cluster, count, root_number) == (512, 4096, 7683, 4), 'Geometrie')
    files = {}
    loc = root + 96
    while loc + 96 <= root + cluster and raw[loc]:
        require(raw[loc:loc+2] == b'\x85\x02' and raw[loc+32:loc+34] == b'\xc0\x03'
                and raw[loc+64] == 0xc1, 'Verzeichniseintrag')
        name = raw[loc+66:loc+66 + 2 * raw[loc+35]].decode('utf-16le')
        first, length = struct.unpack_from('<IQ', raw, loc + 52)
        require(name not in files and length == struct.unpack_from('<Q', raw, loc + 40)[0],
                'Doppelter Name oder inkonsistente Länge')
        files[name] = (heap * sector + (first - 2) * cluster, length)
        loc += 96
    require(files == {'WEIGHTS.BIN': (0x200000, 6 << 20), 'MODEL.IDX': (0x800000, 144),
                      'README.MD': (0x801000, 148), 'NOTE.MD': (NOTE, len(SAMPLE)),
                      'LUMA.SYS': (STATE, 512)}, 'Dateiliste ' + str(files))
    require(raw[NOTE:NOTE + len(SAMPLE)] == SAMPLE and not any(raw[NOTE+len(SAMPLE):STATE]),
            'Text oder unbenutzter Rest der Notiz')
    require(raw[STATE:STATE+8] == b'LUMAMD01' and not raw[106] and not raw[107],
            'Kennung oder VolumeDirty')


def inspect_tree(raw):
    """Über echte exFAT-Datensätze einsteigen, ohne FILES.IDX für die Suche zu verwenden."""
    def entries(at):
        found = {}
        for pos in range(at, at + 4096 - 95, 96):
            if not raw[pos]:
                break
            name = raw[pos+66:pos+66 + raw[pos+35]*2].decode('utf-16le')
            attr = raw[pos+4]
            first, size = struct.unpack_from('<IQ', raw, pos+52)
            flags = raw[pos+33]
            require(name not in found and raw[pos:pos+2] == b'\x85\x02'
                    and raw[pos+32] == 0xc0 and raw[pos+64] == 0xc1
                    and attr in (0x10, 0x20), 'Dateisatz ' + name)
            require(size == struct.unpack_from('<Q', raw, pos+40)[0]
                    and ((size == 0 and first == 0 and flags == 1)
                         or (size and 2 <= first < 7685 and flags == 3)), 'Stream ' + name)
            offset = 0x1fd000 + (first - 2) * 4096 if first else 0
            require(offset + size <= SIZE, 'Dateiende ' + name)
            found[name] = (attr, offset, size)
        return found

    root = entries(0x1ff000 + 96)
    require(root['FILES.IDX'] == (0x20, INDEX, 16384) and root['USER'] == (0x10, DATA, 4096),
            'Position von Index und Nutzerordner')
    home = entries(DATA)
    require(set(home) == {'Projekte', 'Archiv', 'Leer'} and home['Leer'] == (0x20, 0, 0),
            'Wurzel des Dateibaums')
    for folder, expected in [('Projekte', b'Hallo'), ('Archiv', b'Hallo LumaFS!\n')]:
        attr, at, size = home[folder]
        require((attr, size) == (0x10, 4096), 'Ordner ' + folder)
        attr, at, size = entries(at)['Kapitel']
        require((attr, size) == (0x10, 4096), 'Unterordner ' + folder)
        attr, at, size = entries(at)['Text 01.md']
        require(attr == 0x20 and raw[at:at + size] == expected, 'Dateitext ' + folder)


def reseal(raw):
    """Auch bei korrekten Summen müssen die Strukturprüfungen greifen."""
    a = b = 0
    for (word,) in struct.iter_unpack('<Q', memoryview(raw)[INDEX:END]):
        a += word
        b += a
    mask = (1 << 64) - 1
    struct.pack_into('<QQ', raw, STATE+56, a & mask, b & mask)


def unchanged(image, raw, readonly=False):
    image.write_bytes(raw)
    boot(image, 'DENIED', 'OFFLINE', readonly=readonly)
    require(image.read_bytes() == raw, 'Abgewiesener Datenträger verändert')


def mac_check(image, tree=False):
    """Nur das selbst erzeugte temporäre Image am Mac schreibgeschützt prüfen."""
    for mount in (False, True):
        flags = [] if mount else ['-nomount']
        result = subprocess.check_output(['hdiutil', 'attach', '-plist', '-readonly', '-nobrowse',
                                          *flags, '-imagekey', 'diskimage-class=CRawDiskImage', str(image)])
        entities = plistlib.loads(result)['system-entities']
        device = entities[0]['dev-entry']
        try:
            if mount:
                folder = Path(next(e['mount-point'] for e in entities if 'mount-point' in e))
                require((folder / 'NOTE.MD').read_bytes() == SAMPLE, 'Notizinhalt unter macOS')
                require((folder / 'LUMA.SYS').read_bytes()[:8] == b'LUMAMD01', 'Kennung unter macOS')
                if tree:
                    home = folder / 'USER'
                    require((home / 'Projekte' / 'Kapitel' / 'Text 01.md').read_bytes() == b'Hallo',
                            'Original unter macOS')
                    require((home / 'Archiv' / 'Kapitel' / 'Text 01.md').read_bytes() == b'Hallo LumaFS!\n',
                            'Kopie unter macOS')
                    require((home / 'Leer').read_bytes() == b'', 'Leere Datei unter macOS')
                    print('MAC PASS | Verzeichnisse, leere Datei und unabhängige Kopie')
                print('MAC PASS | NOTE.MD und LUMA.SYS schreibgeschützt gelesen')
            else:
                subprocess.run(['/sbin/fsck_exfat', '-n', device], check=True, stdout=subprocess.PIPE)
                print('MAC PASS | fsck_exfat -n')
        finally:
            subprocess.run(['hdiutil', 'detach', device], check=True, stdout=subprocess.PIPE)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mac', action='store_true', help='Abbild unter macOS schreibgeschützt prüfen')
    args = parser.parse_args()
    require(KERNEL.is_file(), 'Zuerst ./build.sh ausführen')
    with tempfile.TemporaryDirectory(prefix='lumafs-test-') as name:
        image = Path(name) / 'disk.raw'
        with image.open('xb') as disk:
            disk.truncate(SIZE)
        boot(image, 'NEW', 'SAVED note bytes=0xb')
        raw = image.read_bytes()
        inspect(raw)
        boot(image, 'OPEN', 'READ PASS note bytes=0xb', cpu='cortex-a53')
        require(image.read_bytes() == raw, 'Lesender Neustart veränderte Daten')
        print('PERSISTENCE PASS | A72 speichern | A53 neu starten und lesen | 5 exFAT-Dateien')

        if args.mac:
            mac_check(image)

        import desktop
        previous = image
        image = previous.with_name('LumaFS-0.5.img')
        desktop.image(image, previous)
        require(image.read_bytes() == raw and image.stat().st_mode & 0o077 == 0,
                'Private Kopie beim Wechsel von 0.4 fehlt')
        boot(image, 'OPEN', 'READ PASS note bytes=0xb', tree='WRITE')
        extended = image.read_bytes()
        inspect_tree(extended)
        require(extended[STATE + 48:STATE + 56] == b'LUMAFS05', 'Erweiterungskennung')
        desktop.image(image, previous)
        require(previous.read_bytes() == raw, 'Altes Abbild verändert')
        print('MIGRATION PASS | separate private 0.5 image | 0.4 unchanged')
        boot(image, 'OPEN', 'READ PASS note bytes=0xb', cpu='cortex-a53', tree='READ')
        require(image.read_bytes() == extended, 'Lesender Neustart veränderte Dateien')
        print('FILES PASS | Upgrade, Verzeichnisbaum, Kopieren, Verschieben, Löschen und Neustart')
        if args.mac:
            mac_check(image, True)
        for offset in (STATE + 48, 0x804040, 0x808002, 0x80b000):
            damaged = bytearray(extended)
            damaged[offset] ^= 1
            unchanged(image, damaged)
        for offset, value in ((INDEX + 64 + 8, 2),  # Projekte unter dem eigenen Unterordner
                              (INDEX + 64 + 8, (1 << 64) - 1),
                              (INDEX + 64 + 24, 16),
                              (INDEX + 3 * 64 + 16, 4097),
                              (DATA + 52, (1 << 64) - 1)):
            damaged = bytearray(extended)
            struct.pack_into('<Q', damaged, offset, value)
            reseal(damaged)
            unchanged(image, damaged)
        print('FILES PROTECTION PASS | vier Defekte und fünf Strukturfehler bei korrekten Summen')

        # Nur ein einziges gesetztes Bit am Ende darf die Formatierung verhindern.
        unchanged(image, bytes(SIZE - 1) + b'\x01')
        unchanged(image, bytes(SIZE - 512))
        unchanged(image, raw, readonly=True)
        for offset in (106, 0x1ff000 + 386, 0x1ff000 + 384 + 66, 0x200008, 0x800000, NOTE, STATE, STATE + 8, SIZE - 1):
            damaged = bytearray(raw)
            damaged[offset] ^= 1
            unchanged(image, damaged)
        print('PROTECTION PASS | fremde Daten, falsche Größe, Schreibschutz und 9 Beschädigungen unverändert')


if __name__ == '__main__':
    main()
