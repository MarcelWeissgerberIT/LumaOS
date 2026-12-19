"""Einen Fehler und eine Zeitüberschreitung eines EL0-Arbeitsthreads nachstellen.

Nur die temporäre Testkopie löst Fehler beim ersten Auftrag aus. Die normale
Firmware enthält weder diese Anweisungen noch besondere Testeingaben.
"""
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from boot import machine, stop, Uart
from test_gguf import sample


def instrument(tree):
    shutil.copytree(ROOT, tree, ignore=shutil.ignore_patterns(
        'build', '.*', '__pycache__', '*.img', '*.pyc', 'data', '*.gguf', '*.raw'))
    path = tree / 'llm/parallel.rs'
    code = path.read_text('utf-8')
    marker = '        let j = Job {'
    if code.count(marker) != 1:
        raise RuntimeError('Position des Arbeitsthreads unklar')
    # Erst nach dem Acquire. Alle vier CPUs sind jetzt für diese Matrix
    # zuständig. Beide Testprompts enthalten das bekannte Wort Kernel.
    probe = '''        if cpu == 2 && super::byte(DATA + 8) == 64 {
            unsafe { asm!("brk #0",options(nostack)); }
        }
        if cpu == 3 && super::byte(DATA + 8) == 35 {
            loop { unsafe { asm!("nop",options(nostack)); } }
        }
'''
    path.write_text(code.replace(marker, probe + marker), 'utf-8')
    subprocess.run(['sh', 'build.sh'], cwd=tree, check=True)


def check(uart, symbol):
    uart.send(b'e' + symbol + b'Kernel\rni')
    data = uart.until(b'\r\nFREE FRAMES=', 20) + uart.until(b'\r\n')
    match = re.search(rb'\r\nLM EMPTY\r\nLM STATS cores=0x4 rows=0x0,0x0,0x0,0x0 '
                      rb'ticks=(0x[0-9a-f]+) hz=(0x[0-9a-f]+)\r\nFREE FRAMES=0x7dfc\r\n$', data)
    if not match:
        raise RuntimeError(f'Fehler oder Seitenverlust. {data[-180:]!r}')
    ticks, hz = (int(s, 16) for s in match.groups())
    if not hz or (ticks >= 8 * hz) != (symbol == b'#'):
        raise RuntimeError('Unerwartete Dauer des Abbruchs')
    return ticks / hz


def test(image, cpu):
    command = machine(cpu=cpu, kernel=image, cores=4)
    proc = subprocess.Popen(command + ['-serial', 'stdio', '-display', 'none'],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = Uart(proc)
        uart.until(b'READY ')
        uart.until(b'release A/B')
        reference = sample(uart, 'Kernel', 4)
        for symbol in (b'@', b'#'):
            seconds = check(uart, symbol)
            result = sample(uart, 'Kernel', 4)
            if result.text != reference.text or result.rows != reference.rows:
                raise RuntimeError('Folgeanfrage inkonsistent')
            case = 'worker 2 trap' if symbol == b'@' else 'worker 3 timer'
            print(f'LM RECOVERY PASS | {cpu} | {case} | {seconds:.4f} s | 4 cores reused')
        uart.send(b'q')
        uart.until(b'PARKED')
    finally:
        stop(proc)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-lm-fault-') as name:
        target = Path(name) / 'Kernel'
        instrument(target)
        for cpu in ('cortex-a53', 'cortex-a72'):
            test(target / 'build/kernel.elf', cpu)
