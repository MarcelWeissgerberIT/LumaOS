"""Erzwinge abgelaufene EL0-Zeitscheiben beim SMP-Selbsttest.

Nur die temporären Testabbilder ändern den Timerwert für CPU 0, Prozess 1,
Thread 3. Der echte Kontextwechsel und die IRQ-Behandlung bleiben aktiv.
Vier virtuelle CPUs teilen für diese Probe einen TCG-Ausführungsthread.
Die separate SMP-Prüfung in verify.py läuft weiterhin mit parallelem TCG.
"""
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

import boot

ROOT = Path(__file__).resolve().parent
WINDOW = b'PROBE WINDOW\r\n'
EXPIRED = b'PROBE IRQ\r\n'
LIMIT = b'PROBE LIMIT\r\n'


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def replace_once(path, old, new):
    source = path.read_text('utf-8')
    require(source.count(old) == 1, f'Teststelle in {path.name} fehlt oder ist mehrdeutig')
    path.write_text(source.replace(old, new), 'utf-8')


def build(tree, permanent):
    # Nur die zum Bauen benötigten Quellen übernehmen, keine Laufwerke.
    for src in ROOT.rglob('*'):
        sub = src.relative_to(ROOT)
        if ('build' in sub.parts or src.is_symlink() or not src.is_file()
                or (src.suffix not in ('.rs', '.inc', '.S', '.ld', '.sh')
                    and sub.as_posix() not in ('llm/model.bin', 'llm/model-en.bin', 'llm/fly-model.bin',
                                               'llm/script-model.bin', 'llm/search-model.bin', 'locales/compile.py')
                    and not (sub.parts[0] == 'locales' and src.suffix == '.json'))):
            continue
        dest = tree / sub
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dest)

    parallel = tree / 'tasks/checks.rs'
    start = 'let start = queue.visits;'
    replace_once(parallel, start, start + r'''
        let probe = code == 0x421 && crate::smp::id() == 0;
        if probe { say!(b"PROBE WINDOW\r\n\0"); }
''')
    condition = 'probe' if permanent else 'probe && passed < 32'
    dispatch = 'ensure(queue.step(frames, slice) == 0, code);'
    probe = r'''
            let passed = queue.visits - start;
            if probe && passed == 32 { say!(b"PROBE RETRY\r\n\0"); }
            let test_slice = if EXPIRE {0u64} else {slice};
            ensure(queue.step(frames, test_slice) == 0, code);
            if probe && passed == 255 { say!(b"PROBE LIMIT\r\n\0"); }
'''
    replace_once(parallel, dispatch, probe.replace('EXPIRE', condition))
    # Nur ein Worker erhält eine bereits vergangene absolute Deadline.
    # Auch in der ersten Runde kann der Hauptthread alle Worker anlegen.
    tasks = tree / 'tasks.rs'
    replace_once(tasks, 'let deadline = now() + slice;', '''
        let expired = slice == 0 && self.vm.owner == 1 && tid == 3;
        let deadline = if expired {0u64} else if slice == 0 {now() + timer_ticks()} else {now() + slice};
''')
    mark = 'self.timer_irqs = self.timer_irqs + 1;'
    replace_once(tasks, mark, mark + r'''
                if expired { say!(b"PROBE IRQ\r\n\0"); }
''')
    subprocess.run(['sh', 'build.sh'], cwd=tree, check=True, stdout=subprocess.DEVNULL, timeout=180)
    return tree / 'build/kernel.elf'


def boot_log(image, cpu):
    args = boot.machine(cpu=cpu, kernel=image) + ['-serial', 'stdio', '-display', 'none']
    # Unabhängig von Pausen des Hosts läuft die Gastuhr pro Instruktion.
    # Bei vier Prozessen mit je vier Threads trifft es genau zwei Aufrufe
    # dieses Workers in den ersten 32 Dispatches jedes Messfensters.
    args[args.index('tcg,thread=multi')] = 'tcg,thread=single'
    args += ['-icount', 'shift=5,sleep=off']
    proc = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, cwd=image.parent)
    uart = boot.Uart(proc)
    try:
        try:
            return uart.until(b'SMP PASS cores=4 queues=4 threads=64 restored=0x7dfc\r\n')
        except ValueError:
            if b'FAIL code=0x423\r\n' not in uart.pending:
                raise
            return uart.pending
    finally:
        boot.stop(proc)


def check(image, cpu, permanent):
    log = boot_log(image, cpu)
    windows = log.split(WINDOW)[1:]
    irqs = [w.count(EXPIRED) for w in windows]
    if permanent:
        require(irqs == [16] and log.count(LIMIT) == 1
                and b'FAIL code=0x423\r\n' in log and b'SMP PASS' not in log,
                f'Dauerhafter Stillstand nicht begrenzt. {log[-220:]!r}')
        print(f'SCHEDULER STALL PASS | {cpu} | 256 dispatches, 0x423')
        return
    require(irqs == [2, 2]
            and all(b'PROBE RETRY\r\n' in w for w in windows),
            f'Fehlende Zeitscheiben im Test. {irqs}')
    record = re.search(rb'CORE id=0x0 [^\r\n]*dispatches=(0x[0-9a-f]+) irqs=', log)
    count = int(record.group(1), 16) if record else 0
    require(count == 96 and log.count(b'CORE id=') == 4
            and b'IPC PASS messages=1024' in log
            and b'SMP PASS cores=4 queues=4 threads=64 restored=0x7dfc\r\n' in log,
            f'Erholung nach abgelaufenen Zeitscheiben unvollständig. {log[-480:]!r}')
    print(f'SCHEDULER RECOVERY PASS | {cpu} | expired IRQs {irqs}, {count} dispatches, IPC, frames')


def main():
    with tempfile.TemporaryDirectory(prefix='luma-scheduler-') as name:
        for permanent in (False, True):
            tree = Path(name) / ('stall' if permanent else 'retry')
            image = build(tree, permanent)
            for cpu in ('cortex-a53', 'cortex-a72'):
                check(image, cpu, permanent)


if __name__ == '__main__':
    main()
