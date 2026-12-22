"""LumaOS 0.10.13. Ohne Optionen nur das ELF prüfen. Keine Zielbibliotheken."""
import argparse
import os
from pathlib import Path
import re
import selectors
import struct
import subprocess
import sys
import time

root = Path(__file__).resolve().parent
build = root / 'build'
image = build / 'kernel.elf'
OBJECTS = ['virt.o', 'cpu.o', 'user.o', 'kernel.o', 'programs.o']
PAGE = 4096
ENTRY = 0x40080000
POOL = 0x40200000
POOL_END = 0x48000000  # Ende des 4-KiB-Pools, unabhängig vom großen Modellbereich.
FRAMES = (POOL_END - POOL) // PAGE
FREE = FRAMES - 4  # EL1 behält vier Seitentabellen.
ESR_MASK = 0xfc00007f  # Exception Class, WnR und Fault Status Code
CPUS = 4
STACK_SIZE = 64 * 1024
STACK_STRIDE = PAGE + STACK_SIZE
EL1_FUNCTIONS = {'kernel_main', 'run_user', 'vectors_init', 'secondary_entry',
                 'secondary_main', 'start_cpu', 'gic_init', 'timer_init', 'timer_stop'}


def require(condition, reason):
    if not condition:
        raise SystemExit('FAIL ' + reason)


def aligned(value):
    return (value + PAGE - 1) & -PAGE


def verify_elf():
    raw = image.read_bytes()

    def get(fmt, offset):
        require(offset + struct.calcsize('<' + fmt) <= len(raw), 'truncated ELF')
        return struct.unpack_from('<' + fmt, raw, offset)

    def label(table, index):
        start, size = table[4:6]
        require(table[1] == 3 and index < size, 'string table index')
        end = raw.find(b'\0', start + index, start + size)
        require(end >= 0, 'unterminated name')
        return raw[start + index:end].decode('ascii')

    trace = (build / 'objects.txt').read_text().splitlines()
    require(trace == OBJECTS, f'unexpected link inputs {trace}')
    link_map = build / 'kernel.map'
    if link_map.exists():
        inputs = set(re.findall(r'(\S+):\(', link_map.read_text()))
        require(inputs - {'<internal>'} == set(OBJECTS), f'link map inputs {inputs}')

    require(raw[:7] == b'\x7fELF\x02\x01\x01', 'ELF64 little endian')
    kind, arch, ver, entry, poff, soff, _, eh, psz, pc, ssz, sc, sn = get('HHIQQQIHHHHHH', 16)
    require((kind, arch, ver, entry) == (2, 183, 1, ENTRY), 'machine or entry')
    require((eh, psz, pc, ssz) == (64, 56, 4, 64) and 0 < sn < sc, 'ELF layout')
    segments = [get('IIQQQQQQ', poff + i*psz) for i in range(pc)]
    require([p[1] for p in segments] == [5, 4, 6, 4], 'expected RX/R/RW/R')
    previous_end = ENTRY
    for ptype, flags, offset, addr, physical, size, mem, align in segments[:3]:
        require(ptype == 1, 'non-load program header, possible loader')
        require(addr == physical == aligned(previous_end), 'segment order or overlap')
        require(align == PAGE and offset % PAGE == 0, 'segment alignment')
        require(0 < mem and addr + mem <= POOL, 'reserved kernel memory range')
        require(size <= mem and offset + size <= len(raw), 'segment size')
        previous_end = addr + mem

    pt, flags, offset, addr, physical, size, mem, alignment = segments[3]
    require(pt == 1 and flags == 4 and addr == physical == POOL_END
            and 0 < size == mem <= 0x20200000 and alignment == PAGE and offset % PAGE == 0
            and offset >= segments[2][2]+segments[2][5] and offset + size <= len(raw),
            'EL0 binaries and weights segment')
    sections = [get('IIQQQQIIQQ', soff + i*ssz) for i in range(sc)]
    for sec in sections:
        require(sec[1] not in (4, 6, 9, 11, 19), 'dynamic or relocation section')
        require(sec[1] == 8 or sec[4] + sec[5] <= len(raw), 'truncated section')
    named = {label(sections[sn], sec[0]): sec for sec in sections}
    require(len(named) == sc, 'duplicate ELF section name')
    # .user ist im EL1-Identitätsmapping nur lesbar. Erst EL0 bildet sie RX ab.
    layout = {'.text': (0, 6), '.rodata': (1, 2), '.user': (1, 6),
              '.data': (2, 3), '.bss': (2, 3), '.programs': (3, 2)}
    require({'.text', '.rodata', '.user', '.bss'} <= named.keys(), 'missing section')
    for name, sec in named.items():
        if not sec[2] & 2:
            continue
        require(name in layout, 'unexpected allocated section ' + name)
        seg, flags = layout[name]
        require(sec[2] & 7 == flags, 'section flags ' + name)
        require(sec[1] == (8 if name == '.bss' else 1), 'section kind ' + name)
        p = segments[seg]
        delta = sec[3] - p[3]
        require(0 <= delta and delta + sec[5] <= p[6], 'memory placement ' + name)
        if sec[1] != 8:
            require(sec[4] == p[2] + delta and delta + sec[5] <= p[5], 'file placement ' + name)

    symtabs = [s for s in sections if s[1] == 2]
    require(len(symtabs) == 1, 'one static symbol table')
    s = symtabs[0]
    require(s[9] == 24 and s[5] % 24 == 0 and s[6] < sc, 'symbol table layout')
    symbols = {}
    user_size = 0
    for i in range(s[4] + 24, s[4] + s[5], 24):
        name, info, _, idx, value, length = get('IBBHQQ', i)
        key = label(sections[s[6]], name)
        require(idx != 0, 'unresolved symbol ' + key)
        if info >> 4:
            require(key not in symbols, 'duplicate global symbol ' + key)
            symbols[key] = value
            if key in EL1_FUNCTIONS:
                text = named['.text']
                require(info == 0x12 and idx < sc and sections[idx] == text and
                        value % 4 == 0 and length > 0 and length % 4 == 0 and
                        text[3] <= value < value + length <= text[3] + text[5],
                        'EL1 function placement ' + key)
        if key == 'user_entry':
            require(info == 0x12 and idx < sc and sections[idx] == named['.user'],
                    'user_entry must be global and in .user')
            user_size = length
    required = EL1_FUNCTIONS | {
        '_start', 'user_entry', '__text_end', '__user_start', '__user_end', '__ro_end',
        '__bss_start', '__bss_end', '__frame_records', '__stack_guard', '__stack_floor',
        '__stack_top', '__stacks_end', '__smp_state', '__smp_end'}
    require(required <= symbols.keys(), f'missing symbols {required - symbols.keys()}')
    sym = symbols
    require(sym['_start'] == named['.text'][3] == ENTRY, 'boot address')
    require(sym['__text_end'] == segments[1][3] == named['.rodata'][3], 'text boundary')
    require(len({sym[name] for name in EL1_FUNCTIONS}) == len(EL1_FUNCTIONS),
            'aliased EL1 entry points')
    user = named['.user']
    require(sym['user_entry'] == sym['__user_start'] == user[3] ==
            aligned(named['.rodata'][3] + named['.rodata'][5]), 'user page start')
    require(user[5] == PAGE and 0 < user_size <= PAGE and user_size % 4 == 0 and
            sym['__user_end'] == user[3] + user_size, 'user page extent')
    require(not any(raw[user[4] + user_size:user[4] + PAGE]), 'EL0 page padding')
    require(sym['__ro_end'] == user[3] + PAGE == segments[2][3], 'read-only boundary')
    require(named['.bss'][3] == sym['__bss_start'] <= sym['__bss_end'], 'BSS boundary')
    require(sym['__frame_records'] == aligned(sym['__bss_end']), 'frame records placement')
    require(sym['__stack_guard'] == sym['__frame_records'] + FRAMES * 16, 'frame records size')
    require(sym['__stack_floor'] == sym['__stack_guard'] + PAGE, 'EL1 stack guard')
    require(sym['__stack_top'] == sym['__stack_floor'] + STACK_SIZE, 'CPU 0 stack extent')
    require(sym['__stacks_end'] == sym['__stack_guard'] + CPUS * STACK_STRIDE,
            'expected four EL1 stacks and four guards')
    require(sym['__smp_state'] == sym['__stacks_end'] and sym['__smp_state'] % PAGE == 0 and
            sym['__smp_state'] + PAGE == sym['__smp_end'] == previous_end ==
            named['.bss'][3] + named['.bss'][5], 'SMP control page extent')
    previous = POOL_END
    for part in ('apps', 'llm', 'probe', 'weights_en', 'weights_fly', 'weights_script',
                 'kernel_literals', 'weights'):
        start, end = sym['__'+part+'_start'], sym['__'+part+'_end']
        require(start == (0x48200000 if part == 'weights' else aligned(previous))
                and previous <= start < end <= addr+mem, 'EL0 region ' + part)
        if part.startswith('weights'):
            filename = {'weights_en': 'model-en.bin', 'weights_fly': 'fly-model.bin',
                        'weights_script': 'script-model.bin', 'weights': 'model.bin'}[part]
            require(raw[offset+start-addr:offset+end-addr] == (root/'llm'/filename).read_bytes(),
                    'embedded model mismatch ' + filename)
            require(not any(raw[offset+end-addr:offset+aligned(end)-addr]), 'model page padding')
        elif part == 'kernel_literals':
            require(end <= sym['__weights_start'], 'kernel literal region')
        elif part != 'probe':
            require(end-start <= 0x80000, 'program extent')
            binary = build / (part+'.bin')
            if binary.is_file():
                require(raw[offset+start-addr:offset+end-addr] == binary.read_bytes(), 'embedded ' + part)
        previous = end
    require(aligned(previous) == addr+mem == sym['__programs_end'], 'EL0 pool boundary')
    print(f'ELF PASS | {len(raw)} bytes | AArch64 | entry {entry:#x} | ' + ' + '.join(trace))
    print('ELF PASS | 4 LOAD segments RX/R/RW/R | no dynamic loader | 0 undefined symbols')
    print(f'ELF PASS | user_entry {user[3]:#x} | EL0 {user_size} bytes | {FRAMES} frame records')
    print(f'ELF PASS | {CPUS} EL1 stacks of 64 KiB with 4 KiB guards | '
          f'SMP state {sym["__smp_state"]:#x}')


def number(text, key):
    match = re.search(r'(?:^| )' + key + r'=(0x[0-9a-fA-F]+|[0-9]+)(?: |$)', text)
    require(match, f'missing {key}: {text}')
    return int(match[1], 0)


def check_pool(text, free):
    require(text.startswith('FRAMES PASS owner double-free bounds scrub exhausted pressure ') and
            number(text, 'restored') == free, 'pool test: ' + text)


def verify_el0(lines, free):
    """Ereignisse nach PID prüfen. Die Reihenfolge hängt vom Timer ab."""
    private = [s for s in lines if s.startswith('EL0 private ')]
    require(len(private) == 1 and number(private[0], 'VA') == 0x80001000, 'private VA')
    a, b = (number(private[0], key) for key in ('frameA', 'frameB'))
    require(a != b and all(POOL + 4*PAGE <= addr < POOL_END and addr % PAGE == 0
                            for addr in (a, b)), 'invalid private frames')
    expected = {
        3: (0x9200000f, ENTRY), 4: (0x9200004f, 0x80000000),
        5: (0x8200000f, 0x80001000), 6: (0x92000007, 0x80010000),
        7: (0x92000047, 0x801fefff), 8: (0x92000007, 0x80010000),
        9: (0x9200000e, 0x09000000), 11: (0x9200000e, a),
        13: (0x9200000f, ENTRY),
    }
    ticks = {}
    for text in lines:
        if text.startswith('FAULT pid='):
            pid = number(text, 'pid')
            require(pid in expected, 'duplicate or unexpected ' + text)
            esr, far = expected.pop(pid)
            require((number(text, 'esr') ^ esr) & ESR_MASK == 0 and
                    number(text, 'far') == far, 'wrong syndrome or address: ' + text)
        elif text.startswith('PROCESS pid='):
            pid = number(text, 'pid')
            require(pid in (1, 2) and pid not in ticks, 'duplicate or unexpected ' + text)
            ticks[pid] = number(text, 'timer')
            require(number(text, 'threads') == 2 and ticks[pid] >= 2 and
                    number(text, 'yield') == 1, 'wrong thread or timer data: ' + text)
            require(all(number(text, key) == 1 for key in ('waits', 'wakes', 'cycles_denied')),
                    'incorrect blocking or cycle handling: ' + text)
    require(not expected, f'missing faults {list(expected)}')
    require(ticks.keys() == {1, 2}, 'missing process results')
    require(lines.count('BUDGET PASS infinite loop stopped after 8 IRQs') == 1, 'CPU budget')
    loops = [s for s in lines if s.startswith('BUDGET PASS syscall loop stopped calls=')]
    require(len(loops) == 1 and 0 < number(loops[0], 'calls') <= 8 * 64, 'syscall budget')
    require(lines.count('GROUP PASS stopping both threads') == 1, 'group termination')
    passed = [s for s in lines if s.startswith('EL0 PASS processes=')]
    require(len(passed) == 1 and number(passed[0], 'restored') == free, 'EL0 frame leak')
    require(number(passed[0], 'processes') == 13 and number(passed[0], 'faults') == 9
            and number(passed[0], 'workers') == 2, 'EL0 summary: ' + passed[0])
    return ticks[1], ticks[2]


def verify_smp(lines):
    """Ein eigener MPIDR und gemeldete EL0-Timerfortschritte je CPU."""
    require(len(lines) == CPUS + 2, 'expected four CORE lines followed by IPC and SMP')
    irqs = {}
    for line in lines[:CPUS]:
        record = re.fullmatch(
            r'CORE id=(0x[0-9a-fA-F]+) mpidr=(0x[0-9a-fA-F]+) processes=4 threads=16 '
            r'dispatches=(0x[0-9a-fA-F]+) irqs=(0x[0-9a-fA-F]+)', line)
        require(record, 'malformed CPU report: ' + line)
        cpu, mpidr, dispatch, ticks = (int(value, 16) for value in record.groups())
        require(cpu < CPUS and cpu not in irqs and mpidr < 1 << 64 and
                (mpidr & 0xff) == cpu, 'invalid or duplicate CPU: ' + line)
        require(64 <= dispatch <= 512 and dispatch % 16 == 0 and 32 <= ticks <= dispatch,
                'EL0 timer progress: ' + line)
        irqs[cpu] = ticks
    require(lines[-2] == 'IPC PASS messages=1024 capacity=16 denied=1 revoked=1 fifo=1',
            'channel test: ' + lines[-2])
    require(lines[-1] == f'SMP PASS cores=4 queues=4 threads=64 restored={FREE:#x}',
            'SMP summary or frame leak: ' + lines[-1])
    return tuple(irqs[cpu] for cpu in range(CPUS))


def verify_model(lines):
    require(len(lines) == 6 and lines[0] ==
            'MODEL shared VA=0x1000000000 offsets=0,0x100200000,0x1ffe00000 resident=0x600000',
            'model size, addresses or fault count')
    faults = [(0x92000006, 0x1100200000), (0x92000005, 0x1000000000),
              (0x9200004e, 0x1000000000), (0x8200000e, 0x11ffe00000)]
    for line, (syndrome, address) in zip(lines[1:-1], faults):
        require(line.startswith('MODEL FAULT ') and
                (number(line, 'esr') ^ syndrome) & ESR_MASK == 0 and
                number(line, 'far') == address, 'model protection fault: ' + line)
    expected = ('MODEL PASS virtual=8GiB pool=4GiB block=2MiB peak=6MiB '
                f'readers=2 faults=4 restored={FREE:#x}')
    require(lines and lines[-1] == expected, 'model summary or frame leak: ' + str(lines[-1:]))
    require(not any(line.startswith(('CORE ', 'IPC PASS', 'SMP PASS', 'MODEL PASS', 'ONLINE '))
                    for line in lines[:-1]), 'unexpected duplicate test output')


class Monitor:
    def __init__(self, process, reader):
        self.p = process
        self.reader = reader
        self.buffer = bytearray()
        self.trace = False

    def line(self):
        deadline = time.monotonic() + 10
        while b'\n' not in self.buffer:
            remaining = deadline - time.monotonic()
            require(remaining > 0 and self.reader.select(remaining), 'timeout waiting for UART')
            data = os.read(self.p.stdout.fileno(), 4096)
            require(data and len(self.buffer) < 65536, 'truncated UART output')
            self.buffer.extend(data)
        data, _, self.buffer = self.buffer.partition(b'\n')
        line = data.decode('ascii').strip()
        if self.trace:
            print(line)
        require(not line.startswith(('FAIL', 'FATAL', 'USER ERROR')), line)
        return line

    def send(self, command):
        if self.trace:
            print('> ' + command)
        self.p.stdin.write(command.encode('ascii'))
        self.p.stdin.flush()

    def expect(self, command, expected):
        self.send(command)
        result = self.line()
        require(result == expected, f'{command}: expected {expected}, got {result}')

    def through(self, prefix):
        lines = []
        for _ in range(256):
            lines.append(self.line())
            if lines[-1].startswith(prefix):
                return lines
        require(False, 'missing ' + prefix)

    def help(self):
        lines = self.through('READY ')
        require(all(t in lines[-1] for t in ('h help', 'l live', 'i frames', 'm memory',
                                            'r EL0', 't 64', 'u ', 'v ', 'q park')),
                'missing monitor commands')
        require(self.line().startswith('s status | a/b claim | w write A | x/y release A/B'),
                'missing page commands')
        return lines[:-1]

    def replay(self, free):
        self.send('r')
        result = verify_el0(self.through('EL0 PASS processes='), free)
        self.expect('i', f'FREE FRAMES={free:#x}')
        return result

    def replay_smp_model(self):
        self.send('u')
        verify_smp(self.through('SMP PASS'))
        self.expect('i', f'FREE FRAMES={FREE:#x}')
        self.send('v')
        verify_model(self.through('MODEL PASS'))
        self.expect('i', f'FREE FRAMES={FREE:#x}')


def snapshot(m, state):
    """Im Live-Modus kommen A und B in zwei aufeinanderfolgenden Zeilen."""
    m.send('s')
    result = []
    for label, status in (('A', state), ('B', 'running')):
        line = m.line()
        prefix = f'LIVE {label} {status}'
        if status == 'off':
            require(line == prefix, 'process still active: ' + line)
            result.append(None)
            continue
        match = re.fullmatch(prefix + r' irqs=(0x[0-9a-f]+) counters=(0x[0-9a-f]+(?:,0x[0-9a-f]+){3})', line)
        require(match, 'unexpected snapshot: ' + line)
        result.append((int(match[1], 16), *(int(n, 16) for n in match[2].split(','))))
    return tuple(result)


def progress(m, state, before):
    """Alle aktiven Zähler samt Timer müssen wachsen. Pausierte bleiben konstant."""
    previous = before
    for _ in range(40):
        # Der Host darf schneller als eine Gast-Zeitscheibe antworten.
        time.sleep(0.025)
        current = snapshot(m, state)
        advanced = True
        for i, values in enumerate(current):
            if i == 0 and state != 'running':
                require(values == before[i], f'A changed while {state}: {before} -> {current}')
                continue
            require(all(v >= p for v, p in zip(values, previous[i])), 'counter went backwards')
            advanced &= all(v > p for v, p in zip(values, before[i]))
        if advanced:
            return current
        previous = current
    require(False, f'live thread stalled ({state}): {before} -> {previous}')


def live_usage(m):
    m.send('u')
    loads = []
    for pid in (1, 2):
        line = m.line()
        match = re.fullmatch(rf'PULSE PID={pid:#x} CPU0=(\d+\.\d)%', line)
        require(match, 'unexpected CPU report: ' + line)
        loads.append(float(match[1]))
    require(m.line() == 'PULSE END' and sum(loads) <= 100.1, f'Invalid CPU shares {loads}')
    return loads


def test_live(m):
    zero = (0,) * 5
    m.send('l')
    require(m.line().startswith('LIVE s snapshot | '), 'live monitor missing')
    progress(m, 'running', (zero, zero))
    m.send('m')
    for pid in (1, 2):
        require(m.line() == f'PULSE PID={pid:#x} ram_KiB=36', 'Unexpected private pages')
    require(m.line() == 'PULSE END', 'Incomplete PID memory report')
    require(min(live_usage(m)) > 0, 'Expected time on CPU 0 for both PIDs')
    m.expect('p', 'LIVE A paused')
    live_usage(m)  # discard the interval containing the pause
    paused = progress(m, 'paused', snapshot(m, 'paused'))
    a, b = live_usage(m)
    require(a == 0 and b > 0, f'Paused PID charged for CPU time: {a}, {b}')
    m.expect('c', 'LIVE A continued')
    progress(m, 'running', paused)
    require(min(live_usage(m)) > 0, 'CPU time did not resume')
    m.expect('f', 'LIVE A fault requested')
    fault = m.line()
    require(fault.startswith('LIVE stopped pid=') and number(fault, 'pid') == 1
            and number(fault, 'threads') == 4 and number(fault, 'far') == ENTRY
            and (number(fault, 'esr') ^ 0x9200000f) & ESR_MASK == 0,
            'wrong live fault: ' + fault)
    _, active_b = progress(m, 'off', snapshot(m, 'off'))
    m.expect('n', 'LIVE A created')
    progress(m, 'running', (zero, active_b))
    m.expect('k', 'LIVE A killed')
    m.send('m')
    require(m.line() == 'PULSE PID=0x2 ram_KiB=36' and m.line() == 'PULSE END',
            'Killed PID retained private memory')
    progress(m, 'off', snapshot(m, 'off'))
    m.expect('x', f'LIVE closed restored={FREE:#x}')
    m.expect('i', f'FREE FRAMES={FREE:#x}')


FILES = 'LUMAFS PASS exFAT=32MiB files=3 blocks=3 indexed=8GiB payload=6MiB'


def multicore(m):
    m.expect('j', 'MULTI live cores=4 threads=64 | s counts | x leave')
    last = (0,) * CPUS
    for _ in range(2):
        for attempt in range(40):
            time.sleep(0.04)
            m.send('s')
            line = m.line()
            require(re.fullmatch(r'MULTI turns=0x[0-9a-f]+(,0x[0-9a-f]+){3}', line),
                    'invalid scheduler sample: ' + line)
            current = tuple(int(value, 16) for value in line.split('=')[1].split(','))
            if all(a >= b + 16 for a, b in zip(current, last)):
                last = current
                break
        else:
            require(False, 'no independent progress on all four CPUs')
    m.expect('x', f'MULTI closed restored={FREE:#x}')
    m.expect('i', f'FREE FRAMES={FREE:#x}')


def test_monitor(m, cpu, stress, trace):
    m.trace = trace
    lines = m.help()
    m.trace = False
    require(any(s.startswith('LumaOS 0.10.13 ') and 'AArch64 EL1' in s for s in lines), 'boot banner')
    start = next((i for i, line in enumerate(lines) if line.startswith('CORE ')), None)
    require(start is not None, 'missing SMP reports')
    first = lines[:start]
    require([s for s in first if s.startswith('ONLINE ')] == ['ONLINE cpus=4'], 'CPU startup')
    require('MMU PASS 4K TTBR0 EL1-RX WXN EL0-NX-data' in first, 'memory protection')
    pools = [s for s in first if s.startswith('FRAMES PASS')]
    require(len(pools) == 1, 'missing or duplicate pool test')
    require(first.count(FILES) == 1, 'missing LumaFS check')
    check_pool(pools[0], FREE)
    require('CRYPTO PASS RFC8439 XChaCha20-Poly1305 seal open reject' in first, 'AEAD self-test')
    ticks = verify_el0(first, FREE)
    core_ticks = verify_smp(lines[start:start + CPUS + 2])
    benchmark = lines.pop()
    result = re.fullmatch(r'LM SMP PASS cores=4 same=1 rows=(0x[0-9a-f]+(?:,0x[0-9a-f]+){3}) '
                          r'single=(0x[0-9a-f]+) multi=(0x[0-9a-f]+) hz=(0x[0-9a-f]+) '
                          f'restored={FREE:#x}', benchmark)
    require(result and all(int(v, 16) > 0 for v in result[1].split(',') + list(result.groups()[1:])),
            'four-core decoder')
    print(f'{cpu} | {benchmark}')
    require(lines[-1] == 'PROGRAM PASS apps=6 isolated=6 fp=clean weights=RO-NX timeout=1 '
            f'denied=7 restored={FREE:#x}', 'protected apps and runtime')
    print(f'{cpu} | {lines.pop()}')
    require(lines[-1] == f'INTENT PASS classes=4 el0=4 unknown=1 readonly=1 restored={FREE:#x}', 'protected classifier')
    verify_model(lines[start + CPUS + 2:-1])
    print(f'{cpu} | {lines[-1]}')
    print(f'{cpu} | BOOT PASS | EL0 IRQs {ticks} | 13 processes | 9 expected faults | {FREE} free frames')
    print(f'{cpu} | SMP PASS | EL0 timer IRQs per core {core_ticks} | 4 queues | 64 threads')
    print(f'{cpu} | IPC PASS | 1024 messages | capacity 16 | denial, revocation and FIFO')
    print(f'{cpu} | MODEL PASS | 8 GiB virtual | 4 GiB pool | 6 MiB peak | 2 readers | 4 faults')
    m.send('h')
    m.help()
    free, held = f'FREE FRAMES={FREE:#x}', f'FREE FRAMES={FREE-1:#x}'
    for cmd, expected in [('i', free), ('s', 'FREE ZERO'), ('w', 'DENIED'), ('a', 'OK'),
                          ('i', held), ('w', 'OK'), ('s', 'A DATA'), ('b', 'DENIED'),
                          ('y', 'DENIED'), ('s', 'A DATA')]:
        m.expect(cmd, expected)
    # Der belegte Frame darf beim Pooltest und beim EL0-Lauf nicht verloren gehen.
    m.send('m')
    check_pool(m.line(), FREE - 1)
    m.replay(FREE - 1)
    for cmd, expected in [('s', 'A DATA'), ('x', 'OK'), ('i', free), ('b', 'OK'),
                          ('s', 'B ZERO'), ('w', 'DENIED'), ('y', 'OK'), ('y', 'DENIED'),
                          ('s', 'FREE ZERO'), ('i', free), ('?', 'UNKNOWN')]:
        m.expect(cmd, expected)
    m.send('m')
    check_pool(m.line(), FREE)
    repeats = 1 if stress is None else stress
    for _ in range(repeats):
        m.replay_smp_model()
        if stress is not None:
            m.replay(FREE)
    m.trace = trace
    m.expect('d', FILES)
    print(f'{cpu} | LUMAFS PASS | 32 MiB exFAT | checked model index and contents')
    multicore(m)
    print(f'{cpu} | MULTI PASS | all four scheduler counters advanced twice')
    m.send('t')
    capacity = re.fullmatch(r'CAPACITY PASS processes=16 threads=64 dispatches=(0x[0-9a-f]+) '
                            rf'frames=0x91 restored={FREE:#x}', m.line())
    require(capacity, 'capacity report or frame leak')
    turns = int(capacity[1], 16)
    require(256 <= turns <= 2048 and turns % 64 == 0, 'capacity dispatch count')
    m.expect('i', free)
    print(f'{cpu} | CAPACITY PASS | 16 processes | 64 counters | {turns} dispatches | 145 frames')
    test_live(m)
    m.trace = False
    print(f'{cpu} | LIVE PASS | 8 counters | per-PID CPU, pause, resume, fault, restart, kill | {FREE} free frames')
    for text, app in [('Schreib eine Notiz', 'Notizen'), ('Wie viel Speicher ist frei', 'System'),
                      ('Was kann ich tun', 'Hilfe'), ('Zeig mir meine Dateien', 'Dateien'),
                      ('wie wird das wetter morgen', 'Kein Vorschlag'),
                      ('Hilfe'.ljust(64) + 'q', 'Kein Vorschlag')]:
        m.send('c' + text + '\r')
        require(m.line() == 'Luma > ' + text[:64].rstrip(), 'UART prompt or input length')
        require(m.line() == 'LUMA ' + app, 'wrong serial inference result')
        m.expect('i', f'FREE FRAMES={FREE:#x}')
    print(f'{cpu} | LUMA PASS | 6 console requests, frame balance OK')
    for prompt, answer in [('Was ist ein Kernel?', 'Der Kernel verwaltet Speicher, Prozesse und Geraete.'),
                           ('Was ist ein Thread?', 'Ein Thread teilt den Speicher seines Prozesses.'),
                           ('Wie funktioniert eine Sandbox?', 'Eine Sandbox begrenzt die Rechte eines Programms.'),
                           ('Was ist LumaOS?', 'LumaOS ist ein experimentelles Betriebssystem fuer ARM64.'),
                           ('Wie speichere ich eine Notiz?', 'Oeffne Notizen und klicke auf Speichern.'),
                           ('', ''), ('!!!!!', ''), ('a'*129, '')]:
        m.send('e' + prompt + '\r')
        require(m.line() == ('Luma LM > ' + prompt[:128]).strip(), 'LM prompt')
        result = m.line()
        require(result == ('LM TEXT ' + answer if answer else 'LM EMPTY'), 'LM output ' + result)
        m.expect('i', f'FREE FRAMES={FREE:#x}')
    print(f'{cpu} | LM PASS | 5 generations, 3 rejections, frame balance OK')
    m.expect('q', 'PARKED')
    print(f'{cpu} | MONITOR PASS | 2 pool tests | {(stress or 0) + 1} EL0 replays | '
          f'{repeats} SMP/IPC and model replays | frame balance OK')


def boot(cpu, stress, trace):
    qemu = os.getenv('QEMU') or 'qemu-system-aarch64'
    args = [qemu, '-machine', 'virt,gic-version=2', '-accel', 'tcg,thread=multi',
            '-cpu', cpu, '-m', '8192', '-smp', str(CPUS),
            '-nographic', '-nodefaults', '-monitor', 'none', '-serial', 'stdio',
            '-nic', 'none', '-kernel', str(image),
            '-device', 'loader,addr=0xc300d048,data=1,data-len=8']
    p = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        with selectors.DefaultSelector() as reader:
            reader.register(p.stdout, selectors.EVENT_READ)
            test_monitor(Monitor(p, reader), cpu, stress, trace)
    finally:
        if p.poll() is None:
            p.terminate()
        try:
            p.wait(timeout=3)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
        if p.returncode or sys.exc_info()[0]:
            print(p.stderr.read().decode(errors='replace'), file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--boot', action='store_true', help='QEMU-Tests auf Cortex-A53 und A72')
    parser.add_argument('--trace', action='store_true',
                        help='ersten Start und Live-Protokoll ausgeben, schließt --boot ein')
    parser.add_argument('--stress', type=int, metavar='N',
                        help='je CPU-Modell zusätzlich N Durchgänge u, v und r, schließt --boot ein')
    args = parser.parse_args()
    if args.stress is not None and args.stress < 0:
        parser.error('N muss mindestens 0 sein')
    verify_elf()
    if args.boot or args.stress is not None or args.trace:
        for cpu in ('cortex-a53', 'cortex-a72'):
            boot(cpu, args.stress, args.trace and cpu == 'cortex-a53')


if __name__ == '__main__':
    try:
        main()
    except (OSError, UnicodeError) as error:
        raise SystemExit(f'FAIL {error}') from error
