"""ARM64-Threadprobe im Gast mit einem privaten temporären LumaFS-Laufwerk."""
import contextlib
import io
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import launch


def build(tmp):
    compiler = os.environ.get('RUSTC')
    linker = os.environ.get('LLD')
    if not linker:
        if not compiler and shutil.which('rustup'):
            compiler = subprocess.check_output(
                ['rustup', 'which', '--toolchain', 'nightly-2025-03-01', 'rustc'], text=True).strip()
        compiler = compiler or 'rustc'
        version = subprocess.check_output([compiler, '-vV'], text=True)
        host = next(line[6:] for line in version.splitlines() if line.startswith('host: '))
        sysroot = subprocess.check_output([compiler, '--print', 'sysroot'], text=True).strip()
        linker = Path(sysroot) / 'lib/rustlib' / host / 'bin/rust-lld'
    obj = tmp / 'probe.o'
    elf = tmp / 'threads'
    subprocess.run([os.environ.get('CLANG', 'clang'), '-target', 'aarch64-linux-gnu',
                    '-c', ROOT / 'linux/thread_probe.S', '-o', obj], check=True)
    subprocess.run([linker, '-flavor', 'gnu', '-m', 'aarch64elf', '-static', '-z', 'norelro',
                    '-z', 'max-page-size=4096', '-z', 'separate-code', '-z', 'noexecstack',
                    '--no-dynamic-linker', '-e', '_start', obj, '-o', elf], check=True)
    return elf


def run(tmp):
    elf = build(tmp)
    disk = tmp / 'test.img'
    password = secrets.token_hex(18)
    parser = launch.options(True)

    def cli(*args):
        opts = parser.parse_args(args)
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = launch.start(opts, disk, lambda _: password)
        return code, out.getvalue(), err.getvalue()

    cli('--install-app', str(elf))
    result = cli('--run-app', 'threads')
    if result != (0, 'THREADS PASS\n', ''):
        raise RuntimeError(f'Threadprobe fehlgeschlagen {result!r}')
    print('THREADS PASS | clone, TLS, futex, socketpair, eventfd, epoll, clear_tid, exit_group')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-threads-') as name:
        run(Path(name))
