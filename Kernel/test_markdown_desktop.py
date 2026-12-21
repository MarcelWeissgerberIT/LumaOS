"""Offline Files and Notes round trip in an isolated ARM64 desktop."""
from pathlib import Path
import secrets
import tempfile
import time

import boot
import desktop
from guest import Guest
import launch
from test_system import require


def show(vm, name):
    vm.key('f')
    vm.type(name)
    vm.key('ret')
    desktop.file_action(vm, 'ret', 5)


def body(vm):
    # Keep the pointer over the scroll rail outside this crop.
    return desktop.crop(desktop.capture(vm), 628 + 30, 164 + 104, 560, 276)


def wait_body(vm, condition, message):
    until = time.monotonic() + 4
    while time.monotonic() < until:
        pixels = body(vm)
        if condition(pixels):
            return pixels
        time.sleep(.04)
    raise RuntimeError(message)


def toggle(vm):
    vm.click(628 + 550, 164 + 76)


def test(tmp, disk, password):
    source = tmp / 'Aurora.Md'
    source.write_bytes((
        '# Projekt Aurora\r\n\r\n'
        '## Diese Woche\r\n'
        '- [x] Entwurf mit dem Team besprechen\r\n'
        '- [ ] Prototyp auf dem Mac testen\r\n'
        '- [ ] Rückmeldungen sammeln\r\n\r\n'
        '## Lokaler Test\r\n'
        '```sh\r\ngit status\r\n```\r\n\r\n'
        '## Notizen\r\n'
        '* Übersicht auf Deutsch und 中文\r\n'
        '> Das Team prüft die nächste Version.\r\n'
        '~~~\r\n# literal\r\n- [x] literal\r\n~~~\r\n'
        '[local](https://example.invalid/)\r\n'
        + '项目é' * 467 + 'ééé\r\n'
    ).encode())
    launch.start(launch.options().parse_args(['--import-file', str(source)]), disk, password)
    with launch.volume(disk, password) as (actual, key, _, _):
        control = tmp / 'test.raw'
        control.write_bytes(key + secrets.token_bytes(16))
        args = (boot.machine(tmp=tmp, language='de') + launch.drive(actual)
                + boot.blob(0xc300c008, control) + launch.graphics(tmp))
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop')
            desktop.expect_event(vm, lambda: vm.key('f4'), 'WM OPEN id=0x4')
            # Reject a stem that would overflow the 15-byte final name.
            # The dialog stays open for correction after Enter.
            vm.key('n')
            vm.type('ABCDEFGHIJKLM')
            vm.key('ret')
            vm.key('backspace')
            desktop.file_action(vm, 'ret', 6)
            for leaf in ('Journal.TxT', 'Data.csv'):
                vm.key('n')
                vm.type(leaf)
                desktop.file_action(vm, 'ret', 6)
            show(vm, source.name)
            vm.type('draft')
            vm.key('left')
            desktop.expect_event(vm, lambda: vm.key('f2'), 'WM OPEN id=0x1')
            raw = body(vm)
            toggle(vm)
            heading = bytes.fromhex('006e65')
            preview = wait_body(vm, lambda p: p != raw and p[:560*3*42].count(heading) > 10,
                                'Missing Markdown heading')
            require(preview.count(bytes.fromhex('00776d')) > 120, 'Missing completed task')
            require(preview.count(bytes.fromhex('e5edf0')) > 6000, 'Missing code background')
            vm.type('ignored')
            vm.key('backspace')
            vm.key('down')
            wait_body(vm, lambda p: p != preview, 'Preview did not scroll')
            vm.key('up')
            wait_body(vm, lambda p: p == preview, 'Preview did not scroll back')
            vm.click(628 + 644 - 34, 164 + 110 + 260)
            wait_body(vm, lambda p: p != preview, 'Scroll rail did not reach end')
            vm.click(628 + 644 - 34, 164 + 110 + 2)
            wait_body(vm, lambda p: p == preview, 'Scroll rail did not return to top')
            # A preview must protect an unsaved draft like the source editor.
            vm.key('f4')
            vm.key('up')
            desktop.file_action(vm, 'ret', 5, 3)
            vm.key('f2')
            toggle(vm)
            wait_body(vm, lambda p: p == raw, 'Editor selection or viewport changed')
            vm.type('1')
            wanted = source.read_bytes() + b'draf1t'
            require(len(wanted) == 4096, 'Exercise the full editor page')
            desktop.expect_event(vm, lambda: vm.key('s', 'ctrl'), f'WM SAVED bytes={len(wanted):#x}')
            require('APP STOP' not in vm.log(), 'Guest app stopped')

    for leaf, expected in ((source.name, wanted), ('ABCDEFGHIJKL.md', b''),
                           ('Journal.md', b''), ('Data.csv', b'')):
        result = tmp / ('out-' + leaf)
        launch.start(launch.options().parse_args(['--export-file', leaf, '--to', str(result)]),
                     disk, password)
        require(result.read_bytes() == expected, f'Unexpected content in {leaf}')
    print('MARKDOWN DESKTOP PASS | file names, preview, scrolling, draft, cursor, UTF-8 round trip')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-markdown-') as name:
        tmp = Path(name)
        secret = secrets.token_hex(16)
        test(tmp, tmp / 'sample.img', lambda _: secret)
