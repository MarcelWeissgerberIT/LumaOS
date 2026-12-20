"""Vergleiche das EL0-Ergebnis mit der Python-Referenz in einem Test-Build."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import intent_train as reference


def cases():
    weights = reference.train()
    if reference.render(weights) != Path(__file__).with_name('intent_weights.inc').read_text():
        raise SystemExit('Gewichte weichen vom Training ab')
    for corpus in (reference.TRAIN, reference.CHECKS):
        for group in corpus:
            for text in group:
                yield text, reference.classify(text, weights)
    for text in ('HILFE!', 'Datei. Ordner?', 'hilfe oder system', 'a', ' ' * 64,
                 'x' * 64, 'Notiz'.ljust(64), 'System'.rjust(64), '', 'Hilfe\0',
                 'Hilfe\t', 'Hilfe\x7f', 'Grüße', 'Notiz'.ljust(65)):
        yield text, reference.classify(text, weights)


def test_code(vectors):
    # Hintereinander je Länge, erwartete ID und Text.
    data = bytearray()
    for text, expected in vectors:
        raw = text.encode('utf-8')
        data.extend((len(raw), expected))
        data.extend(raw)
    literal = ''.join(f'\\x{x:02x}' for x in data)
    return r'''
    let mut at = b"DATA" as *const _ as *const u8 as u64;
    let mut n = 0u64;
    while n < COUNT {
        let len = unsafe { byte(at) };
        let expected = unsafe { byte(at + 1) };
        // Auch bei erwarteter Klasse 0 darf ein gültiger EL0-Aufruf nicht
        // durch eine Zeitüberschreitung oder einen Prozessfehler bestehen.
        let actual = if valid_text(at + 2, len) {
            run(frames, kernel, at + 2, len, CLASSIFY)
        } else {
            super::infer(frames, kernel, at + 2, len)
        };
        ensure(actual == expected, 0x800 + n);
        at = at + 2 + len;
        n = n + 1;
    }
'''.replace('COUNT', str(len(vectors))).replace('DATA', literal)


def main():
    root = Path(__file__).resolve().parent
    vectors = list(cases())
    # Nur die Testkopie erhält die Vektoren. Die Fehlercodes beginnen
    # bei 0x800, in derselben Reihenfolge wie in cases().
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp)
        for mask in ('*.rs', '*.S', '*.inc', '*.ld', 'build.sh', 'build_program.sh', 'verify.py'):
            for source in root.glob(mask):
                shutil.copyfile(source, target / source.name)
        for folder in ('tasks', 'desktop', 'apps', 'llm', 'fs', 'crypto', 'vault', 'net', 'wifi', 'language', 'program', 'smp', 'agent', 'linux', 'locales'):
            if (root / folder).is_dir():
                shutil.copytree(root / folder, target / folder, ignore=shutil.ignore_patterns(
                    'data', 'build', '.*', '__pycache__', '*.gguf', '*.raw', '*.img'))
        test = target / 'tasks' / 'intent.rs'
        source = test.read_text(encoding='utf-8')
        begin = 'pub fn infer_test(frames: &mut Frames, kernel: u64) {'
        if source.count(begin) != 1:
            raise SystemExit('Einstieg für den Modelltest fehlt')
        test.write_text(source.replace(begin, begin + test_code(vectors)), encoding='utf-8')
        subprocess.run(['sh', 'build.sh'], cwd=target, check=True)
        subprocess.run([sys.executable, '-B', 'verify.py', '--boot'], cwd=target, check=True)
    print(f'INTENT COMPARE PASS | {len(vectors)} Fälle je CPU-Modell | Cortex-A53 und A72')


if __name__ == '__main__':
    main()
