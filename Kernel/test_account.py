"""Offline desktop login tests. Each run owns a new, disposable encrypted drive."""
import os
from pathlib import Path
import secrets
import socket
import subprocess
import tempfile
import time
from unittest.mock import patch

import boot
from guest import Guest
import launch


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


class LoginGuest(Guest):
    def __init__(self, args, tmp):
        super().__init__(args, tmp)
        self.args[self.args.index('file:uart.log')] = 'unix:input.sock,server=on,wait=off'
        self.args.append('-S')
        self.history = b''

    def begin(self, salt):
        self.channel = socket.socket(socket.AF_UNIX)
        self.channel.settimeout(30)
        self.channel.connect(str(self.tmp/'input.sock'))
        self._qmp('cont')
        self.until('SALT READY')
        self.channel.sendall(salt + secrets.token_bytes(16))

    def until(self, text, timeout=90):
        marker = (text+'\r\n').encode()
        deadline = time.monotonic() + timeout
        while marker not in self.history:
            self.channel.settimeout(max(.1, deadline-time.monotonic()))
            try:
                data = self.channel.recv(16384)
            except TimeoutError:
                raise RuntimeError(f'No {text} after {timeout} seconds') from None
            if not data or b'FAIL code=' in data or b'FATAL ' in data:
                raise RuntimeError(f'Start stopped before {text}: {data[-180:]}')
            self.history += data
            require(len(self.history) < 1 << 20 and time.monotonic()<deadline, 'login timeout')
        line, _, self.history = self.history.partition(marker)
        return line

    def __exit__(self, kind, value, traceback):
        if hasattr(self, 'channel'):
            self.channel.close()
        super().__exit__(kind, value, traceback)

    def type(self, text):
        special = {'Ä': ('apostrophe', 'shift'), 'ö': ('semicolon', None),
                   'ü': ('bracket_left', None), 'ß': ('minus', None), '@': ('l', 'alt')}
        for c in text:
            if c in special:
                self.key(*special[c])
            else:
                super().type(c)

    def capture(self, label):
        time.sleep(.28)
        screen = self.snap()
        capture = os.environ.get('LUMA_ACCOUNT_SCREENSHOTS')
        if capture:
            (Path(capture)/(label+'.ppm')).write_bytes(screen)
        return screen


def run(tmp, mode):
    disk = tmp/'volatile.img'
    password = secrets.token_hex(8) + 'Äöüß@'
    login = 'Avery'
    for cycle in (1, 2):
        with launch.volume(disk, expand=True, guest_login=True) as (actual, salt, new, publish):
            require(new == (cycle == 1), 'first run detection')
            args = (boot.machine(tmp=tmp, language='de', accel=mode) + launch.drive(actual)
                    + boot.flag(0xc300c048, 1) + boot.flag(0xc300d078, 2 if new else 1)
                    + launch.graphics(tmp))
            print('TEST',cycle,args[args.index('-accel')+1],flush=True)
            with LoginGuest(args, tmp) as vm:
                vm.begin(salt)
                if new:
                    vm.until('ACCOUNT NAME')
                    vm.capture('Create')
                    vm.type('ab\n')
                    vm.key('backspace')
                    vm.key('backspace')
                    vm.type(login+'!\n')
                    vm.type(login+'\n')
                    vm.until('ACCOUNT PASSWORD')
                    vm.type('short\n')
                    vm.capture('Short')
                    for _ in 'short':
                        vm.key('backspace')
                    vm.type(password+'\n')
                    vm.until('ACCOUNT REPEAT')
                    vm.type(password+'x\n')
                    vm.until('ACCOUNT MISMATCH')
                    vm.until('ACCOUNT PASSWORD')
                    vm.type(password+'\n')
                    vm.until('ACCOUNT REPEAT')
                    vm.type(password)
                    vm.click(385, 535)
                else:
                    vm.until('ACCOUNT AUTH')
                    vm.type('not correct\n')
                    vm.until('ACCOUNT DENIED')
                    vm.until('ACCOUNT AUTH')
                    vm.type('ü')
                vm.key('backspace')
                vm.type(password+'\n')
                vm.until('ACCOUNT OPEN')
                print('LOGIN PASS', cycle, 'German keyboard, UTF-8', flush=True)
                vm.until('UNLOCK PASS')
                vm.until('READY desktop devices=0x2 apps=6 isolated=6')
                publish()
                first = vm.capture('Desktop')
                if cycle == 1:
                    vm.click(197, 30)
                else:
                    vm._qmp('send-key', keys=[dict(type='qcode', data=k) for k in ('ctrl','shift','l')])
                vm.until('ACCOUNT LOCKED')
                vm.until('ACCOUNT AUTH')
                locked = vm.capture('Locked')
                require(first != locked, 'desktop remained visible')
                vm.key('f3')
                vm.key('f6')
                vm.key('p', 'ctrl')
                vm.type('wrong answer\n')
                before = vm.until('ACCOUNT DENIED')
                require(b'WM ' not in before, 'activity leaked to apps')
                vm.until('ACCOUNT AUTH')
                vm.capture('Denied')
                if cycle == 1:
                    for failures in (2, 3):
                        vm.type('wrong again\n')
                        vm.until('ACCOUNT DENIED')
                        start = time.monotonic()
                        vm.until('ACCOUNT AUTH')
                    require(time.monotonic() - start > .7, 'missing retry delay')
                vm.type('ü')
                vm.key('backspace')
                vm.type(password+'\n')
                vm.until('ACCOUNT OPEN')
                after = vm.capture('Restored')
                require(after != locked, 'lock screen remained')
                vm.key('f6')
                vm.until('WM SPACE id=0x2')
                print('LOCK PASS', cycle, 'shortcut isolation, rejection and restore',flush=True)
    # A host-derived key also has to open the very same volume. This uses
    # only a synthetic passphrase for the private test fixture.
    with launch.volume(disk, lambda _: password, expand=True) as (actual, key, new, _):
        args = boot.machine(tmp=tmp, accel=mode) + launch.drive(actual) + ['-display','none']
        with launch.running(args, tmp, key) as uart:
            uart.until(b'READY ')
    print('ACCOUNT PASS | fresh setup, encrypted restart, terminal interoperability',flush=True)


def terminal(tmp, mode):
    disk = tmp/'terminal.img'
    password = secrets.token_hex(10)
    opts = launch.options(terminal=True).parse_args(['--language', 'de', '--accel', mode])
    with patch('sys.stdin.isatty', return_value=True), \
            patch('builtins.input', side_effect=['?', 'Terminal-User_123456']), \
            patch('getpass.getpass', side_effect=['tiny', password, password]), \
            patch.object(launch, 'relay') as relay:
        try:
            launch.ask(True, 'de')
        except ValueError:
            pass
        else:
            raise RuntimeError('Accepted a short terminal password')
        launch.start(opts, disk=disk)
        relay.assert_called_once()
    with launch.volume(disk, expand=True, guest_login=True) as (actual, salt, new, _):
        require(not new, 'terminal failed to publish')
        args = (boot.machine(tmp=tmp, language='de', accel=mode) + launch.drive(actual)
                + boot.flag(0xc300c048, 1) + boot.flag(0xc300d078, 1) + launch.graphics(tmp))
        with LoginGuest(args, tmp) as vm:
            vm.begin(salt)
            vm.until('ACCOUNT AUTH')
            vm.type(password+'\n')
            log = vm.until('ACCOUNT OPEN', 30)
            require(b'ACCOUNT NAME' not in log, 'terminal enrollment was lost')
            vm.until('READY desktop devices=0x2 apps=6 isolated=6')
    print('ACCOUNT TERMINAL PASS | initial enrollment, graphical restart')


def upgrade(tmp, mode):
    # Rebuild a private copy with a short inactivity timeout. The shipping
    # guest always uses five minutes and has no test command or bypass.
    from test_pulse_restart import copy_inputs
    from test_scheduler import replace_once
    tree = tmp/'source'
    copy_inputs(tree)
    replace_once(tree/'desktop/login.rs', 'IDLE_SECONDS: u64 = 300;', 'IDLE_SECONDS: u64 = 2;')
    subprocess.run(['sh','build.sh'],cwd=tree,check=True)
    disk = tmp/'legacy.img'
    password = secrets.token_hex(4)
    with launch.volume(disk, lambda _: password) as (actual, key, new, publish):
        args = boot.machine(tmp=tmp, accel=mode) + launch.drive(actual) + ['-display','none']
        with launch.running(args, tmp, key) as uart:
            uart.until(b'READY ')
            publish()
    for attempt in (0, 1):
        with launch.volume(disk, expand=True, guest_login=True) as (actual, salt, new, publish):
            require(not new, 'lost pre-account volume')
            args = (boot.machine(tmp=tmp, language='de', accel=mode, kernel=tree/'build/kernel.elf')
                    + launch.drive(actual) + boot.flag(0xc300c048, 1) + boot.flag(0xc300d078, 1)
                    + launch.graphics(tmp))
            with LoginGuest(args, tmp) as vm:
                vm.begin(salt)
                vm.until('ACCOUNT AUTH')
                vm.type(password+'\n')
                if attempt == 0:
                    vm.until('ACCOUNT NAME')
                    vm.type('FirstUser\n')
                vm.until('ACCOUNT OPEN', 15)
                vm.until('READY desktop devices=0x2 apps=6 isolated=6')
                publish()
                vm.until('ACCOUNT LOCKED', 10)
                vm.until('ACCOUNT AUTH')
                vm.type(password+'\n')
                vm.until('ACCOUNT OPEN')
                vm.key('f6')
                vm.until('WM SPACE id=0x2')
        with disk.open('rb') as f:
            prefix = f.read(6 << 20)
        require(b'FirstUser' not in prefix, 'name in cleartext metadata')
    print('ACCOUNT MIGRATION PASS | old password, single enrollment, idle lock and encrypted restart')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-login-',dir='/tmp') as tmp:
        mode = os.environ.get('LUMA_TEST_ACCEL','auto')
        run(Path(tmp), mode)
        terminal(Path(tmp), mode)
        upgrade(Path(tmp), mode)
