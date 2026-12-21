"""LumaDB round trip between the Luma desktop and console on an offline ARM64 guest."""

from pathlib import Path
import secrets
import tempfile
import time

import boot
import desktop
from guest import Guest
import launch
from test_fly import ask, guest
from test_system import require


def exercise(vm):
    def submit(request, expected):
        vm.type(request)
        marker = f'WM AGENT op=0x1c bytes={len(expected.encode("utf-8")):#x}\n'
        desktop.expect_event(vm, lambda: vm.key('ret'), marker)

    def answer(previous=None):
        # A reply is logged before the next frame. Wait for content in
        # the answer itself, excluding the message and the Luma heading.
        until = time.monotonic() + 5
        while time.monotonic() < until:
            row = desktop.crop(desktop.capture(vm), 133 + 44, 129 + 206, 440, 23)
            if row != previous and row.count(bytes.fromhex('182f3c')) > 20:
                return row
            time.sleep(.04)
        raise RuntimeError('No new database value rendered in Luma')

    submit('db get Atlas.status', 'Atlas.status = Entwurf')
    before = answer()
    submit('db put Atlas.status In Arbeit', 'Gespeichert #2')
    submit('db get Atlas.status', 'Atlas.status = In Arbeit')
    after = answer(before)
    submit('db history Atlas.status', '#2 = In Arbeit\n#1 = Entwurf')
    submit('db put cache.key Temporary', 'Gespeichert #3')
    submit('db delete cache.key', 'Gelöscht #4')
    submit('db get cache.key', 'Schlüssel nicht gefunden.')
    submit('db get Atlas.status', 'Atlas.status = In Arbeit')
    require(answer() == after, 'A second key changed the original answer')
    for marker in ('Atlas.status', 'Entwurf', 'In Arbeit', 'Temporary', 'WM TEXT', 'APP STOP'):
        require(marker not in vm.log(), f'Unexpected desktop log entry {marker!r}')


def run(tmp, disk, password):
    with guest(disk, password) as uart:
        ask(uart, 'db put Atlas.status Entwurf', 'Saved #1')
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp, language='de') + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            exercise(vm)
    with guest(disk, password) as uart:
        ask(uart, 'db history Atlas.status', '#2 = In Arbeit', '#1 = Entwurf')
        ask(uart, 'db get cache.key', 'Key not found.')
        ask(uart, 'db stats', 'Keys 1', 'Records 4/')
    print('LUMADB DESKTOP PASS | console, German desktop, literal values, history, deletion and reboot')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumadb-desktop-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(18)
        run(tmp, tmp / 'desktop.img', lambda _: secret)
