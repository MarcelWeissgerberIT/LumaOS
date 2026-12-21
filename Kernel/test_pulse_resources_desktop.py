"""Exercise per-process activity and LumaFLY on an offline ARM64 desktop."""
from pathlib import Path
import secrets
import tempfile

import boot
import desktop
from test_pulse import wait_frame
from test_pulse_restart import graphical
from test_system import require


def resources(rgb, totals=False, *, disabled=False, window=(200, 72, 960, 600)):
    x, y, w, h = window
    split = (w - 60) * 3 // 5
    policy = desktop.crop(rgb, x + 24, y + 118, split, 72)
    colors = ('e5edf0',) if disabled else ('e1f6ed', 'ffefdd')
    ram = desktop.crop(rgb, x + 36 + split, y + 118, w - 60 - split, 72)
    selected = desktop.crop(rgb, x + w - (156 if totals else 292), y + h - 48, 132, 36)
    return (any(policy.count(bytes.fromhex(c)) > 9000 for c in colors)
            and ram.count(bytes.fromhex('e7f0ff')) > 6000
            and selected.count(bytes.fromhex('006e65')) > 1800)


def exercise(vm):
    def key(code, marker, modifier=None):
        desktop.expect_event(vm, lambda: vm.key(code, modifier), marker)

    # Attribute actual encrypted I/O to Notes. The second row (System)
    # must not inherit those bytes merely by displaying the counters.
    key('f2', 'WM OPEN id=0x1')
    vm.type('Testing')
    key('s', 'WM SAVED bytes=0x7', 'ctrl')
    key('p', 'WM PULSE', 'ctrl')
    vm.key('p')
    rates = wait_frame(vm, resources)
    for code in ('3', 's', 'r', 'ret'):
        vm.key(code)
    vm.key('t')
    totals = wait_frame(vm, lambda f: resources(f, True))
    require(desktop.crop(rates, 704, 397, 190, 22) != desktop.crop(totals, 704, 397, 190, 22),
            'Offline rates and zero-byte lifetime totals must remain distinguishable')
    # The save is at least one sector. Its quantity must extend farther
    # left than the idle "0 B" in the second row, in both drive columns.
    for x in (931, 1045):
        ink = bytes.fromhex('974414')
        require(desktop.crop(totals, x, 398, 42, 21).count(ink) > 2
                and ink not in desktop.crop(totals, x, 425, 42, 21),
                'Expected read/write totals on Notes only')
    vm.click(930, 642)
    vm._move(1261, 634)  # Check the persistent selection, without the hover tint.
    wait_frame(vm, resources)
    vm.key('h')
    wait_frame(vm, lambda f: not resources(f))
    vm.click(604, 349)
    wait_frame(vm, resources)
    vm.click(1070, 642)
    vm._move(1261, 634)
    wait_frame(vm, lambda f: resources(f, True))

    # Open from the agent with the optimizer disabled. The direct command
    # must select the Resources view and reset its units to rates.
    vm.key('h')
    key('esc', 'WM CLOSE id=0x2')
    key('f5', 'WM OPEN id=0x5')
    vm.type('pulse optimize off')
    key('ret', 'WM AGENT op=')
    vm.click(210, 609)
    vm.type('pulse resources')
    key('ret', 'WM PULSE')
    wait_frame(vm, lambda f: resources(f, disabled=True))
    vm.key('f11')
    wait_frame(vm, lambda f: resources(f, disabled=True, window=(70, 68, 1220, 607)))
    vm.key('f11')
    wait_frame(vm, lambda f: resources(f, disabled=True))
    desktop.expect_event(vm, lambda: vm.drag(1150, 660, 750, 450), 'WM RESIZE w=0x230 h=0x186')

    def compact(f):
        return resources(f, disabled=True, window=(200, 72, 560, 390))

    def names(f):
        return desktop.crop(f, 236, 320, 175, 88)

    first = names(wait_frame(vm, compact))
    vm.key('down')
    wait_frame(vm, lambda f: compact(f) and names(f) != first)
    vm.click(240, 430)
    wait_frame(vm, lambda f: compact(f) and names(f) == first)
    key('f1', 'WM OPEN id=0x3')
    log = vm.log()
    require(log.count('WM SAVED') == 1, 'Unexpected additional save')
    for bad in ('WM PULSE ARM', 'WM PULSE DENIED', 'WM PULSE STOP', 'WM PULSE RESTART',
                'APP STOP', 'WM DENIED', 'Testing', 'BROWSER HTTP'):
        require(bad not in log, f'Unexpected resource view event: {bad}')


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='luma-resources-') as name:
        tmp = Path(name)
        password = secrets.token_hex(18)
        with graphical(tmp, tmp / 'test.img', lambda _: password, boot.KERNEL) as guest:
            exercise(guest)
    print('PULSE RESOURCES DESKTOP PASS | process I/O, rates, totals, optimizer, command, paging, read-only')
