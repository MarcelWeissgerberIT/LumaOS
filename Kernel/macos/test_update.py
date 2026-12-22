"""Offline update lifecycle with a copied Finder app and a temporary signing key.

Build the desktop bundle and build/LumaPublish first. Run from Kernel with
HOST_RUSTC set to the macOS compiler. No installed app or user volume is used.
"""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile
import time

# The QEMU wrapper starts Python in isolated mode.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_bundle import APP, DATA, ROOT, network_guard, require, session


def qemu(args):
    """Enforce an offline, windowless guest and record which kernel really ran."""
    binary = os.environ['LUMA_TEST_QEMU']
    if args == ['-help']:
        os.execv(binary, [binary, *args])
    require(args.count('-display') == 1 and '-full-screen' not in args, 'Ambiguous display')
    display = args.index('-display') + 1
    if '-kernel' in args:
        tmp = Path(os.environ['TMPDIR'])
        home = tmp / 'Home'
        require(Path.home() == home, 'Expected disposable HOME')
        data = home / DATA
        updates = data / 'Updates'
        require(args[display] == 'cocoa,full-screen=on,zoom-to-fit=on', 'Expected Cocoa scaling')
        args[display] = 'none'
        network_guard(args, tmp)
        require(args.count('-blockdev') == 1, 'Expected one private drive')
        disk = Path(json.loads(args[args.index('-blockdev') + 1])['file']['filename']).resolve()
        image = Path(args[args.index('-kernel') + 1]).resolve()
        service = os.environ['LUMA_SERVICE']
        trial = service == '7'
        allowed = {tmp / 'LumaOS.app/Contents/Resources/Kernel/build/kernel.elf',
                   updates / 'system-1010.elf', updates / 'system-1011.elf'}
        require(image in allowed, 'Unknown guest kernel')
        if trial:
            require(disk == updates / 'trial.img', 'Trial opened the original drive')
        else:
            require(disk.parent == data and (disk.name == 'LumaFS-0.6.img'
                    or disk.name.startswith('.luma06-')), 'Unexpected user drive')
        with (tmp / 'launches').open('a') as log:
            print(service, image.name, file=log)
        if trial and image.name == 'system-1011.elf' and os.environ.get('LUMA_TEST_FAIL') == '1':
            # No VM, socket or serial output for the failing attempt. The
            # supervisor must restart the previous release in this launch.
            sys.exit(1)
        serial = args.index('-serial')
        require(args[serial+1] == 'stdio', 'Missing guest login handshake')
        args[serial:serial+2] = ['-chardev', f'stdio,id=uart,signal=off,logfile={tmp}/uart.log',
                                '-serial', 'chardev:uart']
        args += ['-qmp', f'unix:{tmp}/qmp.sock,server=on,wait=off']
    require(args[args.index('-display') + 1] == 'none', 'Refusing graphical QEMU')
    os.execv(binary, [binary, *args])


def fingerprint(path):
    """Include the whole sparse image, not just its header or apparent size."""
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        info = os.fstat(stream.fileno())
        for chunk in iter(lambda: stream.read(4 << 20), b''):
            digest.update(chunk)
    return info.st_dev, info.st_ino, digest.digest()


def launcher(tmp, app, publisher):
    """Only this disposable app trusts the randomly generated test key."""
    source = app / 'Contents/Resources/Kernel'
    public = source / 'update/preview.pub'
    exe = app / 'Contents/MacOS/LumaOS'
    require(not any(p.is_symlink() for p in app.rglob('*')), 'Unexpected app symlink')
    original = public.read_bytes()
    private = tmp / 'test.seed'
    public.unlink()
    subprocess.run([publisher, 'keygen', private, public], check=True, timeout=15)
    require(len(original) == 32 and public.read_bytes() != original, 'Missing test key')
    exe.unlink()
    subprocess.run([os.environ.get('HOST_RUSTC', 'rustc'), '--edition=2021', '-Dwarnings',
                    '-C', 'opt-level=s', '-C', 'panic=abort', '-C', 'link-arg=-Wl,-S',
                    '--crate-name', 'luma_desktop', 'macos/main.rs', '-o', exe],
                   cwd=source, check=True, timeout=120)
    require(b'LUMA_NO_GUIDE' in exe.read_bytes(), 'Launcher may open a window')
    subprocess.run(['/usr/bin/codesign', '--force', '--sign', '-', '--timestamp=none', app],
                   check=True, timeout=60)
    verify = ['/usr/bin/codesign', '--verify', '--strict', app]
    subprocess.run(verify, check=True, timeout=30)
    original_kernel = (source / 'build/kernel.elf').read_bytes()
    marker = b'LumaOS 0.10.9 | AArch64 EL1 '
    require(marker in original_kernel, 'Missing baseline banner')
    stamp = int(time.time())
    for seq in (1010, 1011):
        # Distinct signed fixtures identify the selected image on UART,
        # without touching the application or its built-in baseline.
        kernel = tmp / f'{seq}.elf'
        # Going from patch 9 to 10 consumes the space before the next
        # separator. Inserting a byte would shift the ELF's linked data.
        banner = f'LumaOS 0.10.{seq-1000} | AArch64 EL1'.encode().ljust(len(marker))
        require(len(banner) == len(marker), 'Test banner exceeds its linked storage')
        kernel.write_bytes(original_kernel.replace(marker, banner))
        subprocess.run([publisher, 'sign', private, 'desktop-arm64', f'0.10.{seq-1000}',
                        str(seq), str(stamp), str(stamp+3600), kernel, tmp / f'{seq}.luma'],
                       check=True, timeout=30)
    private.unlink()
    return exe, tmp / '1010.elf', verify


def login(vm, password, new=False, trial=False):
    if new:
        vm.wait('ACCOUNT NAME')
        vm.type('river\n')
        vm.wait('ACCOUNT PASSWORD')
        vm.type(password + '\n')
        vm.wait('ACCOUNT REPEAT')
    else:
        vm.wait('ACCOUNT AUTH')
        require('ACCOUNT NAME' not in vm.log(), 'Lost the previous account')
    vm.type(password + '\n')
    vm.wait('ACCOUNT OPEN', 120)
    vm.wait('UNLOCK PASS', 120)
    vm.wait('READY desktop devices=0x2', 120)
    if trial:
        vm.wait('UPDATE COMMIT READY', 60)
        vm.wait('UPDATE COMMIT PASS', 60)
    else:
        require('UPDATE COMMIT READY' not in vm.log(), 'Unexpected trial')
    vm.key('p', 'ctrl')
    vm.wait('WM PULSE')
    require(password not in vm.log(), 'Test passphrase in UART')


def run(tmp, bundle=APP, mode=''):
    sys.path.insert(0, str(ROOT))
    home = tmp / 'Home'
    home.mkdir(mode=0o700)
    app = tmp / 'LumaOS.app'
    shutil.copytree(bundle, app, symlinks=True)
    exe, kernel, verify = launcher(tmp, app, ROOT / 'build/LumaPublish')
    real = shutil.which(os.environ.get('QEMU') or 'qemu-system-aarch64')
    require(real, 'Set QEMU to the ARM64 emulator executable')
    wrapper = tmp / 'qemu'
    wrapper.write_text('#!/bin/sh\nexec "$LUMA_PYTHON" -I -B "$LUMA_TEST_SCRIPT" --qemu "$@"\n')
    wrapper.chmod(0o700)
    env = dict(HOME=str(home), CFFIXED_USER_HOME=str(home), TMPDIR=str(tmp),
               PATH='/usr/bin:/bin:/usr/sbin:/sbin', LUMA_NO_GUIDE='1', QEMU=str(wrapper),
               LUMA_PYTHON=sys.executable, LUMA_TEST_SCRIPT=str(Path(__file__).resolve()),
               LUMA_TEST_QEMU=str(Path(real).resolve()), LUMA_TEST_MODE=mode)
    disk = home / DATA / 'LumaFS-0.6.img'
    updates = disk.parent / 'Updates'
    trial = updates / 'trial.img'
    backup = updates / 'before-1010.img'

    def cli(*args, reject=False):
        require(args[0] in ('status', 'verify', 'install'), 'Refusing an online operation')
        result = subprocess.run([exe, '--update', *args], env=env, cwd=tmp, timeout=30,
                                stdin=subprocess.DEVNULL, capture_output=True, text=True)
        require(result.returncode == int(reject), f'Update {args[0]} failed {result.stderr}')
        return result.stdout

    def status(active, highest, staged=0, failed=0):
        line = f'active={active} highest={highest} staged={staged} failed={failed} auto=false'
        require(line in cli('status').splitlines(), f'Unexpected journal, expected {line}')
        require(not trial.exists(), 'Stale trial after session')

    @contextmanager
    def launch(*expected, fail=False):
        log = tmp / 'launches'
        log.write_text('')
        with session(exe, dict(env, LUMA_TEST_FAIL=str(int(fail))), tmp) as vm:
            require(log.read_text().splitlines() == list(expected), 'Unexpected boot sequence')
            version = '0.10.9' if expected[-1].endswith(' kernel.elf') else '0.10.10'
            require(f'LumaOS {version} | AArch64 EL1' in vm.log(), 'Guest ran the wrong image')
            yield vm

    password = secrets.token_hex(10)
    first, second = tmp / '1010.luma', tmp / '1011.luma'
    status(1009, 1009)
    with launch('1 kernel.elf') as vm:
        login(vm, password, new=True)
    initial = fingerprint(disk)
    cli('verify', first, kernel)
    for artifact, other in [(kernel, first), (first, kernel)]:
        broken = tmp / 'damaged'
        data = bytearray(artifact.read_bytes())
        data[-1] ^= 1
        broken.write_bytes(data)
        pair = (other, broken) if artifact == kernel else (broken, other)
        cli('install', *pair, reject=True)
        status(1009, 1009)
    require(not (updates / 'system-1010.elf').exists(), 'Damaged bytes reached staging')
    print('UPDATE APP PASS | private account, changed kernel and changed signature rejected')

    cli('install', first, kernel)
    status(1009, 1010, staged=1010)
    with launch('7 system-1010.elf') as vm:
        vm.wait('ACCOUNT AUTH')
        cli('status', reject=True)  # concurrent access is locked
    status(1009, 1010, staged=1010)
    require(not backup.exists() and fingerprint(disk) == initial, 'Canceled trial changed disk')
    print('UPDATE CANCEL PASS | pre-login exit, unchanged original, retry pending')

    with launch('7 system-1010.elf') as vm:
        login(vm, password, trial=True)
    status(1010, 1010)
    require(fingerprint(backup) == initial and disk.stat().st_ino != initial[1],
            'Original not retained on commit')
    with launch('8 system-1010.elf') as vm:
        login(vm, password)
    status(1010, 1010)
    print('UPDATE COMMIT PASS | authenticated guest, durable switch, backup, second login')

    previous = fingerprint(disk)
    cli('install', second, tmp / '1011.elf')
    status(1010, 1011, staged=1011)
    with launch('7 system-1011.elf', '5 system-1010.elf', fail=True) as vm:
        vm.wait('ACCOUNT AUTH')
        require(fingerprint(disk) == previous, 'Failed trial modified the active disk')
        login(vm, password)
    status(1010, 1011, failed=1011)
    cli('install', first, kernel, reject=True)
    require(not (updates / 'before-1011.img').exists(), 'Failed trial switched the disk')
    require(fingerprint(backup) == initial, 'Recovery changed the backup')
    require(not (updates / 'auto').exists(), 'Automatic checks unexpectedly enabled')
    subprocess.run(verify, check=True, timeout=30)
    print('UPDATE RECOVERY PASS | failed candidate, automatic prior release, encrypted login')


if __name__ == '__main__':
    if sys.argv[1:2] == ['--qemu']:
        qemu(sys.argv[2:])
    with tempfile.TemporaryDirectory(prefix='luma-update-', dir='/tmp') as folder:
        run(Path(folder).resolve(), mode=' '.join(sys.argv[1:]))
