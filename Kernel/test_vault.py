"""LumaFS 0.6 auf temporären Testlaufwerken. Keine Benutzerdateien."""
import argparse
import hashlib
import os
from pathlib import Path
import secrets
import selectors
import struct
import subprocess
import tempfile
import time

import boot
import test_persistence as legacy

MODE = 0x4c554d4156303601
SIZE = 256 << 20
META = 0x150000


def require(condition, reason):
    if not condition:
        raise SystemExit('FAIL ' + reason)


def run(image, key, actions, *markers, migrate=False, probe=0, cpu='cortex-a72', session=None):
    cmd = boot.machine(cpu=cpu) + [
        '-global', 'virtio-mmio.force-legacy=false', '-drive',
        'if=none,file=vault.raw,format=raw,id=disk,cache=writeback',
        '-device', 'virtio-blk-device,drive=disk', '-display', 'none', '-serial', 'stdio']
    cmd += boot.flag(0xc300c000, MODE) + boot.flag(0xc300c048, 1)
    if probe:
        cmd += boot.flag(0xc300c040, int(probe))
    if migrate:
        cmd += boot.flag(0xc300c038, 1) + boot.flag(0xc300b000, 1)
        cmd += boot.blob(0xe0000000, image.parent / 'disk.raw')
    log = bytearray()
    sent_key = False
    sent = False
    proc = subprocess.Popen(cmd, cwd=image.parent, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + 90
        with selectors.DefaultSelector() as sel:
            sel.register(proc.stdout, selectors.EVENT_READ)
            while time.monotonic() < deadline:
                if not sel.select(max(0, deadline - time.monotonic())):
                    break
                chunk = os.read(proc.stdout.fileno(), 8192)
                if not chunk:
                    break
                log.extend(chunk)
                if b'KEY READY\r\n' in log and not sent_key:
                    proc.stdin.write(key + (secrets.token_bytes(16) if session is None else session))
                    proc.stdin.flush()
                    sent_key = True
                if b'READY h help' in log and not sent:
                    proc.stdin.write(actions + b'q')
                    proc.stdin.flush()
                    sent = True
                if (len(log) > 262144 or b'FATAL ' in log or b'FAIL code=' in log
                        or b'PARKED' in log or b'UNLOCK DENIED' in log):
                    break
    finally:
        boot.stop(proc)
    text = log.decode('utf-8', errors='replace')
    denied = 'UNLOCK DENIED' in markers
    complete = ('UNLOCK DENIED' in text and not sent) if denied else (
        sent and 'UNLOCK PASS' in text and 'PARKED' in text)
    require(sent_key and complete and all(marker in text for marker in markers),
            f'Erwartet {markers!r}\n{text[-2500:]}')
    return text


def digest(path):
    s = hashlib.sha256()
    with path.open('rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            s.update(chunk)
    return s.digest()


def toggle(path, offset):
    with path.open('r+b') as f:
        f.seek(offset)
        c = f.read(1)[0]
        f.seek(offset)
        f.write(bytes([c ^ 1]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--large', action='store_true', help='Zusätzlich 120 MiB schreiben, kopieren und erneut lesen')
    args = parser.parse_args()
    key = secrets.token_bytes(32)
    with tempfile.TemporaryDirectory(prefix='luma-vault-') as name:
        image = Path(name) / 'vault.raw'
        with image.open('xb') as disk:
            disk.truncate(SIZE)
        run(image, key, b'k', 'STORAGE NEW', 'VAULT WRITE PASS', probe=True)
        print('VAULT WRITE PASS | 3145851 Bytes, Teiländerung über Blockgrenze, Kopie')
        # Einen Abbruch nach den Metadaten, vor dem letzten Sektor nachbilden.
        # Grundlage ist die private Kopie der noch aktiven Generation.
        previous = image.parent / 'before.raw'
        with image.open('rb') as f, previous.open('xb') as dst:
            dst.write(f.read(16 << 20))
            dst.truncate(SIZE)
        run(image, key, b'p', 'STORAGE OPEN', 'STORAGE SAVED')
        with image.open('rb') as src, previous.open('r+b') as dst:
            slot = struct.unpack_from('<Q', src.read(512), 8)[0]
            src.seek((slot + 1) << 21)
            dst.seek((slot + 1) << 21)
            dst.write(src.read(META))
        previous.replace(image)
        run(image, key, b'kp', 'STORAGE OPEN', 'VAULT READ PASS', 'STORAGE SAVED', probe=True)
        print('VAULT COMMIT PASS | Abbruch vor Veröffentlichung, bisherige Generation erneut geöffnet')
        initial = digest(image)
        run(image, key, b'pk', 'STORAGE OPEN', 'STORAGE READ PASS', 'VAULT READ PASS',
            cpu='cortex-a53', probe=True)
        require(initial == digest(image), 'Lesender Neustart veränderte Daten')
        with image.open('rb') as f:
            raw = f.read(16 << 20)  # Testbaum befindet sich vollständig in diesem Präfix
        require(raw[:8] == b'LVAULT06', 'Falsche Kennung')
        slot = struct.unpack_from('<Q', raw, 8)[0]
        require(slot in (0, 1), 'Fehlende Generation')
        for s in (b'Privat', b'GrosseDatei.bin', b'LumaOS 0.4\n', b'AcrossBoundary!!', key):
            require(s not in raw, 'Klartext auf Laufwerk entdeckt')
        print('VAULT READ PASS | Neustart mit A53, Inhalt und Datenträger geprüft')
        run(image, secrets.token_bytes(32), b'k', 'STORAGE DENIED', 'UNLOCK DENIED')
        require(initial == digest(image), 'Schreiben bei falschem Schlüssel')
        run(image, key, b'k', 'STORAGE DENIED', 'UNLOCK DENIED', session=raw[16:32])
        require(initial == digest(image), 'Schreiben bei wiederholtem Sitzungswert')
        for offset in (8, 24, 496, ((slot + 1) << 21) + 32):
            toggle(image, offset)
            run(image, key, b'k', 'STORAGE DENIED', 'UNLOCK DENIED')
            toggle(image, offset)
            require(initial == digest(image), 'Geänderte Metadaten überschrieben')
        # Der erste Ersatzblock der Teiländerung liegt hinter 49 ursprünglichen Blöcken.
        offset = (6 << 20) + (49 << 16) + 1103
        toggle(image, offset)
        run(image, key, b'k', 'STORAGE OPEN', 'VAULT DATA DENIED', 'STORAGE DENIED')
        toggle(image, offset)
        require(initial == digest(image), 'Beschädigte Datei überschrieben')
        print('VAULT PROTECTION PASS | falscher Schlüssel, Generation, Nonce, Tag, Metadaten, Daten')
        image.unlink()
        with image.open('xb') as disk:
            disk.truncate(SIZE)
        toggle(image, SIZE - 1)
        damaged = digest(image)
        run(image, key, b'k', 'STORAGE DENIED', 'UNLOCK DENIED')
        require(digest(image) == damaged, 'Fremder Datenträger verändert')
        toggle(image, SIZE - 1)
        blank = digest(image)

        old = image.parent / 'disk.raw'
        with old.open('xb') as disk:
            disk.truncate(legacy.SIZE)
        legacy.boot(old, 'NEW', 'SAVED note bytes=0xb')
        legacy.boot(old, 'OPEN', 'READ PASS note bytes=0xb', tree='WRITE')
        original = digest(old)
        toggle(old, legacy.INDEX + 64)
        run(image, key, b'k', 'STORAGE DENIED', 'UNLOCK DENIED', migrate=True)
        require(digest(image) == blank, 'Fehlerhafter Import schrieb Daten')
        toggle(old, legacy.INDEX + 64)
        run(image, key, b'pz', 'VAULT IMPORT PASS', 'STORAGE READ PASS', 'FILES READ PASS',
            migrate=True)
        require(digest(old) == original, 'Altes Abbild verändert')
        run(image, key, b'p', 'STORAGE OPEN', 'STORAGE READ PASS')
        print('VAULT IMPORT PASS | 0.5-Notiz, Unterordner, Texte und leere Datei')
        if args.large:
            image.unlink()
            with image.open('xb') as disk:
                disk.truncate(SIZE)
            run(image, key, b'k', 'STORAGE NEW', 'VAULT WRITE PASS bytes=125829120', probe=2)
            before = digest(image)
            run(image, key, b'k', 'STORAGE OPEN', 'VAULT READ PASS bytes=125829120',
                probe=2, cpu='cortex-a53')
            require(before == digest(image), 'Lesender Neustart veränderte große Datei')
            print('VAULT LARGE PASS | 120 MiB, Kopie, Teiländerung, Platzgrenze, Lesetest nach Neustart')


if __name__ == '__main__':
    main()
