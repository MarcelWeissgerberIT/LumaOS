"""Startparameter und Testdialoge für das virtuelle ARM64-Board."""
import json
import os
import platform
import re
from pathlib import Path
import select
import stat
import tempfile
import struct
import subprocess
import sys
import time

from locales.selection import LANGUAGES
from volume import KERNEL, emulator

GIB = 1 << 30
MAX_MODEL = 8 * GIB


def flag(at, value):
    return ['-device', f'loader,addr={at:#x},data={value:#x},data-len=8']


def blob(at, path):
    path = str(Path(path).absolute()).replace(',', ',,')
    return ['-device', f'loader,file={path},addr={at:#x},force-raw=on']


def wall_clock():
    """A read-only boot sample. The guest advances it with its own ARM counter."""
    stamp = int(time.time())
    local = time.localtime(stamp)
    return stamp, local.tm_gmtoff


def hvf_available(binary, ram=12288):
    """Probe the actual four-CPU board, without booting code or attaching user data."""
    if sys.platform != 'darwin' or platform.machine() != 'arm64':
        return False
    args = [binary, '-machine', 'virt,gic-version=3', '-accel', 'hvf',
            '-cpu', 'host', '-smp', '4', '-m', str(ram), '-nodefaults', '-nic', 'none',
            '-display', 'none', '-serial', 'none', '-monitor', 'none', '-S', '-qmp', 'stdio']
    commands = b'{"execute":"qmp_capabilities","id":1}\n{"execute":"quit","id":2}\n'
    try:
        result = subprocess.run(args, input=commands, stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL, timeout=5, check=True)
        replies = [json.loads(line) for line in result.stdout.splitlines()]
    except (OSError, ValueError, subprocess.SubprocessError):
        return False
    return all({'id': i, 'return': {}} in replies for i in (1, 2))


def machine(model=None, tokens=8, cpu='cortex-a72', kernel=KERNEL, tmp=None, cores=0, network=False,
            language='en', accel='tcg'):
    if accel not in ('tcg', 'hvf', 'auto'):
        raise ValueError('Unsupported accelerator. Choose auto, hvf or tcg.')
    if not kernel.is_file():
        raise ValueError('Kernel fehlt. Zuerst sh build.sh ausführen.')
    ram = 8192
    extra = []
    if model is not None:
        model = Path(model).resolve(strict=True)
        meta = model.stat()
        if not stat.S_ISREG(meta.st_mode) or not 512 <= meta.st_size <= MAX_MODEL:
            raise ValueError('GGUF erfordert eine reguläre Datei bis 8 GiB.')
        with model.open('rb') as stream:
            magic, version, tensors, fields = struct.unpack('<4sIQQ', stream.read(24))
        if magic != b'GGUF' or version != 3 or not tensors or not fields:
            raise ValueError('GGUF v3 in Little Endian erwartet.')
        if not 1 <= tokens <= 64:
            raise ValueError('Erlaubt sind 1 bis 64 neue Tokens.')
        # Der RAM beginnt bei 1 GiB. Bis 8 GiB bleibt das Layout unverändert.
        ram = max(ram, 7168 + ((meta.st_size + GIB - 1) // GIB) * 1024)
        # Volle Sektoren per VirtIO direkt in den Modellspeicher lesen.
        # Für den höchstens 511 Byte langen Rest genügt der QEMU-Lader.
        tail = meta.st_size % 512
        aligned = meta.st_size - tail
        file_node = {'driver': 'file', 'filename': str(model), 'read-only': True}
        device = {'driver': 'raw', 'size': aligned, 'node-name': 'weights',
                  'read-only': True, 'file': file_node}
        extra = (['-global', 'virtio-mmio.force-legacy=false', '-blockdev', json.dumps(device),
                  '-device', 'virtio-blk-device,drive=weights']
                 + flag(0xc300d000, meta.st_size) + flag(0xc300d008, tokens)
                 + flag(0xc300d010, tail))
        if tail:
            if tmp is None:
                raise ValueError('Privates Startverzeichnis für GGUF fehlt.')
            with model.open('rb') as src, tempfile.NamedTemporaryFile(dir=tmp, delete=False) as dst:
                last = Path(dst.name)
                src.seek(aligned)
                data = src.read(512)
                if len(data) != tail:
                    raise ValueError('GGUF während des Öffnens verändert.')
                dst.write(data)
            extra += blob(8 * GIB + aligned, last)
    stamp, offset = wall_clock()
    if 946684800 <= stamp < 253402300800 and -50400 <= offset <= 50400:
        extra += flag(0xc300d058, stamp) + flag(0xc300d060, 50400 + offset)
    if language not in LANGUAGES:
        raise ValueError('Unsupported LumaOS language')
    if language != 'en':
        extra += flag(0xc300d048, LANGUAGES.index(language))
    if cores not in (0, 1, 4):
        raise ValueError('Für den Decoder sind ein oder vier Kerne möglich.')
    if cores:
        extra += flag(0xc300d018, cores)
    if network:
        extra += ['-global', 'virtio-mmio.force-legacy=false',
                  '-netdev', 'user,id=internet,ipv6=off', '-device', 'virtio-net-device,netdev=internet']
    else:
        extra += ['-nic', 'none']
    # Reserve two privileged 2 GiB database arenas above the external GGUF.
    # Physical RAM in virt starts at 1 GiB. Keep the model placement fixed
    # and reserve only virtual memory here. QEMU faults pages in on use.
    ram += 4096
    # Some bare-metal ELF loaders omit the DTB if its padded image
    # would overlap the kernel. Pass the same MiB allocation as -m.
    extra += flag(0xc300d068, ram << 20)
    binary = emulator()
    board, backend = 'virt,gic-version=2', 'tcg,thread=multi'
    if accel != 'tcg' and hvf_available(binary, ram):
        # HVF needs GICv3 and the virtual timer. Keep the kernel and QEMU
        # in sync: a QEMU-only fallback would leave the wrong IRQ interface.
        board, backend, cpu = 'virt,gic-version=3', 'hvf', 'host'
        extra += flag(0xc300d070, 3)
    elif accel == 'hvf':
        raise ValueError('HVF requires Apple Silicon and a working QEMU HVF/GICv3 backend.')
    return [binary, '-machine', board, '-cpu', cpu,
            '-accel', backend, '-m', str(ram), '-smp', '4',
            '-nodefaults', '-monitor', 'none', '-kernel', str(kernel)] + extra


class GuestClosed(RuntimeError):
    """The VM closed its serial output before the requested marker."""


class Uart:
    def __init__(self, process):
        self.p = process
        self.pending = b''

    def send(self, data, seconds=60):
        """Eine Frist für die ganze Nachricht, auch nach Teilübertragungen.

        Diese Pipe hat nur einen Schreiber. Direkte, ungepufferte Zugriffe
        verhindern auch ein blockierendes flush beim Beenden des Gasts.
        Bei Abbruch kann ein Präfix angekommen sein, daher Sitzung beenden.
        """
        end = time.monotonic() + seconds
        fd = self.p.stdin.fileno()
        blocking = os.get_blocking(fd)
        try:
            if blocking:
                os.set_blocking(fd, False)
            with memoryview(data).cast('B') as payload:
                sent = 0
                while sent < len(payload):
                    if time.monotonic() >= end:
                        raise TimeoutError('Zeitlimit beim Senden an den Gast.')
                    try:
                        n = os.write(fd, payload[sent:])
                    except BlockingIOError:
                        left = max(0, end - time.monotonic())
                        if not select.select([], [fd], [], left)[1]:
                            raise TimeoutError('Zeitlimit beim Senden an den Gast.') from None
                        continue
                    if not n:
                        raise BrokenPipeError('Serielle Eingabe geschlossen.')
                    sent += n
        finally:
            if blocking:
                os.set_blocking(fd, True)

    def until(self, marker, seconds=60):
        end = None if seconds is None else time.monotonic() + seconds
        while marker not in self.pending:
            if b'UNLOCK DENIED' in self.pending or b'TRANSFER DENIED' in self.pending:
                raise ValueError('Gast hat den Vorgang abgewiesen. Kennwort und Laufwerk prüfen.')
            if b'FATAL ' in self.pending or b'BOOT ERROR' in self.pending:
                raise ValueError('Schwerer Fehler beim Start des Gasts.')
            # Die UART kann das Präfix getrennt vom Fehlercode liefern.
            fault = re.search(rb'FAIL code=(0x[0-9a-f]+)\r?\n', self.pending)
            if fault:
                raise ValueError('Kernel-Selbsttest fehlgeschlagen (' + fault[1].decode('ascii') + ').')
            wait = None if end is None else max(0, end - time.monotonic())
            if not select.select([self.p.stdout], [], [], wait)[0]:
                raise TimeoutError(f'Gast antwortet nicht vor {marker!r}')
            data = os.read(self.p.stdout.fileno(), 8192)
            if not data:
                raise GuestClosed(f'Unerwartetes Ende der seriellen Ausgabe vor {marker!r}')
            if len(self.pending) > 1024 * 1024:
                raise RuntimeError(f'Unerwartetes Ende der seriellen Ausgabe vor {marker!r}')
            self.pending += data
        line, _, self.pending = self.pending.partition(marker)
        return line + marker


def stop(p):
    if p.poll() is None:
        p.terminate()
    try:
        p.wait(timeout=5)
    except subprocess.TimeoutExpired:
        p.kill()
        p.wait()
    p.stdin.close()
    p.stdout.close()
