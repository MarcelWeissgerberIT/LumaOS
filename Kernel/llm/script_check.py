"""Reproduce the local LumaScript planner and compare two independent decoders."""
import argparse
from itertools import product
import json
from pathlib import Path
import platform
import random
import re
import struct
import subprocess
import tempfile

import check

ROOT = Path(__file__).resolve().parent
PLANS = {'app int add', 'app int sub', 'app text set', 'automation remind',
         'automation review', 'automation handoff', 'skip',
         'window list', 'window form', 'window field', 'window counter'}


def words(text):
    return re.findall('[a-z0-9]+', text.lower())


def load():
    data = json.loads((ROOT / 'script-corpus.json').read_text('ascii'))
    for split in data.values():
        check.require(set(split) == PLANS, 'incomplete plan set')
    pairs = []
    for plan, groups in data['training'].items():
        for group in groups:
            for parts in product(*group):
                prompt = ' '.join(s for s in parts if s)
                check.require(0 < len(prompt) <= 128 and prompt.isprintable(), prompt)
                # Skip numeric literals and the sample project name. The decoder
                # omits unknown words. LumaFLY reads values from the original input.
                tokens = [s for s in words(prompt) if not s.isdigit() and s != 'orion']
                pairs.append((' '.join(tokens), plan))
    check.require(len(pairs) == 1543, 'training set size')
    # The trainer assigns word IDs in encounter order. The development
    # suite was used to choose this ordering before evaluating held_out.
    random.Random(32).shuffle(pairs)
    return pairs, data['development'], data['held_out']


def train(tmp, pairs):
    source = tmp / 'pairs'
    source.write_text(''.join(f'{plan}|{prompt}\n' for prompt, plan in pairs), 'ascii')
    cc, _ = check.toolchain()
    subprocess.run([cc, '-std=c11', '-O3', '-ffp-contract=off', '-Wall', '-Wextra', '-Werror',
                    str(ROOT / 'train.c'), '-lm', '-o', 'train'], cwd=tmp, check=True)
    subprocess.run([str(tmp / 'train'), str(source), 'copy.bin'], cwd=tmp, check=True)
    return (tmp / 'copy.bin').read_bytes()


def evaluate(model, pairs, development, held_out, runner):
    header = struct.unpack_from('<8s7Q', model)
    check.require(header == (b'LUMALM01', 476, 48, 96, 1, 48, 32, 0), 'model shape')
    vocab = [model[i:i+32].split(b'\0')[0].decode('ascii')
             for i in range(64, 64 + 32 * header[1], 32)]
    ids = {w: i for i, w in enumerate(vocab)}
    check.require('orion' not in ids and not any(w.isdigit() for w in ids), 'literal in vocabulary')

    def tokens(prompt):
        return tuple(ids[s] for s in words(prompt) if s in ids)

    # Check disjointness after tokenization. A different number, a new
    # project name or a change of spelling alone cannot make a new case.
    seen = {tokens(prompt) for prompt, _ in pairs}
    check.require(len(seen) == len(pairs) and () not in seen, 'duplicate training token sequence')
    reference = check.reference(model, vocab, tokens)
    if runner:
        for prompt, plan in pairs:
            check.require(check.native(runner, prompt, model) == plan, 'training replay ' + prompt)
        head = 4 * header[1] * header[2]
        masked = model[:-head] + bytes(head)
        check.require(not check.native(runner, 'count my steps', masked), 'ignored output weights')
        print(f'SCRIPT REPLAY PASS | {len(pairs)} inputs | {len(PLANS)} plans')

    for split, cases in [('DEVELOPMENT', development), ('HELD OUT', held_out)]:
        total = matched = skipped = 0
        for plan, prompts in cases.items():
            for prompt in prompts:
                key = tokens(prompt)
                check.require(len(prompt) <= 128 and prompt.isprintable(), prompt)
                check.require(key and key not in seen, 'duplicate token sequence ' + prompt)
                seen.add(key)
                prediction = reference(prompt)
                if runner:
                    actual = check.native(runner, prompt, model)
                    check.require(actual == prediction, 'Rust mismatch ' + prompt)
                total += 1
                if prediction == plan:
                    matched += 1
                    skipped += plan == 'skip'
                else:
                    print(f'Deviation | {prompt} | {prediction!r} | target {plan!r}')
        print(f'SCRIPT {split} | {matched}/{total} exact plans | {skipped}/{len(cases["skip"])} negatives skipped')
        if split == 'DEVELOPMENT':
            check.require(matched == total, 'development regression')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--reference-only', action='store_true', help='use the portable Python decoder')
    mode.add_argument('--train-to', type=Path, help='train and write a new model file')
    options = parser.parse_args()
    pairs, development, held_out = load()
    shipped = ROOT / 'script-model.bin'
    if options.reference_only:
        evaluate(shipped.read_bytes(), pairs, development, held_out, None)
        return
    with tempfile.TemporaryDirectory() as name:
        tmp = Path(name)
        weights = train(tmp, pairs)
        if options.train_to:
            with options.train_to.open('xb') as f:
                f.write(weights)
            return
        check.require(weights == shipped.read_bytes(), 'weights differ after training')
        print(f'SCRIPT TRAIN PASS | {len(weights)} bytes identical')
        check.require(platform.machine().lower() in ('aarch64', 'arm64'), 'ARM64 host required')
        evaluate(weights, pairs, development, held_out, check.build(tmp))


if __name__ == '__main__':
    main()
