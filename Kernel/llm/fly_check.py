"""Reproduce the Lumafly transformer and cross-check its eight labels."""
import argparse
from pathlib import Path
import platform
import re
import struct
import subprocess
import tempfile

import check

ROOT = Path(__file__).resolve().parent
LABELS = {'editor', 'language', 'drink', 'start', 'daily', 'weekday', 'backup', 'skip'}

# Main.rs skips unknown words at inference. Keep one example value from
# each category out of the vocabulary so training also sees these gaps.
UNSEEN_VALUES = {'nova', 'haskell', 'rooibos', 'orion'}

# Compare token sequences, not spelling. Different unknown names or
# punctuation alone cannot make an example independent of the corpus.
HELD_OUT = {
    'editor': (
        'My preferred code editor is Emacs.',
        'I prefer working with Vim for my code',
        'Mein bevorzugter Code Editor ist Vim',
        'Il mio editor di lavoro preferito e Emacs',
    ),
    'language': (
        'I usually write my code in Python.',
        'My programming language of choice is Rust',
        'Ich programmiere am liebsten in Python und Rust',
        'Je prefere programmer en Rust pour mon projet',
    ),
    'drink': (
        'My preferred drink at work is coffee.',
        'I usually drink my tea at work',
        'Am liebsten trinke ich Kaffee',
        'La mia bevanda preferita e il caffe',
    ),
    'start': (
        'I start my work day at 07:15',
        'My workday starts at 08:45',
        'Mein Arbeitstag beginnt um 07:30',
        'Aloitan tyot kello 09:10',
    ),
    'daily': (
        'I review my work every day at 07:45',
        'I test the project each day',
        'Ich pruefe taeglich um 08:10 meine Nachrichten',
        'Je prepare mon rapport tous les jours a 15:10',
    ),
    'weekday': (
        'I call the team on weekdays at 12:45',
        'I check my mail each weekday',
        'Ich lese die Nachrichten werktags um 09:10',
        'Tarkistan viestit arkisin klo 08:45',
    ),
    'backup': (
        'I back up my project on weekdays at 17:15',
        'I create a backup of Atlas daily at 08:15',
        'Ich sichere Atlas an Werktagen um 12:30',
        'Eseguo il backup di Atlas ogni giorno alle 18:30',
    ),
    'skip': (
        'What is my preferred editor?',
        'Can I program in Python?',
        'Should I back up my project every weekday?',
        'I do not like working with Emacs',
        'I never start work at 08:30',
        'I tested Rust today',
        'Was ist mein bevorzugter Editor?',
        'Ich trinke nicht gerne Kaffee',
        'Ich sichere Atlas nicht jeden Tag',
        'Je ne programme pas en Python',
        'Non faccio il backup di Atlas ogni giorno alle 15:30',
        'En lue viesteja joka paiva klo 09:15',
    ),
}


def words(text):
    return re.findall('[a-z0-9]+', text.lower())


def corpus():
    rows = (ROOT / 'fly-corpus.txt').read_text('ascii').splitlines()
    training = {}
    for line in rows:
        label, *inputs = line.split('|')
        check.require(label in LABELS and inputs, 'corpus row')
        for prompt in inputs:
            check.require(0 < len(prompt) <= 128 and prompt.isprintable()
                          and prompt == prompt.lower(), 'input ' + prompt)
            check.require(prompt not in training, 'duplicate ' + prompt)
            training[prompt] = label
    check.require(len(training) == 917 and set(training.values()) == LABELS, 'corpus size or labels')
    return training


def train(tmp, training):
    # The C trainer splits on spaces. Give it the same alphanumeric runs
    # the Rust decoder reads from an unmodified sentence, including HH:MM.
    source = tmp / 'train.txt'
    with source.open('w', encoding='ascii', newline='\n') as f:
        for prompt, label in training.items():
            tokens = [s for s in words(prompt) if s not in UNSEEN_VALUES]
            f.write(label + '|' + ' '.join(tokens) + '\n')
    cc, _ = check.toolchain()
    subprocess.run([cc, '-std=c11', '-O3', '-ffp-contract=off', '-Wall', '-Wextra', '-Werror',
                    str(ROOT / 'train.c'), '-lm', '-o', 'train'], cwd=tmp, check=True)
    subprocess.run([str(tmp / 'train'), str(source), 'copy.bin'], cwd=tmp, check=True)
    return (tmp / 'copy.bin').read_bytes()


def evaluate(model, training, runner):
    header = struct.unpack_from('<8s7Q', model)
    check.require(header == (b'LUMALM01', 391, 48, 96, 1, 48, 32, 0), 'fly model shape')
    vocabulary = [model[i:i+32].split(b'\0')[0].decode('ascii')
                  for i in range(64, 64 + 32 * header[1], 32)]
    ids = {w: i for i, w in enumerate(vocabulary)}
    check.require(set(ids).isdisjoint(UNSEEN_VALUES), 'unseen values entered vocabulary')

    def tokens(prompt):
        return tuple(ids[s] for s in words(prompt) if s in ids)

    seen = {tokens(p) for p in training}
    check.require(len(seen) == len(training) and () not in seen, 'duplicate training token sequence')
    reference = check.reference(model, vocabulary, tokens)
    if runner:
        for prompt, label in training.items():
            check.require(check.native(runner, prompt, model) == label, 'replay ' + prompt)
        print(f'FLY REPLAY PASS | {len(training)} inputs | {len(LABELS)} labels')
        head = 4 * header[1] * header[2]
        masked = model[:-head] + bytes(head)
        check.require(not check.native(runner, 'I code in Rust', masked), 'ignored output projection')

    matched = total = skipped = 0
    for target, prompts in HELD_OUT.items():
        for prompt in prompts:
            key = tokens(prompt)
            check.require(key and key not in seen, 'duplicate test token sequence ' + prompt)
            seen.add(key)
            prediction = reference(prompt)
            if runner:
                check.require(check.native(runner, prompt, model) == prediction, 'Rust mismatch ' + prompt)
            total += 1
            if prediction == target:
                matched += 1
                skipped += target == 'skip'
            else:
                print(f'Deviation | {prompt} | {prediction!r} | target {target!r}')
    print(f'FLY HELD OUT | {matched}/{total} exact labels | {skipped}/{len(HELD_OUT["skip"])} negatives skipped')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--reference-only', action='store_true', help='run only the portable Python comparison')
    mode.add_argument('--train-to', type=Path, help='train and write a new weight file')
    options = parser.parse_args()
    training = corpus()
    if options.reference_only:
        evaluate((ROOT / 'fly-model.bin').read_bytes(), training, None)
        return
    with tempfile.TemporaryDirectory() as name:
        tmp = Path(name)
        weights = train(tmp, training)
        if options.train_to:
            with options.train_to.open('xb') as f:
                f.write(weights)
            return
        check.require(weights == (ROOT / 'fly-model.bin').read_bytes(), 'fly weights differ after training')
        print(f'FLY TRAIN PASS | {len(weights)} bytes identical')
        check.require(platform.machine().lower() in ('aarch64', 'arm64'), 'ARM64 host required')
        evaluate(weights, training, check.build(tmp))


if __name__ == '__main__':
    main()
