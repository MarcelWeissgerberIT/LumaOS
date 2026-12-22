"""Exercise the built Finder executable with a private home and no windows."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import secrets
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / 'build/macos/LumaOS.app'
DATA = Path('Library/Application Support/LumaOS')


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def network_guard(args, tmp):
    """Verify the requested adapter and block external traffic during tests."""
    mode = os.environ.get('LUMA_TEST_MODE', '')
    gate = 'loader,addr=0xc300d098,data=0x1,data-len=8'
    require((gate in args) == (mode == '--zunder'), 'Unexpected browser approval flag')
    tables = [arg for arg in args if ',addr=0xc9040000,' in arg]
    if mode not in ('--zunder', '--network'):
        require(args.count('-nic') == 1 and args[args.index('-nic') + 1] == 'none'
                and '-netdev' not in args and not tables, 'Expected offline guest')
        return
    require(args.count('-netdev') == 1 and 'virtio-net-device,netdev=internet' in args
            and '-nic' not in args, 'Missing the Zunder adapter')
    adapter = args.index('-netdev') + 1
    require(args[adapter] == 'user,id=internet,ipv6=off', 'Unexpected adapter')
    require(len(tables) == 1, 'Expected exactly one CA table')
    path = Path(tables[0].removeprefix('loader,file=').split(',addr=')[0])
    require(path.parent.parent == tmp and path.name == 'tls-roots.bin', 'Unexpected CA path')
    raw = path.read_bytes()
    require(raw[:8] + bytes(8) + raw[16:] ==
            (tmp / 'LumaOS.app/Contents/Resources/Kernel/net/roots.bin').read_bytes(),
            'CA table differs from the bundle')
    require(abs(time.time() - int.from_bytes(raw[8:16], 'little')) < 60, 'Stale CA clock')
    args[adapter] += ',restrict=on'
    args += ['-object', f'filter-dump,id=traffic,netdev=internet,file={tmp}/traffic.pcap']


def qemu(args):
    """Keep the real launcher's UART handshake. Add a private QMP socket for keys."""
    binary = os.environ['LUMA_TEST_QEMU']
    if args == ['-help']:
        os.execv(binary, [binary, *args])
    if '-kernel' in args:
        tmp = Path(os.environ['TMPDIR'])
        require('-full-screen' not in args and args.count('-display') == 1, 'Ambiguous display')
        display = args.index('-display')
        require(args[display+1] == 'cocoa,full-screen=on,zoom-to-fit=on',
                'Expected full-screen Cocoa display with guest scaling')
        network_guard(args, tmp)
        # Preserve the screen hint selected by the real Finder starter.
        # Replacing Cocoa below only suppresses the physical test window.
        prefix = 'loader,addr=0xc300d088,data='
        hints = [int(a[len(prefix):].split(',')[0], 16) for a in args if a.startswith(prefix)]
        require(len(hints) <= 1, 'Duplicate viewport')
        (tmp / 'screen-size').write_text(str(hints[0] if hints else 0))
        require(args.count('-blockdev') == 1, 'Expected a single disposable drive')
        image = json.loads(args[args.index('-blockdev') + 1])['file']['filename']
        require(Path(image).resolve().parent == Path.home() / DATA, 'Unexpected volume path')
        require(Path(args[args.index('-kernel') + 1]).resolve() ==
                tmp / 'LumaOS.app/Contents/Resources/Kernel/build/kernel.elf', 'Wrong kernel')
        del args[display:display+2]
        i = args.index('-serial')
        require(args[i + 1] == 'stdio', 'Missing guest login handshake')
        args[i:i+2] = ['-chardev', f'stdio,id=uart,signal=off,logfile={tmp}/uart.log',
                       '-serial', 'chardev:uart']
        args += ['-display', 'none', '-qmp', f'unix:{tmp}/qmp.sock,server=on,wait=off']
    require(args[args.index('-display') + 1] == 'none', 'Refusing a graphical QEMU launch')
    os.execv(binary, [binary, *args])


@contextmanager
def session(exe, env, tmp):
    from guest import Guest
    address = tmp / 'qmp.sock'
    address.unlink(missing_ok=True)
    vm = Guest([], tmp)
    vm.uart.write_bytes(b'')
    mode = env.get('LUMA_TEST_MODE', '')
    require(mode in ('', '--offline', '--zunder', '--network'), 'Invalid test mode')
    capture = tmp / 'traffic.pcap'
    capture.unlink(missing_ok=True)
    app = subprocess.Popen([exe, mode] if mode else [exe], cwd=tmp, env=env, stdin=subprocess.DEVNULL,
                           stdout=subprocess.DEVNULL, start_new_session=True)
    try:
        with socket.socket(socket.AF_UNIX) as channel:
            end = time.monotonic() + 45
            while True:
                try:
                    channel.connect(str(address))
                    break
                except (FileNotFoundError, ConnectionRefusedError):
                    require(app.poll() is None and time.monotonic() < end, 'No QMP from Finder bundle')
                    time.sleep(.05)
            # Guest normally uses child stdio for QMP. The app already owns
            # those pipes, so use the two directions of one local socket.
            channel.setblocking(False)
            vm.proc = SimpleNamespace(stdin=channel, stdout=channel, poll=app.poll)
            vm.sequence, vm.pending = 0, b''
            vm._qmp('qmp_capabilities')
            vm.wait('SALT READY')
            yield vm
            vm._qmp('quit')
        require(app.wait(timeout=15) == 0, 'Finder launcher failed')
        log = vm.log()
        if mode in ('--zunder', '--network'):
            # Empty pcap files have exactly the global header.
            require(capture.stat().st_size == 24, 'Unrequested guest traffic')
            if 'UNLOCK PASS' in log:
                require('TLS SEED' in log and 'TLS SELFTEST PASS' in log, 'Missing TLS setup')
                require('NET READY' in log, 'Missing guest adapter')
        else:
            require('TLS SEED' not in log and 'NET READY' not in log, 'Unexpected guest network')
    finally:
        if app.poll() is None:
            os.killpg(app.pid, signal.SIGKILL)
            app.wait(timeout=5)


def full_screen(vm, tmp, idle_password=None):
    from test_aspect import wait_mode
    from desktop import expect_event

    def capture():
        # Finder starts QEMU in its own temporary working directory.
        path = tmp / 'browser.ppm'
        vm._qmp('screendump', filename=str(path))
        try:
            return path.read_bytes()
        finally:
            path.unlink()

    vm.snap = capture
    expect_event(vm, lambda: vm.key('f9'), 'WM OPEN id=0x6')
    expect_event(vm, lambda: vm.key('f11'), 'WM WEB FULL')
    width, height = map(int, capture().split(b'\n', 2)[1].split())
    hint = int((tmp / 'screen-size').read_text())
    w, h = hint >> 32, hint & 0xffffffff
    if w and h:
        require(width >= 1440 and height >= 810, 'No safety margins on detected display')
        if width < 5178 and height < 2912:
            require(abs(width*h - height*w) <= max(w, h), 'Distorted display proportions')
    else:
        require((width, height) == (1360, 768), 'Unexpected fallback geometry')
    vm.WIDTH, vm.HEIGHT = width, height
    wait_mode(vm, width, height, True)
    if idle_password is not None:
        # Keep the packaged kernel and its normal 300-second timeout.
        # Neither the launcher nor the tester sends input while waiting.
        print('BUNDLE IDLE | waiting for automatic lock in full screen', flush=True)
        started = time.monotonic()
        vm.wait('ACCOUNT LOCKED', 330)
        elapsed = time.monotonic() - started
        require(elapsed >= 295, 'Session locked too early')
        vm.wait('ACCOUNT AUTH', 10)
        wait_mode(vm, width, height, False)
        expect_event(vm, lambda: vm.type(idle_password + '\n'), 'ACCOUNT OPEN')
        wait_mode(vm, width, height, True)
        print(f'BUNDLE IDLE PASS | locked after {elapsed:.1f}s and restored full screen')
    expect_event(vm, lambda: vm.click(width-400, 28), 'WM WEB WINDOW')
    wait_mode(vm, width, height, False)
    print(f'BUNDLE SCREEN PASS | {w}x{h} hint, {width}x{height} scanout, F11 and restore button')


def run(tmp, mode='', idle_lock=False):
    sys.path.insert(0, str(ROOT))
    home = tmp / 'Home'
    home.mkdir()
    app = tmp / 'LumaOS.app'
    shutil.copytree(APP, app, symlinks=True)
    exe = app / 'Contents/MacOS/LumaOS'
    require(b'LUMA_NO_GUIDE' in exe.read_bytes(), 'Rebuild the launcher before testing')
    verify = ['/usr/bin/codesign', '--verify', '--strict', str(app)]
    subprocess.run(verify, check=True)
    real = shutil.which(os.environ.get('QEMU') or 'qemu-system-aarch64')
    require(real, 'Set QEMU to the ARM64 emulator executable')
    wrapper = tmp / 'qemu'
    wrapper.write_text('#!/bin/sh\nexec "$LUMA_PYTHON" -I -B "$LUMA_TEST_SCRIPT" --qemu "$@"\n')
    wrapper.chmod(0o700)
    env = dict(HOME=str(home), CFFIXED_USER_HOME=str(home), TMPDIR=str(tmp),
               PATH='/usr/bin:/bin:/usr/sbin:/sbin', LUMA_NO_GUIDE='1', QEMU=str(wrapper),
               LUMA_PYTHON=sys.executable, LUMA_TEST_SCRIPT=str(Path(__file__).resolve()),
               LUMA_TEST_QEMU=str(Path(real).resolve()), LUMA_TEST_MODE=mode)
    subprocess.run([exe, '--check'], cwd=tmp, env=env, check=True, timeout=30)
    disk = home / DATA / 'LumaFS-0.6.img'
    require(not disk.exists(), '--check created a volume')
    with session(exe, env, tmp) as vm:
        vm.wait('ACCOUNT NAME')
    require(not disk.exists() and not list(disk.parent.glob('.luma06-*')),
            'Cancellation left a volume behind')
    print('BUNDLE CANCEL PASS | clean quit at account name, no volume')
    password = secrets.token_hex(10)
    for new in (True, False):
        with session(exe, env, tmp) as vm:
            if new:
                vm.wait('ACCOUNT NAME')
                vm.type('river\n')
                vm.wait('ACCOUNT PASSWORD')
                vm.type(password + '\n')
                vm.wait('ACCOUNT REPEAT')
            else:
                vm.wait('ACCOUNT AUTH')
                require('ACCOUNT NAME' not in vm.log(), 'Second launch lost the account')
            vm.type(password + '\n')
            vm.wait('ACCOUNT OPEN', 120)
            vm.wait('UNLOCK PASS', 120)
            vm.wait('READY desktop devices=0x2', 120)
            if mode == '--zunder':
                full_screen(vm, tmp, password if idle_lock and not new else None)
            vm.key('p', 'ctrl')
            vm.wait('WM PULSE')
            require(password not in vm.log(), 'Test passphrase in UART')
        require(disk.is_file() and disk.with_suffix('.language').is_file(), 'Missing persistent user data')
        if new:
            before = disk.stat()
        else:
            require(os.path.samestat(before, disk.stat()), 'Drive replaced on second launch')
    require(not (app / 'Contents/Resources/Kernel/data').exists(), 'Bundle contains mutable data')
    subprocess.run(verify, check=True)
    print('BUNDLE PASS | signed app, Cocoa full screen + zoom-to-fit, private home, account, reboot, Pulse')


if __name__ == '__main__':
    if sys.argv[1:2] == ['--qemu']:
        qemu(sys.argv[2:])
    idle_lock = '--idle-lock' in sys.argv[1:]
    mode = ' '.join(arg for arg in sys.argv[1:] if arg != '--idle-lock')
    if idle_lock and mode != '--zunder':
        raise SystemExit('--idle-lock requires --zunder')
    with tempfile.TemporaryDirectory(prefix='luma-bundle-', dir='/tmp') as folder:
        run(Path(folder).resolve(), mode, idle_lock)
