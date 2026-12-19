"""Auswertung der beiden Messreihen mit der Python-Standardbibliothek."""
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

def read_blocks(folder):
    samples = defaultdict(list)
    for filename in sorted(folder.glob('*.csv')):
        with filename.open(encoding='utf-8', newline='') as f:
            for row in csv.DictReader(f):
                n = int(row['threads'])
                size = int(row['mib'])
                t = int(row['ns'])
                if t <= 0 or abs(size * 2**20 / t - float(row['matrix_GB_s'])) > 0.000001:
                    raise ValueError(f'Inkonsistente Messung in {filename}')
                samples[size, row['mode'], n].append(t)
    return samples

def choose(times):
    best = min(times.values())
    return min(n for n, t in times.items() if 100*best >= 95*t)

def main():
    root = Path(__file__).resolve().parent
    training = {}
    print("Blockzeilen,MiB,Verteilung,Threads_fuer_95_Prozent,Threads_aus_64er_Test,Anteil_am_Bestwert_Prozent,Median_us_je_Threadzahl_ab_1")
    for block in (64, 16):
        data = read_blocks(root / str(block))
        if not data:
            raise ValueError(f'Keine Messreihe für {block} Zeilen')
        for size, mode in sorted(set((s, m) for s, m, n in data)):
            times = {n: median(xs) for (s,m,n), xs in data.items() if (s,m) == (size,mode)}
            k = choose(times)
            if block == 64:
                training[size,mode] = k
            pick = training[size,mode]
            ratio = 100 * min(times.values()) / times[pick]
            print(block, size, mode, k, pick, round(ratio,2),
                  *[times[n]/1e3 for n in sorted(times)], sep=',')

if __name__ == '__main__':
    main()
