#!/usr/bin/env python3
"""LumaFS direkt aus dem Gast-RAM exportieren oder eine Kopie im Gast prüfen.

    python3 volume.py export build/LumaFS.img
    python3 volume.py check build/LumaFS.img

QEMU erhält keine Laufwerke und keine Netzwerkkarte. Das Abbild wird als
reine Daten in einen privaten Gast geladen. Die Prüfung umfasst das vom
LumaOS-Kernel unterstützte Profil, keine allgemeine exFAT-Reparatur.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parent
KERNEL = ROOT / 'build' / 'kernel.elf'
BASE = 0xc0000000
SIZE = 32 * 1024 * 1024
FLAG = BASE + SIZE


def emulator():
    name = os.environ.get('QEMU') or 'qemu-system-aarch64'
    executable = shutil.which(name)
    if not executable:
        raise RuntimeError('qemu-system-aarch64 fehlt. QEMU kann auf die Programmdatei zeigen.')
    return str(Path(executable).resolve())


def copy_input(path, target):
    # Keine Geräte, Pipes oder Verzeichnisse als Quelle akzeptieren.
    info = path.stat()
    if not stat.S_ISREG(info.st_mode) or info.st_size != SIZE:
        raise RuntimeError(f'{path} muss eine reguläre Datei mit genau {SIZE} Bytes sein.')
    fd = os.open(path, os.O_RDONLY | os.O_NONBLOCK)
    with os.fdopen(fd, 'rb') as src, target.open('xb') as dst:
        if not os.path.samestat(info, os.fstat(src.fileno())):
            raise RuntimeError('Die Eingabedatei wurde beim Öffnen ersetzt.')
        remaining = SIZE
        while remaining:
            chunk = src.read(min(remaining, 1024 * 1024))
            if not chunk:
                raise RuntimeError('Das Abbild wurde beim Kopieren verkürzt.')
            dst.write(chunk)
            remaining -= len(chunk)
        if src.read(1):
            raise RuntimeError('Das Abbild wurde beim Kopieren vergrößert.')


def wait_ready(process, uart, checking):
    """Erst die passende Kernelbestätigung und anschließend READY akzeptieren."""
    deadline = time.monotonic() + 45
    expected = 'LUMAFS IMPORT PASS' if checking else 'LUMAFS PASS'
    seen = ''
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f'QEMU endete vor READY (Status {process.returncode}).')
        if uart.exists():
            if uart.stat().st_size > 256 * 1024:
                raise RuntimeError('Unerwartet umfangreiches Bootprotokoll.')
            log = uart.read_bytes().decode('utf-8', errors='replace')
            for line in log.split('\n')[:-1]:
                line = line.rstrip('\r')
                if line.startswith(('LUMAFS IMPORT DENIED', 'FAIL ', 'FATAL ', 'BOOT ERROR')):
                    raise RuntimeError(line)
                if line == expected or line.startswith(expected + ' '):
                    seen = line
                if line == 'READY' or line.startswith('READY '):
                    if not seen:
                        raise RuntimeError(f'Kernel erreichte READY ohne {expected}.')
                    return seen
        time.sleep(0.02)
    raise RuntimeError(f'Zeitüberschreitung beim Warten auf {expected} und READY.')


def finish_qmp(process, export, timeout=30):
    # QMP läuft ausschließlich über die beiden anonymen Pipes dieses Prozesses.
    # Der private Arbeitsordner vermeidet Dateipfade des Benutzers in QEMU-
    # Optionen und erlaubt ein konsistentes Abbild nach dem Stoppen aller vCPUs.
    commands = [('qmp_capabilities', {})]
    if export:
        commands += [('stop', {}), ('pmemsave', {
            'val': BASE, 'size': SIZE, 'filename': 'volume.img',
        })]
    commands.append(('quit', {}))
    data = b''.join(json.dumps({'execute': name, 'arguments': args, 'id': name}).encode() + b'\n'
                    for name, args in commands)
    out, _ = process.communicate(data, timeout=timeout)
    replies = {}
    for raw in out.splitlines():
        obj = json.loads(raw)
        if 'error' in obj:
            raise RuntimeError(f"QMP {obj.get('id', '')} meldet {obj['error'].get('desc')}")
        if 'id' in obj and 'return' in obj:
            replies[obj['id']] = obj['return']
    for name, _ in commands:
        if name not in replies:
            raise RuntimeError(f'QMP hat {name} nicht bestätigt.')
    if process.returncode:
        raise RuntimeError(f'QEMU endete mit Status {process.returncode}.')


def run_guest(directory, checking):
    if not KERNEL.is_file():
        raise RuntimeError(f'{KERNEL} fehlt. Zuerst ./build.sh ausführen.')
    args = [emulator(), '-machine', 'virt,gic-version=2', '-accel', 'tcg,thread=multi',
            '-cpu', 'cortex-a72', '-m', '8192', '-smp', '4',
            '-display', 'none', '-nodefaults', '-monitor', 'none', '-nic', 'none',
            '-serial', 'file:uart.log', '-qmp', 'stdio', '-kernel', str(KERNEL)]
    if checking:
        args += ['-device', f'loader,file=volume.img,addr={BASE:#x},force-raw=on',
                 '-device', f'loader,addr={FLAG:#x},data=1,data-len=8']
    with (directory / 'qemu.log').open('w+b') as err:
        proc = subprocess.Popen(args, cwd=directory, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                stderr=err)
        try:
            try:
                confirmation = wait_ready(proc, directory / 'uart.log', checking)
            except RuntimeError:
                # Auch ein abgelehntes Abbild beendet den Gast geordnet.
                if proc.poll() is None:
                    try:
                        finish_qmp(proc, export=False, timeout=3)
                    except (OSError, RuntimeError, subprocess.TimeoutExpired, ValueError):
                        pass  # Der finally-Block beendet einen blockierten Gast.
                raise
            finish_qmp(proc, export=not checking)
            return confirmation
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
            if sys.exc_info()[0]:
                err.seek(0)
                details = err.read(4096).decode(errors='replace').strip()
                if details:
                    print(details, file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    actions = parser.add_subparsers(dest='operation', required=True)
    export = actions.add_parser('export', help='32 MiB Gast-RAM in eine Datei schreiben')
    export.add_argument('image', type=Path)
    export.add_argument('--force', action='store_true', help='vorhandene Abbilddatei ersetzen')
    check = actions.add_parser('check', help='Kopie eines 32-MiB-Abbilds in LumaOS prüfen')
    check.add_argument('image', type=Path)
    args = parser.parse_args()
    path = args.image.expanduser().absolute()
    checking = args.operation == 'check'
    if not checking and os.path.lexists(path):
        if not args.force:
            raise RuntimeError(f'{path} existiert bereits. Zum Ersetzen --force verwenden.')
        if path.is_symlink() or not path.is_file() or path.resolve() in (KERNEL, Path(__file__).resolve()):
            raise RuntimeError('Das Ziel muss eine reguläre Abbilddatei sein.')

    # Beim Export auf demselben Dateisystem arbeiten. Erst nach gültiger
    # QMP-Antwort und Größenprüfung wird das fertige Abbild sichtbar.
    with tempfile.TemporaryDirectory(prefix='.lumafs-', dir=None if checking else path.parent) as tmp:
        directory = Path(tmp)
        local = directory / 'volume.img'
        if checking:
            copy_input(path, local)
        confirmation = run_guest(directory, checking)
        if not checking:
            if not local.is_file() or local.stat().st_size != SIZE:
                raise RuntimeError('QEMU hat kein vollständiges 32-MiB-Abbild geliefert.')
            if args.force:
                os.replace(local, path)
            else:
                os.link(local, path)  # atomar, auch bei zwischenzeitlich angelegter Datei
        print(confirmation)
        print(f"{'CHECK' if checking else 'EXPORT'} PASS | {SIZE} Bytes | {path}")


if __name__ == '__main__':
    try:
        main()
    except (OSError, RuntimeError, subprocess.TimeoutExpired, ValueError) as error:
        raise SystemExit(f'FAIL {error}') from error
    except KeyboardInterrupt:
        raise SystemExit('Abgebrochen.') from None
