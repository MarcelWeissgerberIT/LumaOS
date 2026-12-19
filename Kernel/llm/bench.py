"""Zeilenverteilung und Laufzeit desselben Prompts mit einem und vier EL0-Threads."""
import argparse
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from test_gguf import infer


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('model', type=Path, nargs='?', help='GGUF, ohne Pfad LUMALM01')
    parser.add_argument('--prompt', default='Was ist ein Kernel?')
    parser.add_argument('--expect')
    parser.add_argument('--tokens', type=int, default=8, help='Ausgabelimit für GGUF')
    parser.add_argument('--cpu', choices=['cortex-a53','cortex-a72'], default='cortex-a72')
    parser.add_argument('--pairs', type=int, default=2, help='Paare von VM-Starts mit wechselnder Reihenfolge')
    parser.add_argument('--runs', type=int, default=3, help='Messungen pro VM')
    parser.add_argument('--warmup', type=int, default=1, help='Nicht gewertete Aufrufe pro VM')
    args = parser.parse_args()
    if args.pairs < 1 or args.runs < 1 or args.warmup < 0:
        parser.error('Mindestens ein Paar und eine Messung erforderlich')
    samples = {1: [], 4: []}
    first = None
    for pair in range(args.pairs):
        for cores in ((1,4) if pair%2 == 0 else (4,1)):
            for sample in infer(args, cores, args.runs, args.warmup):
                if first is None:
                    first = sample
                if sample.text != first.text or sum(sample.rows) != sum(first.rows):
                    raise SystemExit('Unterschied in Text oder Gesamtzahl der Matrixzeilen')
                samples[cores].append(sample)
                print(f'pair={pair+1} cores={cores} rows={sample.rows} ticks={sample.ticks} '
                      f'hz={sample.hz} decode_ms={sample.ms:.3f} uart_ms={sample.wall_ns/1e6:.3f}',
                      flush=True)
    for cores, group in samples.items():
        times = [s.ms for s in group]
        print(f'cores={cores} n={len(group)} median_ms={median(times):.3f} '
              f'min_ms={min(times):.3f} max_ms={max(times):.3f} '
              f'median_uart_ms={median(s.wall_ns/1e6 for s in group):.3f}')
    ratio = median(s.ms for s in samples[1])/median(s.ms for s in samples[4])
    print(f'LM COMPARE PASS | {args.cpu} | median(1)/median(4)={ratio:.3f} | {first.text!r}')


if __name__ == '__main__':
    main()
