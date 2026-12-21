"""Compare Pulse telemetry with the EL0 decoder's independent UART report."""
from pathlib import Path
import re
import subprocess
import tempfile

import boot
from llm.gguf_fixture import fixture, reference
from test_fly import PROMPT, ask
from test_gguf import sample
from test_system import require


def report(uart, expected, cores=0):
    uart.send(b'o')
    uart.until(PROMPT)
    for _ in range(2):
        reply = ask(uart, 'pulse ai').removesuffix(PROMPT.decode()).splitlines()
        # Also checks that viewing telemetry does not trigger the planner,
        # leak prompt or response text, or increment the inference count.
        require(reply == expected, f'Unexpected Pulse report {reply!r}')
    total = 0
    if cores:
        detail = ask(uart, 'pulse process 6', 'core_us=', 'restarts=0')
        per_cpu = list(map(int, re.search(r'core_us=(\d+/\d+/\d+/\d+)', detail)[1].split('/')))
        require(all(v > 0 for v in per_cpu[:cores]) and not any(per_cpu[cores:]), detail)
        total = sum(per_cpu)
        instance = int(re.search(r'instance_us=(\d+)', detail)[1])
        require(0 < instance <= total + cores, detail)
        if 'starts=2' in detail:
            require(instance < total, 'A new instance inherited previous CPU time')
    uart.send(b'exit\ri')
    uart.until(b'AGENT END\r\nFREE FRAMES=0x7dfc\r\n')
    return total


def check(path, cores, limit, answer):
    args = boot.machine(path, tokens=limit, tmp=path.parent, cores=cores)
    require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
    proc = subprocess.Popen(args + ['-serial', 'stdio', '-display', 'none'],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        uart = boot.Uart(proc)
        uart.until(b'READY ')
        uart.until(b'release A/B')
        header = f'GGUF  bytes={path.stat().st_size} CPU={cores}'
        report(uart, [header, 'runs=0 errors=0 empty=0', 'tokens=0 total=0',
                      'us=0 tok/s=0.0', 'rows=' + '/'.join(['0'] * cores)])
        used = 0
        for runs in (1, 2):
            trial = sample(uart, 'Hi', cores)
            require(trial.text == answer, f'Unexpected fixture response {trial.text!r}')
            # Verify timing and throughput from raw ticks, without using the
            # rounded duration in the Pulse display to calculate the rate.
            us = 1_000_000 * trial.ticks // trial.hz
            rate = (limit * trial.hz * 10 + trial.ticks // 2) // trial.ticks
            total = report(uart, [header, f'runs={runs} errors=0 empty=0',
                          f'tokens={limit} total={runs * limit}',
                          f'us={us} tok/s={rate // 10}.{rate % 10}',
                          'rows=' + '/'.join(str(n) for n in trial.rows[:cores])], cores)
            require(0 < total - used <= (us + 1) * cores, f'Invalid per-core time {total - used} / {us}')
            used = total
        uart.send(b'q')
        uart.until(b'PARKED')
    finally:
        boot.stop(proc)
    print(f'PULSE AI PASS | GGUF, cores={cores}, tokens={limit}, timing, rows and session reset')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-pulse-ai-') as name:
        blob, matrices = fixture()
        model = Path(name) / 'fixture.gguf'
        model.write_bytes(blob)
        for cores, tokens in ((1, 1), (4, 8)):
            check(model, cores, tokens, reference(matrices, [1, 7], tokens))
