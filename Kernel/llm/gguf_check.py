"""Direkter Test des EL0-Rust-Decoders auf einem ARM64-Rechner."""
import argparse
import ctypes
import mmap
import platform
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time
from check import ROOT, toolchain, require


def compile_runner(tmp):
    cc, rustc = toolchain()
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


def run(runner, model, prompt, limit, capacity=48*1024*1024):
    text = prompt.encode('ascii')
    require(1 <= len(text) <= 128 and 0 <= limit <= 64, 'prompt length or token count')
    data = ctypes.create_string_buffer(416)
    data.raw = struct.pack('<Q128s256xQ16s', len(text),text,limit,b'x'*16)
    scratch = ctypes.create_string_buffer(capacity+16)
    scratch[capacity:] = b'z'*16
    ptr = ctypes.addressof(ctypes.c_ubyte.from_buffer(model)) if isinstance(model,mmap.mmap) else model
    n = runner(ptr, len(model), data, scratch, capacity)
    require(n <= 256 and data.raw[400:] == b'x'*16 and scratch.raw[capacity:] == b'z'*16,
            'result length or buffer guard')
    return data.raw[136:136+n].decode('ascii')


def offsets(blob):
    # Der Generator schreibt den ersten Tensor bei relativem Offset 0.
    # Die Testkopie im Sparse-File verändert nur diese relativen Adressen.
    from gguf_fixture import parameters, string
    start = 24 + sum(len(string(k))+4+len(v) for k, _, v in parameters())
    fields = []
    for _ in range(struct.unpack_from('<Q',blob,8)[0]):
        length = struct.unpack_from('<Q',blob,start)[0]
        rank_at = start + 8 + length
        rank = struct.unpack_from('<I',blob,rank_at)[0]
        offset_at = rank_at + 8 + 8*rank
        fields.append(offset_at)
        start = offset_at + 8
    return fields, (start+31) & -32


def self_test(runner, tmp):
    from gguf_fixture import fixture, reference
    blob, matrices = fixture()
    cases = [('Hi', [1,7],8), ('H',[1,6], 5), ('Hi Hi',[1,7,7],8), ('Hi',[1,7],1)]
    for prompt, ids, n in cases:
        result = run(runner,blob,prompt,n)
        expected = reference(matrices, ids, n)
        require(result == expected and result, f'{prompt} {result!r} != {expected!r}')
        print(f'GGUF ORACLE PASS | {prompt!r} | {n} steps | {result!r}')
    expected = run(runner,blob,'Hi',0)
    require(expected == reference(matrices,[1,7],8), 'default length')
    require(not run(runner,blob,'Hi',8,6*1024*1024), 'short scratch')
    require(not run(runner,blob,'H\x01',8), 'control character')
    fields, body = offsets(blob)
    invalid = [blob[:63], blob[:95], blob[:body], blob[:-1], blob[:4]+b'\x02'+blob[5:],
               blob.replace(b'llama',b'other',1)]
    for at, value in [(8, 2**64-1), (16, 2**64-1), (24,2**64-1),
                      (fields[0],1), (fields[0], 2**64-1), (fields[1],0),
                      (fields[0]-4, 99), (fields[0]-12,2**63)]:
        invalid.append(blob[:at]+struct.pack('<Q',value)+blob[at+8:])
    for index, bad in enumerate(invalid):
        require(not run(runner,bad,'Hi',1,8*1024*1024), f'invalid file {index}')
    print(f'GGUF BOUNDS PASS | {len(invalid)} bad files | short scratch | invalid input')
    # Die Lücke enthält keine Gewichte und belegt auf dem Testsystem keine Blöcke.
    with (tmp/'sparse.gguf').open('w+b') as f:
        sparse(f, blob)
        f.flush()
        with mmap.mmap(f.fileno(),0,access=mmap.ACCESS_COPY) as model:
            require(run(runner,model,'Hi',8)==expected, '64-bit tensor offsets')
            print(f'GGUF OFFSET PASS | {len(model)} logical bytes | sparse file')


def sparse(f, blob):
    fields, body = offsets(blob)
    header = bytearray(blob[:body])
    for offset in fields:
        old = struct.unpack_from('<Q',blob,offset)[0]
        struct.pack_into('<Q',header,offset,old+(1<<32))
    f.write(header)
    f.seek(body + (1 << 32))
    f.write(blob[body:])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('model',type=Path,nargs='?',help='lokales Modell, sonst Selbsttest')
    parser.add_argument('prompt', nargs='?', default='Once upon a time')
    parser.add_argument('--tokens', type=int, default=8)
    parser.add_argument('--fixture',type=Path,help='neue synthetische GGUF-Datei schreiben')
    parser.add_argument('--offset4g', action='store_true',
                        help='Tensoren in der Testdatei um 4 GiB verschieben')
    args = parser.parse_args()
    require(args.fixture or not args.offset4g, '--offset4g needs --fixture')
    if args.fixture:
        require(args.model is None,'choose a model or --fixture')
        from gguf_fixture import fixture, reference
        blob, matrices = fixture()
        with args.fixture.open('xb') as f:
            if args.offset4g:
                sparse(f, blob)
            else:
                f.write(blob)
            print(f"GGUF fixture | {f.tell()} bytes | 'Hi' | {reference(matrices, [1,7],8)!r}")
        return
    require(platform.machine().lower() in ('aarch64','arm64'),'ARM64 host required')
    with tempfile.TemporaryDirectory() as work:
        runner = compile_runner(Path(work))
        if args.model is None:
            self_test(runner, Path(work))
            return
        with args.model.open('rb') as f, mmap.mmap(f.fileno(),0,access=mmap.ACCESS_COPY) as model:
            require(model[:8]==b'GGUF\x03\0\0\0','GGUF v3 LE required')
            start = time.monotonic()
            reply = run(runner,model,args.prompt,args.tokens)
            print(f'{len(model)} bytes | {time.monotonic()-start:.3f}s | {reply!r}')
            require(bool(reply), 'unsupported model, rejected input or empty continuation')


if __name__ == '__main__':
    main()
