"""Eine echte lokale GGUF-Datei auf dem emulierten ARM-Kern prüfen."""
from pathlib import Path
import argparse
import subprocess
import time
import tempfile

from boot import machine, stop, Uart


def infer(args, prompt):
    proc = subprocess.Popen(args + ['-serial', 'stdio', '-display', 'none'],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = Uart(proc)
        uart.until(b'GGUF READY read-only bytes=', 180)
        uart.until(b'READY ')
        uart.until(b'release A/B')
        start = time.monotonic()
        uart.send(b'e' + prompt.encode('ascii') + b'\riq')
        data = uart.until(b'PARKED', 640)
        if b'FREE FRAMES=0x7dfc' not in data:
            raise RuntimeError('Seitenbestand nach der Generierung falsch')
        output = data.split(b'LM TEXT ', 1)
        if len(output) != 2:
            raise RuntimeError(f'Keine Generierung nach {time.monotonic()-start:.1f}s. {data[-160:]!r}')
        return output[1].split(b'\r\nFREE FRAMES=', 1)[0].decode('ascii').strip()
    finally:
        stop(proc)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('model', type=Path)
    parser.add_argument('prompt')
    parser.add_argument('--expect')
    parser.add_argument('--tokens', type=int, default=8)
    parser.add_argument('--cpu', choices=['cortex-a53', 'cortex-a72'], default='cortex-a72')
    args = parser.parse_args()
    if not 0 < len(args.prompt) <= 128 or any(not 32 <= ord(c) <= 126 for c in args.prompt):
        raise SystemExit('1 bis 128 druckbare ASCII-Zeichen erwartet')
    with tempfile.TemporaryDirectory(prefix='luma-gguf-') as name:
        result = infer(machine(args.model, args.tokens, args.cpu, tmp=Path(name)), args.prompt)
    if args.expect is not None and result != args.expect:
        raise SystemExit(f'Abweichung {result!r}')
    print(f'GGUF PASS | {args.cpu} | {args.model.stat().st_size} bytes | {args.tokens} tokens maximum | {result!r}')


if __name__ == '__main__':
    main()
