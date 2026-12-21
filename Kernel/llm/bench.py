"""Compare matrix row counts and runtime on one and four EL0 threads."""
import argparse
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from test_gguf import infer


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('model', type=Path, nargs='?', help='GGUF file, or omit to benchmark the selected built-in LumaLM')
    parser.add_argument('--language', choices=('en', 'de'), default='en')
    parser.add_argument('--prompt')
    parser.add_argument('--expect')
    parser.add_argument('--tokens', type=int, default=8, help='Maximum GGUF output tokens')
    parser.add_argument('--cpu', choices=['cortex-a53','cortex-a72'], default='cortex-a72')
    parser.add_argument('--pairs', type=int, default=2, help='Pairs of VM starts in alternating order')
    parser.add_argument('--runs', type=int, default=3, help='Samples per VM')
    parser.add_argument('--warmup', type=int, default=1, help='Unmeasured warmup requests per VM')
    args = parser.parse_args()
    if args.prompt is None:
        args.prompt = 'Was ist ein Kernel?' if args.language == 'de' else 'What is a kernel?'
    if args.pairs < 1 or args.runs < 1 or args.warmup < 0:
        parser.error('At least one pair and one sample are required')
    samples = {1: [], 4: []}
    first = None
    for pair in range(args.pairs):
        for cores in ((1,4) if pair%2 == 0 else (4,1)):
            for sample in infer(args, cores, args.runs, args.warmup, language=args.language):
                if first is None:
                    first = sample
                if sample.text != first.text or sum(sample.rows) != sum(first.rows):
                    raise SystemExit('Output text or total matrix row count differs')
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
