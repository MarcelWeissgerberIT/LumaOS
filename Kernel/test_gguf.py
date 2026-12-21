"""Ein lokales Modell und die Arbeitsteilung auf dem virtuellen ARM-Board prüfen."""
import argparse
from pathlib import Path
import re
import subprocess
import tempfile
import time
from typing import NamedTuple

from boot import machine, stop, Uart


class Sample(NamedTuple):
    text: str
    rows: tuple
    ticks: int
    hz: int
    wall_ns: int

    @property
    def ms(self):
        return 1000 * self.ticks / self.hz


def sample(uart, prompt, cores):
    start = time.monotonic_ns()
    uart.send(b'e' + prompt.encode('ascii') + b'\rni')
    data = uart.until(b'\r\nFREE FRAMES=', 640) + uart.until(b'\r\n')
    elapsed = time.monotonic_ns() - start
    if not data.endswith(b'FREE FRAMES=0x7dfc\r\n'):
        raise RuntimeError('Seitenbestand nach der Generierung falsch')
    found = re.search(rb'\r\nLM TEXT ([ -~]+)\r\nLM STATS cores=(0x[14]) '
                      rb'rows=(0x[0-9a-f]+(?:,0x[0-9a-f]+){3}) '
                      rb'ticks=(0x[0-9a-f]+) hz=(0x[0-9a-f]+)\r\nFREE FRAMES=', data)
    if not found:
        raise RuntimeError(f'Keine vollständige Generierung. {data[-180:]!r}')
    text, active, values, ticks, hz = found.groups()
    rows = tuple(int(v, 16) for v in values.split(b','))
    if int(active, 16) != cores or min(rows[:cores]) <= 0 or any(rows[cores:]):
        raise RuntimeError(f'Unerwartete Mitarbeit der Kerne. {rows}')
    if not int(ticks, 16) or not int(hz, 16):
        raise RuntimeError('Ungültiger Timerstand')
    return Sample(text.decode('ascii'), rows, int(ticks, 16), int(hz, 16), elapsed)


def infer(args, cores, runs=1, warmup=0, *, language='en'):
    if not 0 < len(args.prompt) <= 128 or any(not 32 <= ord(c) <= 126 for c in args.prompt):
        raise SystemExit('1 bis 128 druckbare ASCII-Zeichen erwartet')
    with tempfile.TemporaryDirectory(prefix='luma-gguf-') as name:
        command = machine(args.model, args.tokens, args.cpu, tmp=Path(name), cores=cores,
                          language=language)
        proc = subprocess.Popen(command + ['-serial', 'stdio', '-display', 'none'],
                                stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        try:
            uart = Uart(proc)
            if args.model is not None:
                uart.until(b'GGUF READY read-only bytes=', 180)
            uart.until(b'READY ')
            uart.until(b'release A/B')
            readings = [sample(uart, args.prompt, cores) for _ in range(warmup+runs)]
            uart.send(b'q')
            uart.until(b'PARKED')
            for item in readings:
                if args.expect is not None and item.text.strip() != args.expect:
                    raise RuntimeError(f'Abweichung {item.text!r}')
                if item.text != readings[0].text or item.rows != readings[0].rows:
                    raise RuntimeError('Wiederholung inkonsistent')
            return readings[warmup:]
        finally:
            stop(proc)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('model', type=Path)
    parser.add_argument('prompt')
    parser.add_argument('--expect')
    parser.add_argument('--tokens', type=int, default=8)
    parser.add_argument('--cpu', choices=['cortex-a53', 'cortex-a72'], default='cortex-a72')
    parser.add_argument('--cores', type=int, choices=[1,4], default=4)
    args = parser.parse_args()
    result = infer(args, args.cores)[0]
    print(f'GGUF PASS | {args.cpu} | {args.model.stat().st_size} bytes | '
          f'{args.tokens} tokens maximum | {result.text.strip()!r}')
    print(f'LM STATS | cores={args.cores} | rows={result.rows} | '
          f'decode={result.ms:.3f} ms | UART={result.wall_ns/1e6:.3f} ms')


if __name__ == '__main__':
    main()
