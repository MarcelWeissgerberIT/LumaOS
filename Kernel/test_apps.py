"""Installieren, erneut booten, ausführen und entfernen. Ausschließlich Wegwerfvolumes."""
import contextlib
import io
import os
from pathlib import Path
import secrets
import struct
import subprocess
import tempfile

import app_launch
import boot
import launch
from locales import compile as texts

ROOT = Path(__file__).resolve().parent
SAMPLES = ROOT / 'build/linux'


def require(ok, label):
    if not ok:
        raise RuntimeError(label)


def build(tmp):
    subprocess.run(['sh', 'linux/examples/build.sh'], cwd=ROOT, check=True)
    compiler = os.environ.get('RUSTC', 'rustc')
    if 'LLD' not in os.environ:
        if 'RUSTC' not in os.environ:
            import shutil
            if shutil.which('rustup'):
                compiler = subprocess.check_output(
                    ['rustup', 'which', '--toolchain', 'nightly-2025-03-01', 'rustc'], text=True).strip()
        host = next(line[6:] for line in subprocess.check_output(
            [compiler, '-vV'], text=True).splitlines() if line.startswith('host: '))
        sysroot = subprocess.check_output([compiler, '--print', 'sysroot'], text=True).strip()
        lld = Path(sysroot) / 'lib/rustlib' / host / 'bin/rust-lld'
    else:
        lld = os.environ['LLD']
    subprocess.run([os.environ.get('CLANG', 'clang'), '-target', 'aarch64-linux-gnu',
                    '-c', ROOT / 'linux/probe.S', '-o', tmp / 'probe.o'], check=True)
    subprocess.run([lld, '-flavor', 'gnu', '-m', 'aarch64elf', '-static', '-z', 'norelro',
                    '-z', 'max-page-size=4096', '-z', 'separate-code', '-z', 'noexecstack',
                    '--no-dynamic-linker', '-e', '_start', tmp / 'probe.o', '-o', tmp / 'probe'], check=True)


def run(tmp):
    build(tmp)
    disk = tmp / 'test.img'
    password = secrets.token_hex(18)
    parser = launch.options(True)

    def cli(*args):
        opts = parser.parse_args(['--language', 'de'] + [str(arg) for arg in args])
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = launch.start(opts, disk, lambda _: password)
        return code, out.getvalue(), err.getvalue()

    def rejected(reason, *args):
        try:
            cli(*args)
        except ValueError as exc:
            require(reason in str(exc), f'Falscher Fehler bei {args[0]}: {exc}')
        else:
            raise RuntimeError('Ablehnung fehlt bei ' + args[0])

    rejected('offline', '--network', '--install-app', SAMPLES / 'echo')
    rejected('Noch kein LumaFS', '--list-apps')
    rejected('App-Name', '--install-app', SAMPLES / 'echo', '--name', '../echo')
    bad = tmp / 'defekt'
    malformed = bytearray((SAMPLES / 'echo').read_bytes())
    # Die Rechte des ausführbaren Segments um das Schreibrecht erweitern.
    for i in range(struct.unpack_from('<H', malformed, 56)[0]):
        pos = 64 + i * 56
        if struct.unpack_from('<II', malformed, pos) == (1, 5):
            struct.pack_into('<I', malformed, pos + 4, 7)
            break
    bad.write_bytes(malformed)
    rejected(app_launch.REASONS[7], '--install-app', bad)
    require(not disk.exists(), 'Ungültiges Programm hat ein neues Laufwerk veröffentlicht')
    for path in (SAMPLES / 'echo', SAMPLES / 'summe', tmp / 'probe'):
        cli('--install-app', path)
    rejected(app_launch.REASONS[264], '--install-app', SAMPLES / 'echo', '--name', 'summe')
    require(cli('--list-apps') == (0, 'echo\nsumme\nprobe\n', ''), 'App-Liste nach Neustart')
    require(cli('--run-app', 'summe', '17', '25') == (0, '42\n', ''), 'Addition')
    require(cli('--run-app', 'echo', 'Hallo', 'LumaOS') == (0, 'Hallo\nLumaOS\n', ''), 'Argumente')
    require(cli('--run-app', 'echo', '--version') == (0, '--version\n', ''), 'App-Option')
    require(cli('--run-app', 'summe', '18446744073709551615', '1') ==
            (3, '', 'Summe oder Zahl zu gross fuer u64\n'), 'Überlauf und stderr')
    for language in ('zh', 'fr', 'it', 'fi'):
        wanted = texts.catalog(texts.ROOT / language / 'summe.json')['OVERFLOW'].decode()
        require(cli('--language', language, '--run-app', 'summe', '18446744073709551615', '1') ==
                (3, '', wanted), 'ELF locale ' + language)
    require(cli('--run-app', 'probe', 'ok') == (42, 'ABCD\\x1b!\n', ''), 'Writev und ESC')
    print('APP INSTALL PASS | ARM64 ELF, restart, argv, BSS, stderr, status, no overwrite, W^X')

    with launch.volume(disk, lambda _: password) as (actual, key, _, _):
        for cpu in ('cortex-a53', 'cortex-a72'):
            args = boot.machine(cpu=cpu, tmp=tmp, language='de') + ['-display', 'none'] + launch.drive(actual)
            require('-netdev' not in args, 'Netz im Test aktiviert')
            with launch.running(args, tmp, key) as uart:
                uart.until(b'READY h help')
                uart.send(b'i')
                uart.until(b'FREE FRAMES=0x7dfc')
                uart.send(b'ZA')
                uart.until(b'LANG zh')
                uart.until('应用 > '.encode())
                uart.send(b'summe 18446744073709551615 1\r')
                reply = uart.until('应用 > '.encode())
                require('超出' in reply.decode('utf-8'), 'UTF-8 in app console')
                uart.send(b'exit\rD')
                uart.until(b'LANG de')
                uart.send(b'A')
                uart.until(b'Apps > ')
                for arg, expected in [('t', b'Zeitlimit'), ('s', b'Kernel gestoppt'),
                                      ('n', b'Kernel gestoppt'), ('f', b'Ausnahme'),
                                      ('ok', b'| ABCD?!\r\nExit 0x2a')]:
                    uart.send(b'start probe ' + arg.encode() + b'\r')
                    response = uart.until(b'Apps > ', 15)
                    require(expected in response and b'\x1b' not in response, f'{arg} {response!r}')
                for _ in range(2):
                    uart.send(b'probe home\r')
                    require(b'\r\nOK\r\n' in uart.until(b'Apps > '), 'Privater Ordner oder SIGILL')
                uart.send(b'start summe  1  2 3\r')
                require(b'| 6\r\nOK' in uart.until(b'Apps > '), 'Neustart im selben Adressraumplatz')
                uart.send(b'ende\ri')
                uart.until(b'FREE FRAMES=0x7dfc')
            print(f'APP ABI PASS | {cpu} | auxv, NEON, writev, ENOSYS, timeout, trap, limits, frames, private home, SIGILL')

    cli('--remove-app', 'summe')
    rejected(app_launch.REASONS[261], '--run-app', 'summe')
    # Auch ein regulär importiertes ELF wird nicht allein durch Umbenennen ausführbar.
    cli('--import-file', SAMPLES / 'summe', '--name', 'Programme/summe.lx')
    rejected(app_launch.REASONS[263], '--run-app', 'summe')
    rejected(app_launch.REASONS[263], '--remove-app', 'summe')
    require(cli('--list-apps') == (0, 'echo\nprobe\n', ''), 'Fremddatei im App-Verzeichnis')
    print('APP REMOVE PASS | no stale launch, raw imports ignored, unrelated files preserved')
    copy = tmp / 'copy.lx'
    cli('--export-file', 'Programme/echo.lx', '--to', copy)
    require(copy.read_bytes()[32:] == (SAMPLES / 'echo').read_bytes(), 'ELF wurde verändert')
    cli('--remove-app', 'echo')
    cli('--import-file', copy, '--name', 'Programme/ECHO.LX')
    require('echo' in cli('--list-apps')[1].splitlines(), 'Paket mit Großschreibung fehlt')
    require(cli('--run-app', 'echo', 'Test') == (0, 'Test\n', ''), 'Start nach Import')
    cli('--remove-app', 'echo')
    damaged = bytearray(copy.read_bytes())
    damaged[32] = 0
    copy.write_bytes(damaged)
    cli('--import-file', copy, '--name', 'Programme/echo.lx')
    rejected(app_launch.REASONS[263], '--run-app', 'echo')
    print('APP COPY PASS | unchanged ELF, uppercase path, damaged ELF refused at launch')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-apps-') as name:
        run(Path(name))
