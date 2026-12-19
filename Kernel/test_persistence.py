"""LumaFS 0.4 mit getrennten QEMU-Starts und temporären Rohabbildern testen."""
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
SAMPLE = b'LumaOS 0.4\n'


def require(ok, message):
    if not ok:
        raise SystemExit('FAIL ' + message)


def boot(image, mode, result, cpu='cortex-a72', readonly=False):
    """Nur die private, selbst erzeugte Datei im temporären Verzeichnis anschließen."""
    name = os.environ.get('QEMU') or 'qemu-system-aarch64'
    qemu = shutil.which(name)
    require(qemu, 'QEMU fehlt')
    drive = 'if=none,file=disk.raw,format=raw,id=disk,cache=writeback'
    if readonly:
        drive += ',readonly=on'
    cmd = [str(Path(qemu).resolve()), '-machine', 'virt,gic-version=2',
           '-accel', 'tcg,thread=multi', '-cpu', cpu, '-m', '8192', '-smp', '4',
           '-global', 'virtio-mmio.force-legacy=false', '-drive', drive,
           '-device', 'virtio-blk-device,drive=disk', '-display', 'none',
           '-nodefaults', '-monitor', 'none', '-serial', 'stdio', '-nic', 'none',
           '-kernel', str(KERNEL)]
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
                    proc.stdin.write(b'pq')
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
    lines = [line for line in text.splitlines() if line.startswith('STORAGE ')]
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
                      'README.TXT': (0x801000, 140), 'NOTE.TXT': (NOTE, len(SAMPLE)),
                      'LUMA.SYS': (STATE, 512)}, 'Dateiliste ' + str(files))
    require(raw[NOTE:NOTE + len(SAMPLE)] == SAMPLE and not any(raw[NOTE+len(SAMPLE):STATE]),
            'Text oder unbenutzter Rest der Notiz')
    require(raw[STATE:STATE+8] == b'LUMAST04' and not raw[106] and not raw[107],
            'Kennung oder VolumeDirty')


def unchanged(image, raw, readonly=False):
    image.write_bytes(raw)
    boot(image, 'DENIED', 'OFFLINE', readonly=readonly)
    require(image.read_bytes() == raw, 'Abgewiesener Datenträger verändert')


def mac_check(image):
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
                require((folder / 'NOTE.TXT').read_bytes() == SAMPLE, 'Notizinhalt unter macOS')
                require((folder / 'LUMA.SYS').read_bytes()[:8] == b'LUMAST04', 'Kennung unter macOS')
                print('MAC PASS | NOTE.TXT und LUMA.SYS schreibgeschützt gelesen')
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

        # Nur ein einziges gesetztes Bit am Ende darf die Formatierung verhindern.
        unchanged(image, bytes(SIZE - 1) + b'\x01')
        unchanged(image, bytes(SIZE - 512))
        unchanged(image, raw, readonly=True)
        for offset in (106, 0x1ff000 + 386, 0x200008, 0x800000, NOTE, STATE + 8, SIZE - 1):
            damaged = bytearray(raw)
            damaged[offset] ^= 1
            unchanged(image, damaged)
        print('PROTECTION PASS | fremde Daten, falsche Größe, Schreibschutz und 7 Beschädigungen unverändert')


if __name__ == '__main__':
    main()
