"""Replay both LumaLM models on ARM64 and in the QEMU guest."""
import ctypes
import math
import os
from pathlib import Path
import platform
import re
import selectors
import shutil
import struct
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parent
MODEL = (ROOT / 'model.bin').read_bytes()
MAGIC, V, D, H, L, C, WIDTH, FLAGS = struct.unpack_from('<8s7Q', MODEL)
MODEL_EN = (ROOT / 'model-en.bin').read_bytes()
CAPACITY = 4 * (4 * D + H + C + 2 * L * C * D)

# Each prompt is paired with the zero-based target line in its corpus.
# These word sequences are held out of training.
CHECKS = [
    ('Beschreibe bitte die Aufgabe des Kernels.', 0),
    ('Was macht der Kernel mit dem Speicher?', 0),
    ('Kannst du mir den Prozess erklaeren?', 1),
    ('Welchen Speicher teilt ein Thread?', 2),
    ('Wie werden die Prozesse vom Scheduler geplant?', 3),
    ('Wozu brauche ich eine Sandbox?', 4),
    ('Erzaehle mir bitte etwas zu LumaOS.', 5),
    ('Wozu braucht ein Computer das Betriebssystem?', 6),
    ('Was muss ich ueber RAM wissen?', 7),
    ('Welche Adressen uebersetzt die MMU?', 8),
    ('Welche Groesse hat hier eine Speicherseite?', 10),
    ('Erklaere mir die Aufgabe der CPU.', 11),
    ('Wie viele Kerne laufen im Emulator?', 12),
    ('Was macht der Timer mit dem Thread?', 14),
    ('Was bedeutet IPC fuer Prozesse?', 15),
    ('Welche Rechte gelten in EL0?', 17),
    ('Was bedeutet EL1 fuer den Kernel?', 18),
    ('Welches Format nutzt LumaFS?', 20),
    ('Wie kann man eine Notiz speichern?', 21),
    ('Wie finde ich den freien RAM?', 22),
    ('Kannst du erklaeren wie ein Sprachmodell funktioniert?', 24),
    ('Laeuft dein Modell auch ohne Internet?', 26),
    ('Wie wird eine KI trainiert?', 28),
    ('Welche Bedeutung hat ein Token?', 29),
    ('Wie viel RAM hat das Betriebssystem?', 30),
    ('Worin unterscheiden sich Thread und Prozess?', 31),
    ('Welche Sprache nutzt der Kernel von LumaOS?', 34),
    ('Erklaere mir den Kernel bitte kurz.', 38),
    ('Welche Taste oeffnet meine Notizen?', 44),
    ('Wozu dient F6 auf dem Desktop?', 48),
    ('Wie wechsle ich zwischen offenen Fenstern?', 49),
    ('Welche Taste schliesst ein aktives Fenster?', 50),
]

CHECKS_EN = [
    ('Can you tell me what the kernel does?', 0),
    ('Can you explain a process to me?', 1),
    ('What does a thread share?', 2),
    ('How does the scheduler assign CPU time?', 3),
    ('Why would I need a sandbox?', 4),
    ('Please tell me about LumaOS.', 5),
    ('Why does a computer need an operating system?', 6),
    ('How does RAM work?', 7),
    ('Which addresses does an MMU translate?', 8),
    ('What size is a memory page in LumaOS?', 10),
    ('Explain what the CPU does.', 11),
    ('How many cores run in the emulator?', 12),
    ('How does the timer work in LumaOS?', 14),
    ('How do processes use IPC?', 15),
    ('Which permissions apply in EL0?', 17),
    ('What does EL1 mean for the kernel?', 18),
    ('What kind of volume does LumaFS use?', 20),
    ('How can I save a note?', 21),
    ('Where do I see available RAM?', 22),
    ('Could you explain how a language model works?', 24),
    ('Does your model need the internet?', 26),
    ('How is AI trained?', 28),
    ('What does a token mean?', 29),
    ('How much RAM does the operating system have?', 30),
    ('How do threads differ from processes?', 31),
    ('Which language does the LumaOS kernel use?', 34),
    ('Which key opens my notes?', 39),
    ('What does F6 do on the desktop?', 43),
    ('How can I switch between open windows?', 44),
    ('Which key closes the active window?', 45),
    ('How can I switch to German?', 47),
    ('I want to change my language', 47),
]


def require(condition, reason):
    if not condition:
        raise SystemExit('FAIL ' + reason)


def toolchain():
    clang = os.environ.get('CLANG') or 'clang'
    rustc = os.environ.get('RUSTC')
    if not rustc and shutil.which('rustup'):
        rustc = subprocess.check_output(
            ['rustup', 'which', '--toolchain', 'nightly-2025-03-01', 'rustc'], text=True).strip()
    return clang, rustc or 'rustc'


def build(tmp):
    cc, rustc = toolchain()
    subprocess.run([cc, '-std=c11', '-O3', '-ffp-contract=off', '-Wall', '-Wextra', '-Werror',
                    str(ROOT / 'train.c'), '-lm', '-o', 'train'], cwd=tmp, check=True)
    for suffix, weights in (('-en', MODEL_EN), ('', MODEL)):
        corpus = ROOT / f'corpus{suffix}.txt'
        subprocess.run([str(tmp / 'train'), str(corpus), 'copy.bin'], cwd=tmp, check=True)
        require((tmp / 'copy.bin').read_bytes() == weights, f'training differs from model{suffix}.bin')
        print(f'TRAIN PASS | model{suffix}.bin | {len(weights)} bytes identical')
    subprocess.run([rustc, '--edition=2021', '--crate-type=lib', '--emit=obj', '--crate-name',
                    'model', '-Copt-level=2', '-Cpanic=abort', '-Coverflow-checks=off',
                    '-Ccodegen-units=1', '-Dwarnings', str(ROOT / 'main.rs'), '-o', 'model.o'],
                   cwd=tmp, check=True)
    flag = '-dynamiclib' if sys.platform == 'darwin' else '-shared'
    subprocess.run([cc, flag, 'model.o', '-o', 'model.so'], cwd=tmp, check=True)
    runner = ctypes.CDLL(str(tmp / 'model.so')).generate
    ptr, integer = ctypes.c_void_p, ctypes.c_uint64
    runner.argtypes = [ptr, integer, ptr, ptr, integer]
    runner.restype = integer
    return runner


def native(runner, prompt, model=MODEL, capacity=CAPACITY):
    raw = prompt.encode('utf-8')
    data = ctypes.create_string_buffer(392 + 16)
    data.raw = struct.pack('<Q', len(raw)) + raw[:128].ljust(128, b'\0') + bytes(256) + b'x' * 16
    scratch = ctypes.create_string_buffer(capacity + 16)
    scratch.raw = b'z' * len(scratch)
    initial = data.raw[:136]
    n = runner(model, len(model), data, scratch, capacity)
    require(n <= 256 and data.raw[:136] == initial, 'result length or input modified')
    require(data.raw[392:] == b'x' * 16 and scratch.raw[capacity:] == b'z' * 16, 'canary')
    output = data.raw[136:136+n]
    require(all(32 <= b < 127 for b in output), 'non-printable output')
    return output.decode('ascii')


def reference(model, vocabulary, tokens):
    """Independent double-precision Python implementation, with math.exp."""
    words = len(vocabulary)
    at = 64 + words * WIDTH

    def matrix(rows, cols):
        nonlocal at
        end = at + rows * cols * 4
        result = list(struct.iter_unpack(f'<{cols}f', model[at:end]))
        at = end
        return result

    embedding, pos = matrix(words, D), matrix(C, D)
    q, k, v, out = [matrix(D, D) for _ in range(4)]
    up, down, head = matrix(H, D), matrix(D, H), matrix(words, D)
    require(at == len(model), 'reference layout')

    def dot(a, b):
        return sum(x * y for x, y in zip(a, b))

    def mv(a, x):
        return [dot(row, x) for row in a]

    def norm(a, b):
        result = [x + y for x, y in zip(a, b)]
        scale = math.sqrt(1e-5 + dot(result, result) / D)
        return [x / scale for x in result]

    def reply(prompt):
        ids = list(tokens(prompt)) + [1]
        answer = ''
        while len(ids) <= C:
            # Recompute every position independently of decoder cache state.
            vectors = [[a + b for a, b in zip(embedding[idx], pos[i])]
                       for i, idx in enumerate(ids)]
            x = vectors[-1]
            query = mv(q, x)
            raw = [dot(query, mv(k, u)) / math.sqrt(D) for u in vectors]
            top = max(raw)
            weights = [math.exp(s - top) for s in raw]
            values = [mv(v, u) for u in vectors]
            mix = [dot(weights, column) / sum(weights) for column in zip(*values)]
            y = norm(x, mv(out, mix))
            z = norm(y, mv(down, [max(0, a) for a in mv(up, y)]))
            scores = mv(head, z)
            nxt = scores.index(max(scores))
            if nxt == 2:
                return answer
            if nxt < 3:
                return ''
            ids.append(nxt)
            token = vocabulary[nxt]
            answer += (' ' if answer and token not in '.,!?' else '') + token
        return ''

    return reply


def controls(runner):
    for text in ('', ' ' * 128, 'X' * 129, 'Kernel\n', 'Kernël', 'Kernel\0', 'xxyyz'):
        require(not native(runner, text), 'input validation')
    require(native(runner, 'Kernel'.ljust(128)) == native(runner, 'Kernel'), '128-byte prompt')
    require(not native(runner, 'Kernel', capacity=CAPACITY - 1), 'short scratch')
    for blob in (MODEL[:32], MODEL[:-1], MODEL + b'x', b'X' + MODEL[1:],
                 MODEL[:16] + b'\xff' * 8 + MODEL[24:]):
        require(not native(runner, 'Kernel', blob), 'malformed header or file size')
    # Zeroing the output projection must suppress the answer.
    head = 4 * V * D
    no_output = MODEL[:-head] + bytes(head)
    require(not native(runner, 'Kernel', no_output), 'output weights ignored')
    print('BOUNDS PASS | header, input, scratch, canaries and zeroed output projection')

    large, scratch = synthetic()
    require(len(large) > 2**21 and not native(runner, 'Kernel', large), 'large shape bounds')
    for prompt in ('Kernel', 'Was ist LumaOS?', 'Wie funktioniert eine Sandbox?'):
        require(native(runner, prompt, large, scratch) == native(runner, prompt), 'depth')
    print(f'SHAPE PASS | {L+26} blocks | {len(large)} bytes | {scratch} scratch bytes')


def synthetic():
    # Extend the fixture with zero matrices. Residuals preserve the
    # activations without adding learned weights.
    extra, head = 26, 4 * V * D
    space = 4 * extra * D * (4 * D + 2 * H)
    large = (MODEL[:32] + struct.pack('<Q', L + extra) + MODEL[40:-head] +
             bytes(space) + MODEL[-head:])
    scratch = CAPACITY + 8 * C * D * extra
    return large, scratch


def shape_guest():
    # Only this temporary copy uses the enlarged file.
    large, scratch = synthetic()
    with tempfile.TemporaryDirectory() as work:
        tree = Path(work) / 'Kernel'
        shutil.copytree(ROOT.parent, tree, ignore=shutil.ignore_patterns(
            'build', '.*', '__pycache__', '*.img', '*.pyc', 'data', '*.gguf', '*.raw'))
        (tree / 'llm/model.bin').write_bytes(large)
        subprocess.run(['sh', 'build.sh'], cwd=tree, check=True)
        subprocess.run([sys.executable, '-B', 'verify.py', '--boot'], cwd=tree, check=True)
    print(f'SHAPE GUEST PASS | {L+26} blocks | {len(large)} bytes | {scratch} scratch bytes')


def evaluate(predict, language):
    english = language == 'en'
    corpus = ROOT / ('corpus-en.txt' if english else 'corpus.txt')
    model = MODEL_EN if english else MODEL
    words = struct.unpack_from('<Q', model, 8)[0]
    vocabulary = [model[i:i+WIDTH].split(b'\0')[0].decode('ascii')
                  for i in range(64, 64 + words * WIDTH, WIDTH)]

    def tokens(text):
        return tuple(vocabulary.index(s) for s in re.findall('[a-z0-9]+', text.lower())
                     if s in vocabulary)

    rows = [line.split('|') for line in corpus.read_text('ascii').splitlines()]
    training = set()
    for answer, *prompts in rows:
        for prompt in prompts:
            require(predict(prompt) == answer, 'training example ' + prompt)
            training.add(tokens(prompt))
    require(len(training) == (526 if english else 577), 'distinct training inputs')
    print(f'REPLAY PASS | {language} | {len(training)} training inputs | {len(rows)} target texts')
    ref = reference(model, vocabulary, tokens)
    matched, seen = 0, set()
    for prompt, group in (CHECKS_EN if english else CHECKS):
        key = tokens(prompt)
        require(key and key not in training and key not in seen, 'duplicate ' + prompt)
        seen.add(key)
        prediction = predict(prompt)
        require(prediction == ref(prompt), 'reference mismatch ' + prompt)
        expected = rows[group][0]
        if prediction == expected:
            matched += 1
        else:
            print(f'Deviation | {prompt} | {prediction!r} | target {expected!r}')
    print(f'REFERENCE PASS | {language} | {len(seen)} held-out prompts | {matched} exact target matches')


def guest(cores, language):
    # Use the kernel test harness for serial I/O and ELF checks.
    sys.path.insert(0, str(ROOT.parent))
    import verify
    from boot import machine
    verify.verify_elf()
    for cpu in ('cortex-a53', 'cortex-a72'):
        cmd = machine(cores=cores, cpu=cpu, kernel=verify.image, language=language)
        cmd += ['-serial', 'stdio', '-display', 'none']
        process = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        try:
            with selectors.DefaultSelector() as reader:
                reader.register(process.stdout, selectors.EVENT_READ)
                monitor = verify.Monitor(process, reader)
                monitor.help()

                def predict(prompt):
                    monitor.send('e' + prompt + '\rni')
                    require(monitor.line() == 'Luma LM > ' + prompt, 'console input')
                    line = monitor.line()
                    report = monitor.line()
                    require(report.startswith(f'LM STATS cores={cores:#x} rows='), report)
                    rows = tuple(int(v, 16) for v in report.split('rows=')[1].split()[0].split(','))
                    require(len(rows) == 4 and min(rows[:cores]) > 0 and not any(rows[cores:]),
                            f'unexpected core activity {rows}')
                    require(monitor.line() == f'FREE FRAMES={verify.FREE:#x}', 'frame balance')
                    if line == 'LM EMPTY':
                        return ''
                    require(line.startswith('LM TEXT '), 'console output ' + line)
                    return line[8:]

                evaluate(predict, language)
                monitor.expect('q', 'PARKED')
                print(f'GUEST PASS | {language} | {cpu} | cores={cores} | activity and frame balance per request')
        finally:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def main():
    require((MAGIC, V, D, H, L, C, WIDTH, FLAGS) ==
            (b'LUMALM01', 469, 48, 96, 1, 48, 32, 0), 'model header')
    require(struct.unpack_from('<8s7Q', MODEL_EN) ==
            (MAGIC, 349, D, H, L, C, WIDTH, FLAGS), 'English model header')
    if sys.argv[1:] in (['--guest'], ['--guest', '--cores', '1'], ['--guest', '--cores', '4']):
        for language in ('en', 'de'):
            guest(int(sys.argv[-1]) if len(sys.argv) > 2 else 1, language)
        return
    if sys.argv[1:] == ['--shape-guest']:
        shape_guest()
        return
    require(len(sys.argv) == 1, 'usage: python3 check.py [--guest [--cores 1|4] | --shape-guest]')
    require(platform.machine().lower() in ('aarch64', 'arm64'), 'ARM64 host required')
    with tempfile.TemporaryDirectory() as work:
        runner = build(Path(work))
        controls(runner)
        evaluate(lambda prompt: native(runner, prompt, MODEL_EN), 'en')
        evaluate(lambda prompt: native(runner, prompt, MODEL), 'de')


if __name__ == '__main__':
    main()
