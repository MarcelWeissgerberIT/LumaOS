"""Verify the LumaDB projection in System on offline ARM64 desktops."""
from contextlib import contextmanager, nullcontext
from pathlib import Path
import secrets
import tempfile
import time

import boot
import desktop
from guest import Guest
import launch
from test_fly import ask, guest
from test_lumadb import HEADS, LIMIT, RECORDS
from test_system import require
from test_vault import digest, toggle


@contextmanager
def device(tmp, graphics, disk, password, language):
    volume = launch.volume(disk, password) if disk else nullcontext((None, None, None, None))
    with volume as (actual, key, _, _):
        args = boot.machine(tmp=tmp, language=language) + graphics
        if actual:
            control = tmp / 'control.raw'
            control.write_bytes(key + secrets.token_bytes(16))
            args += launch.drive(actual) + boot.blob(0xc300c008, control)
        else:
            args += ['-global', 'virtio-mmio.force-legacy=false']
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline guest')
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop devices=0x2')
            desktop.expect_event(vm, lambda: vm.key('f3'), 'WM OPEN id=0x2')
            vm.key('right')
            yield vm
            for marker in ('APP STOP', 'WM DENIED', 'project.', 'Review'):
                require(marker not in vm.log(), 'App failure or public key/value in desktop log')


def readout(vm, tint, accent, count=None, window=(575, 133, 584, 403), previous=None):
    # Inspect the rendered label, counter and length of the fill, independent
    # of the live clock, unrelated windows and translations on the desktop.
    x, y, w, h = window
    pad = max(0, h - 420) // 8
    top = y + 194 + 3 * pad + 4 * ((h - 272 - 4 * pad) // 4)
    color = bytes.fromhex(accent)
    dark = bytes.fromhex('182f3c')
    deadline = time.monotonic() + 6
    while time.monotonic() < deadline:
        frame = desktop.capture(vm)
        card = desktop.crop(frame, x + 36, top + 5, w - 72, 48)
        if card.count(bytes.fromhex(tint)) > 12000 and card.count(color) > 60:
            require(card.count(dark) > 40, 'Missing LumaDB name')
            width = w - 84
            track = desktop.crop(frame, x + 42, top + 41, width, 1)
            if count is None:
                require(track.count(b'\xff\xff\xff') < 10, 'Unavailable log has a usage gauge')
                return
            number = desktop.crop(frame, x + w - 118, top + 10, 76, 20)
            fill = max(6, width * count // LIMIT) if count else 0
            if number != previous and abs(track.count(color) - fill) <= 2:
                require(number.count(dark) > 20, 'Missing record count')
                return number
        time.sleep(.04)
    raise RuntimeError(f'Missing database readout {tint} in {window}')


def run(tmp, disk, password):
    graphics = launch.graphics(tmp)
    with guest(disk, password) as u:
        for i in range(1, 65):
            ask(u, f'db put project.{i} Review', f'Saved #{i}')
    with device(tmp, graphics, disk, password, 'de') as vm:
        first = readout(vm, 'e2f5ef', '006e65', 64)
        desktop.expect_event(vm, lambda: vm.key('f5'), 'WM OPEN id=0x5')
        vm.type('db put project.65 Review')
        desktop.expect_event(vm, lambda: vm.key('ret'), 'WM AGENT op=0x1c')
        desktop.expect_event(vm, lambda: vm.key('f3'), 'WM OPEN id=0x2')
        readout(vm, 'e2f5ef', '006e65', 65, previous=first)
        desktop.expect_event(vm, lambda: vm.drag(1150, 529, 1060, 490), 'WM RESIZE w=0x230 h=0x186')
        readout(vm, 'e2f5ef', '006e65', 65, (575, 133, 560, 390))
        vm.key('f11')
        readout(vm, 'e2f5ef', '006e65', 65, (70, 68, 1220, 607))
    before = digest(disk)
    for offset, lang, tint, accent, count in [(HEADS + 47, 'fr', 'fff2dc', '945411', 65),
                                               (RECORDS + 91, 'zh', 'ffede8', 'a53c2b', None)]:
        toggle(disk, offset)
        try:
            with device(tmp, graphics, disk, password, lang) as vm:
                readout(vm, tint, accent, count)
        finally:
            toggle(disk, offset)
    require(digest(disk) == before, 'System changed the volume')
    with device(tmp, graphics, None, password, 'en') as vm:
        readout(vm, 'e5edf0', '506573')
    print('DB SYSTEM PASS | live count, resize, maximize, replay, damage and diskless desktop')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='lumadb-status-') as name:
        root = Path(name)
        secret = secrets.token_hex(18)
        run(root, root / 'status.img', lambda _: secret)
