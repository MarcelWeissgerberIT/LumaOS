"""EL0-Speicherprüfung auf zwei QEMU-CPUs, nur mit temporärem LumaFS.

Nach sh build.sh in Kernel mit python3 -B linux/test_memory.py ausführen.
Die Testdatei läuft ausschließlich im Gast. Der Starter liefert AT_RANDOM
über seinen regulären Zufallsvorrat. Kein Test gibt die Zufallsbytes aus.
"""
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT))
import app_launch
import boot
import launch


def linker():
    if os.environ.get('LLD'):
        return os.environ['LLD']
    compiler = os.environ.get('RUSTC')
    if not compiler and shutil.which('rustup'):
        compiler = subprocess.check_output(
            ['rustup', 'which', '--toolchain', 'nightly-2025-03-01', 'rustc'], text=True
        ).strip()
    version = subprocess.check_output([compiler or 'rustc', '-vV'], text=True)
    host = next(line[6:] for line in version.splitlines() if line.startswith('host: '))
    root = subprocess.check_output([compiler or 'rustc', '--print', 'sysroot'], text=True)
    return Path(root.strip()) / 'lib/rustlib' / host / 'bin/rust-lld'


def build(tmp):
    probe = tmp / 'speicher'
    obj = tmp / 'probe.o'
    subprocess.run([os.environ.get('CLANG') or 'clang', '-target', 'aarch64-linux-gnu',
                    '-c', HERE / 'memory_probe.S', '-o', obj], check=True)
    subprocess.run([linker(), '-flavor', 'gnu', '-m', 'aarch64elf', '-static',
                    '--no-dynamic-linker', '--no-undefined', '--fatal-warnings',
                    '-z', 'max-page-size=4096', '-z', 'relro', '-T', HERE / 'memory_probe.ld',
                    obj, '-o', probe], check=True)
    return probe


def require(ok, label):
    if not ok:
        raise RuntimeError(label)


# ESR und FAR der jeweiligen Instruktion. Untere sechs Bits des ESR
# unterscheiden Übersetzungsfehler (6/7) von fehlenden Rechten (14/15).
# Der anonyme Testbereich liegt beim frischen Prozess am Beginn des mmap-Pools.
CASES = (
    ('g', 'GIC-Alias',      0x9200000e, 0x4fe00000),
    ('u', 'UART-Alias',     0x9200000e, 0x4fc00018),
    ('x', 'RX schreiben',   0x9200004f, 0x08000000),
    ('d', 'RW ausführen',   0x8200000f, 0x0a001000),
    ('r', 'RELRO',          0x9200004f, 0x0a000000),
    ('s', 'Stackgrenze',    0x92000006, 0x3fdffff8),
    ('n', 'PROT_NONE',      0x92000007, 0x22000000),
    ('p', 'RW zu RO',       0x9200004f, 0x22200000),
    ('m', 'munmap',         0x92000007, 0x22200000),
)
TRAP = re.compile(rb'APP TRAP ESR=(0x[0-9a-f]+) ELR=(0x[0-9a-f]+) FAR=(0x[0-9a-f]+)')


def invoke(uart, name, case):
    uart.send(f'start {name} {case}\r'.encode('ascii'))
    answer = uart.until(b'Apps > ', 20)
    require(b'| BEREIT\r\n' in answer, f'Vorprüfung nicht erreicht ({case})')
    return answer


def fresh(uart):
    result = invoke(uart, 'frisch', 'a')
    require(b'Exit 0x2a\r\n' in result and not TRAP.search(result),
            'Neuer Prozess hat den Zustandstest nicht bestanden')


def suite(uart):
    uart.until(b'READY h help')
    uart.send(b'i')
    uart.until(b'FREE FRAMES=')
    before = int(uart.until(b'\r\n'), 16)
    uart.send(b'A')
    uart.until(b'Apps > ')
    fresh(uart)
    for case, label, expected, address in CASES:
        result = invoke(uart, 'speicher', case)
        trap = TRAP.search(result)
        require(trap and b'Ausnahme' in result, f'{label} war nicht gesperrt')
        esr, pc, far = (int(value, 16) for value in trap.groups())
        require(esr == expected, f'{label} ergab ESR {esr:#x}, erwartet {expected:#x}')
        require(far == address, f'{label} an falscher Adresse {far:#x}')
        require(pc == far if esr >> 26 == 0x20 else 0x08000000 <= pc < 0x08001000,
                f'{label} an falschem Programmzähler')
        fresh(uart)
    require(b'Zeitlimit' in invoke(uart, 'speicher', 't'), 'Timer-IRQ fehlt')
    fresh(uart)
    uart.send(b'ende\ri')
    uart.until(b'FREE FRAMES=')
    require(int(uart.until(b'\r\n'), 16) == before, 'Freie Seiten nach Neustart abweichend')


def main(tmp):
    require(boot.KERNEL.is_file(), 'Zuerst sh build.sh ausführen.')
    probe = build(tmp)
    disk = tmp / 'test.img'
    password = secrets.token_hex(18)
    # Zwei getrennte Pakete mit derselben Messlogik. Dieselben VAs und
    # dieselbe ASID erzwingen den Test auf veraltete Übersetzungen.
    for name in ('speicher', 'frisch'):
        options = launch.options(True).parse_args(['--install-app', str(probe), '--name', name])
        launch.start(options, disk, lambda _: password)
    with launch.volume(disk, lambda _: password) as (actual, key, _, _):
        for cpu in ('cortex-a53', 'cortex-a72'):
            args = boot.machine(cpu=cpu, tmp=tmp, language='de') + ['-display', 'none'] + launch.drive(actual)
            args += boot.flag(0xcf009000, 1)  # ESR, ELR und FAR bei den erwarteten Fehlern
            require('-netdev' not in args, 'Die Speicherprüfung benötigt kein Netzwerk')
            with app_launch.diagnostics(tmp) as log:
                with launch.running(args, tmp, key, stderr=log) as uart:
                    suite(uart)
            print(f'APP MEMORY PASS | {cpu} | traps={len(CASES)} aliases W^X RELRO mmap '
                  'mprotect munmap stack TLS SIMD AT_RANDOM timer restart frames')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-memory-') as name:
        main(Path(name))
