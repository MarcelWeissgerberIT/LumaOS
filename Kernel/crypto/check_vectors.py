"""Zusätzliche AEAD-Funktionstests in einer privaten Kernelkopie ausführen."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import selectors
import shutil
import struct
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
# Beide SHA-256-Werte binden die Testkopie an die dokumentierten Daten.
FILES = (
    ('chacha20_poly1305_test.json', 12, 'fe61d25f90e1bde4461d00eafe61049e5f29bd999f36b766df9cda90906ad53d'),
    ('xchacha20_poly1305_test.json', 24, 'a79de072571b90eb40c3a63ce0c7f75dcb4b62323c8870228e1f61dcc61d63a9'),
)


def encode(directory):
    out = bytearray()
    count = 0
    for name, size, digest in FILES:
        content = (directory / name).read_bytes()
        if sha256(content).hexdigest() != digest:
            raise ValueError(f'Abweichende Prüfsumme für {name}')
        for group in json.loads(content)['testGroups']:
            if group['ivSize'] != size * 8:
                continue
            for t in group['tests']:
                key, iv, msg, aad, ct, tag = (bytes.fromhex(t[k]) for k in
                                              ('key', 'iv', 'msg', 'aad', 'ct', 'tag'))
                out += struct.pack('<5Q', t['tcId'], size, len(msg), len(aad), t['result'] == 'valid')
                out += key + iv + aad + msg + ct + tag
                count += 1
    return struct.pack('<Q', count) + out


def build(tmp):
    # Keine Bilder des Benutzers, Schlüssel, Laufwerke oder Buildreste kopieren.
    for src in ROOT.rglob('*'):
        rel = src.relative_to(ROOT)
        if 'build' in rel.parts or src.is_symlink() or not src.is_file():
            continue
        if (src.suffix not in ('.rs', '.inc', '.S', '.ld', '.sh')
                and rel.as_posix() not in ('llm/model.bin', 'llm/model-en.bin', 'locales/compile.py')
                and not (rel.parts[0] == 'locales' and src.suffix == '.json')):
            continue
        dst = tmp / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dst)
    with (tmp / 'crypto.rs').open('a') as f:
        f.write('\nmod corpus;\n')
    test = tmp / 'crypto' / 'tests.rs'
    source = test.read_text()
    start = 'pub fn test(frames: &mut Frames) {'
    if source.count(start) != 1:
        raise ValueError('Einstieg für den zusätzlichen Selbsttest fehlt')
    test.write_text(source.replace(start, start + '\n    super::corpus::verify(frames);'))
    subprocess.run(['sh', 'build.sh'], cwd=tmp, timeout=120, check=True)


def run(tmp, cpu):
    args = [os.environ.get('QEMU', 'qemu-system-aarch64'), '-machine', 'virt,gic-version=2',
            '-cpu', cpu, '-accel', 'tcg,thread=multi', '-m', '8192', '-smp', '4',
            '-display', 'none', '-nodefaults', '-monitor', 'none', '-nic', 'none',
            '-serial', 'stdio', '-kernel', 'build/kernel.elf', '-device',
            'loader,file=vectors.bin,addr=0xf2000000,force-raw=on']
    proc = subprocess.Popen(args, cwd=tmp, stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    expected = b'WYCHEPROOF PASS valid=502 rejected=120'
    log = bytearray()
    try:
        deadline = time.monotonic() + 30
        with selectors.DefaultSelector() as sel:
            sel.register(proc.stdout, selectors.EVENT_READ)
            while sel.select(max(0, deadline - time.monotonic())):
                chunk = os.read(proc.stdout.fileno(), 8192)
                if not chunk or len(log) > 65536 or time.monotonic() > deadline:
                    break
                log.extend(chunk)
                if b'FAIL ' in log or b'FATAL ' in log:
                    break
                if expected in log and b'CRYPTO PASS' in log:
                    print(cpu, expected.decode())
                    return
        raise RuntimeError(log.decode(errors='replace'))
    finally:
        if proc.poll() is None:
            proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='Lokales Wycheproof-Verzeichnis testvectors_v1')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-aead-') as name:
        tmp = Path(name)
        (tmp / 'vectors.bin').write_bytes(encode(args.directory))
        build(tmp)
        for cpu in ('cortex-a53', 'cortex-a72'):
            run(tmp, cpu)
