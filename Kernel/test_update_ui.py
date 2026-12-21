"""Exercise the guest-side update consent panel without real update traffic."""
import json
import os
from pathlib import Path
import re
import secrets
import tempfile
import time

import boot
import desktop
from guest import Guest
import launch
from locales import selection
from test_system import require

ROOT = Path(__file__).resolve().parent
STATUS = 0xc300d080
COOKIE = 0x7d4be195abffa321


def check_widths():
    # Keep the action and all disclosures inside a 560 px System window.
    source = (ROOT / 'typeface.rs').read_text('utf-8')
    widths = {int(k): int(n, 16) for k, n in re.findall(r' +(\d+) => b"\\x(..)', source)}

    def pixels(s, style=0):
        return sum(17 if ord(c) >= 256 else widths.get(style + ord(c), 3 if style == 512 else 4)
                   for c in s)

    for language in selection.LANGUAGES:
        labels = json.loads((selection.ROOT / language / 'desktop.json').read_text('utf-8'))
        tabs = ('APPEARANCE', 'MY_DEVICE', 'LANGUAGE_TAB', 'PULSE_TAB', 'UPDATES_TAB')
        require(sum(pixels(labels[k]) for k in tabs) + len(tabs) * 10 <= 512,
                f'System tabs overflow in {language}')
        for k, v in labels.items():
            if k.startswith('UPDATE_'):
                style = 512 if k.endswith('_HINT') else 768
                max_width = 410 if k == 'UPDATE_CHANNEL' else 464
                require(pixels(v, style) <= max_width, f'{language} {k} too long')


def frame(vm, button, window=(575, 133, 584, 403)):
    x, y, w, h = window
    width = min(w - 48, 650)
    left = x + (w - width) // 2
    top = y + 124 + (h - 390) // 2
    end = time.monotonic() + 8
    while time.monotonic() < end:
        rgb = desktop.capture(vm)
        mark = desktop.crop(rgb, left + 24, top + 19, 46, 46)
        strip = desktop.crop(rgb, left + 24, top + 184, width - 48, 42)
        pixels = strip.count(bytes.fromhex('006e65')) + strip.count(bytes.fromhex('07524f'))
        if mark.count(bytes.fromhex('0b434b')) > 900 and (pixels > 10000) == button:
            return rgb
        time.sleep(.04)
    raise RuntimeError(f'Missing update panel, button={button}')


def screenshot(vm, name):
    folder = os.environ.get('LUMA_UPDATE_SCREENSHOTS')
    if folder:
        (Path(folder) / (name + '.ppm')).write_bytes(vm.snap())


def session(tmp, graphics, state, language, cookie=COOKIE):
    # The app launcher and network are absent. An isolated UART log is the
    # only receiver. Tests provision a private volume and synthetic boot flags.
    with launch.volume(tmp / 'private.img', lambda _: secrets.token_hex(16)) as (actual, key, _, _):
        secret = tmp / 'key.raw'
        secret.write_bytes(key + secrets.token_bytes(16))
        args = boot.machine(tmp=tmp, language=language, accel=os.environ.get('LUMA_TEST_ACCEL', 'auto'))
        args += launch.drive(actual) + boot.blob(0xc300c008, secret) + graphics
        args += boot.flag(selection.COOKIE, cookie) + boot.flag(STATUS, state)
        require('-netdev' not in args and args[args.index('-nic') + 1] == 'none', 'Expected offline VM')
        action = 'P' if state == 3 else 'C' if state in (1, 2, 5, 6, 8) else ''
        if not cookie:
            action = ''
        with Guest(args, tmp) as vm:
            vm.wait('READY desktop devices=0x2')
            desktop.expect_event(vm, lambda: vm.key('f3'), 'WM OPEN id=0x2')
            if state == 1:
                for _ in range(4):
                    vm.key('right')
            else:
                vm.click(1090, 220)
            frame(vm, bool(action))
            if state == 3 and cookie:
                screenshot(vm, 'Available')
            vm.key('ret')
            vm.click(860, 414)  # Disclosure text must never trigger the request.
            vm.click(625, 449)  # Transparent edge of the rounded button.
            if state == 1:
                # A click which only raises a background window cannot grant consent.
                desktop.expect_event(vm, lambda: vm.key('f5'), 'WM OPEN id=0x5')
                desktop.expect_event(vm, lambda: vm.click(955, 464), 'WM OPEN id=0x2')
                frame(vm, True)
            x, y = 865, 464
            if state == 2:
                vm.key('f11')
                frame(vm, True, (70, 68, 1220, 607))
                x, y = 680, 505
            require('\x1e' not in vm.log(), 'Request before an explicit click')
            vm.click(x, y)
            expected = f'\x1e{cookie:#x}{action}\x1f'
            if action:
                vm.wait(expected, 10)
                frame(vm, False, (70, 68, 1220, 607) if state == 2 else (575, 133, 584, 403))
                if state == 3:
                    screenshot(vm, 'Queued')
            vm.click(x, y)
            desktop.expect_event(vm, lambda: vm.key('f6'), 'WM SPACE id=0x2')
            log = vm.log()
            require(log.count('\x1e') == int(bool(action)), 'Unexpected request count')
            require('APP STOP' not in log and 'WM DENIED' not in log, 'System failed')
    print(f'UPDATE UI PASS | {language} | status={state} | request={action or "none"}', flush=True)


if __name__ == '__main__':
    check_widths()
    with tempfile.TemporaryDirectory(prefix='luma-update-ui-') as name:
        tmp = Path(name)
        graphics = launch.graphics(tmp)
        for state, language in ((3, 'de'), (1, 'en'), (2, 'fi'), (0, 'zh'), (4, 'it'),
                                (5, 'fr'), (6, 'zh'), (8, 'it'), (9, 'fr')):
            session(tmp, graphics, state, language)
        session(tmp, graphics, 3, 'en', cookie=0)
