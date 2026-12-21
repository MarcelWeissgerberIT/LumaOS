"""Offline round trip from a private Git main through an encrypted guest project."""
import os
from pathlib import Path
import pty
import secrets
import subprocess
import tempfile
import termios
import time

import desktop
from test_code import (session, guest, click, op, RUN, W, save, git_view,
                       commit, tab, EXPORT, MESSAGES)
from test_system import require

ROOT = Path(__file__).resolve().parent
MAIN = b'mod math;\nfn main() {\n    println!("{}", math::add(19, 23));\n}\n'
MATH = b'pub fn add(a: i32, b: i32) -> i32 { a + b }\n'
CHANGE = '// updated\n'


def run(tmp):
    # The test-only transport substitutes a bare local repo for GitHub.
    # An isolated pseudo terminal supplies only a random test password.
    kernel = ROOT / 'build/macos/LumaOS.app/Contents/Resources/Kernel'
    require((kernel / 'build/kernel.elf').read_bytes() == (ROOT / 'build/kernel.elf').read_bytes(),
            'Run sh macos/build.sh first')
    remote = tmp / 'origin.git'
    data = tmp / 'Library/Application Support/LumaOS'
    data.mkdir(parents=True, mode=0o700)
    disk = data / 'LumaFS-0.6.img'
    secret = secrets.token_hex(24)
    test = tmp / 'bridge'
    subprocess.run([os.environ.get('HOST_RUSTC', 'rustc'), '--edition=2021', '-Dwarnings',
                    '--test', '-O', 'macos/main.rs', '-o', test], cwd=ROOT, check=True)

    def password(new):
        return secret

    def git(*args):
        env = dict(PATH=os.defpath, HOME=str(tmp), GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_CONFIG_NOSYSTEM='1', GIT_ATTR_NOSYSTEM='1', GIT_TERMINAL_PROMPT='0',
                   GIT_ALLOW_PROTOCOL='file', LC_ALL='C')
        return subprocess.check_output(['/usr/bin/git', '-c', 'core.hooksPath=/dev/null',
                                        '-c', 'user.name=Test', '-c', 'user.email=test@luma.invalid',
                                        *args], env=env, cwd=tmp, timeout=15)

    def transfer(action, name, success=True):
        env = dict(os.environ, HOME=str(tmp), LUMA_TEST_GIT_DIR=str(remote),
                   LUMA_TEST_KERNEL=str(kernel), LUMA_TEST_GIT_OP=action, LUMA_TEST_GIT_NAME=name)
        master, slave = pty.openpty()
        try:
            with subprocess.Popen([test, '--ignored', '--exact', 'github::tests::local_transfer',
                                   '--nocapture'], env=env, cwd=tmp, stdin=slave, start_new_session=True,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as proc:
                deadline = time.monotonic() + 40
                while proc.poll() is None and time.monotonic() < deadline:
                    if not termios.tcgetattr(slave)[3] & termios.ECHO:
                        os.write(master, (secret + '\n').encode())
                        break
                    time.sleep(.025)
                else:
                    proc.kill()
                    raise RuntimeError('No private unlock prompt')
                log = proc.communicate(timeout=90)[0]
                require(secret.encode() not in log, 'Unexpected test password in output')
                require((proc.returncode == 0) == success, log.decode(errors='replace')[-1000:])
        finally:
            os.close(master)
            os.close(slave)

    git('init', '-q', '--bare', '-b', 'main', remote)
    git('init', '-q', '-b', 'main', 'source')
    for name, blob in [('main.rs', MAIN), ('math.rs', MATH), ('Atlas.md', 'März\n'.encode())]:
        (tmp / 'source' / name).write_bytes(blob)
    git('-C', 'source', 'add', '.')
    git('-C', 'source', 'commit', '-qm', 'Base')
    git('-C', 'source', 'push', '-q', remote, 'main')
    base = git('-C', remote, 'rev-parse', 'main')
    with guest(disk, password):
        pass
    transfer('pull', 'Atlas')
    transfer('pull', 'Atlas', False)
    print('CODE PULL PASS | new project, duplicate refused')
    with session(disk, password, '') as vm:
        desktop.expect_event(vm, lambda: vm.key('f4'), 'WM OPEN id=0x4')
        for text in ['Atlas', 'main.rs']:
            vm.key('f')
            vm.type(text)
            vm.key('ret')
            desktop.file_action(vm, 'ret', 5)
        require(f'WM LOAD bytes={len(MAIN):#x}' in vm.log(), 'Wrong project member')
        vm.type(CHANGE)
        save(vm, MAIN + CHANGE.encode())
        op(vm, RUN, lambda: click(vm, W - 76, 76))
        git_view(vm)
        commit(vm, 0)
        tab(vm, EXPORT)
    transfer('push', 'Repo1.bundle')
    require(git('-C', remote, 'rev-parse', 'main^') == base, 'Wrong Git parent')
    require(git('-C', remote, 'show', 'main:main.rs') == MAIN + CHANGE.encode(), 'Wrong edited file')
    require(git('-C', remote, 'show', 'main:math.rs') == MATH, 'Wrong sibling file')
    require(git('-C', remote, 'show', 'main:Atlas.md') == 'März\n'.encode(), 'Wrong UTF-8 data')
    require(git('-C', remote, 'log', '-1', '--format=%s').decode().strip() == MESSAGES[0], 'Subject')
    git('-C', remote, 'fsck', '--strict', '--full')
    print('CODE PUSH PASS | original Git parent, guest Rust run, edit, all three files, strict fsck')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(dir='/tmp', prefix='luma-git-') as name:
        run(Path(name).resolve())
