"""Drive the ARM64 Zunder UI against a disposable, loopback-only WebAuthn RP.

The verifier checks the registered Ed25519 key, assertion, user handle and
UP/UV flags. The PIN is generated here and never given to the verifier.
"""
import argparse
from contextlib import contextmanager
from pathlib import Path
import secrets
import shutil
import tempfile
import time

import boot
import desktop
import launch
from locales.selection import LANGUAGES
from test_system import require
from test_webauthn import select_post, site
from test_zunder import guest, toggle


def exercise(tmp, pins, screens, *, multi=False, manage=False, languages=False,
             previous_kernel=None, idle=False, pages=False, capacity=False):
    drive = (tmp / 'mira.img', secrets.token_hex(16))
    pin = ''.join(secrets.choice('0123456789') for _ in range(8))
    wrong = pin[:-1] + str((int(pin[-1]) + 1) % 10)
    replacement = '0' + ''.join(secrets.choice('0123456789') for _ in range(11))
    private = (pin, wrong, replacement, 'clientDataJSON', 'attestationObject', '__Host-login=',
               '"signature"', '"userHandle"')
    expected = []
    (tmp / 'events').touch()

    @contextmanager
    def machine(folder, disk, kernel=boot.KERNEL, *, language='de', online=True):
        path = tmp / folder
        path.mkdir()
        with guest(path, pins, test_drive=disk, kernel=kernel, language=language) as machine:
            if online:
                toggle(machine, 'ONLINE')
            yield machine
        uart = (path / 'uart.log').read_text(errors='replace')
        require(not any(item in uart for item in private), 'Private data in guest output')

    def verify(*events):
        expected.extend(events)
        actual = (tmp / 'events').read_text('ascii').splitlines()
        require(actual == expected, f'Unexpected request at step {len(expected)}')

    def press(key, *markers):
        offset = len(vm.log())
        if isinstance(key, tuple):
            vm.click(*key)
        elif key == 'manager':
            vm.chord('ctrl', 'shift', 'p')
        else:
            vm.key(key)
        end = time.monotonic() + 30
        for marker in markers:
            while marker not in vm.log()[offset:]:
                require(time.monotonic() < end, f'Missing {marker}')
                time.sleep(.025)
        return vm.log()[offset:]

    def visit(path, other=False):
        vm.key('l', 'ctrl')
        vm.type('https://' + pins[int(other)][0] + path)
        press('ret', 'BROWSER HTTP status=0xc8 ')
        verify(path)

    def review(path, *markers, other=False):
        visit(path, other)
        if path in ('/new', '/renew') or path.startswith('/add'):
            press('f7', 'ZUNDER WEBAUTHN REVIEW')
        else:
            press('f7', 'ZUNDER FETCH REVIEW')
            time.sleep(.25)
            press('ret', 'ZUNDER WEBAUTHN REVIEW')
            verify('/options')
        time.sleep(.25)
        output = press('spc', *markers)
        require('WEBAUTHN COMPLETE' not in output, 'Presence alone approved a passkey')
        verify()
        return output

    def capture(name):
        if screens:
            time.sleep(.25)
            (screens / ('Passkey-' + name + '.ppm')).write_bytes(vm.snap())

    def submit(event, *, fullscreen=False):
        vm.type(pin)
        press('ret', 'ZUNDER WEBAUTHN COMPLETE', 'ZUNDER FETCH REVIEW')
        verify()
        select_post(vm, fullscreen=fullscreen)
        press('ret', 'ZUNDER FETCH RESPONSE')
        verify(event)
        time.sleep(.35)

    def reject(*markers, value=wrong):
        vm.type(value)
        output = press('ret', *markers)
        require('WEBAUTHN COMPLETE' not in output and 'FETCH REVIEW' not in output
                and 'PASSKEY LIST' not in output and 'PASSKEY CHANGED' not in output,
                'Failed PIN approved a credential')
        verify()

    def register():
        review('/new', 'PASSKEY SETUP')
        vm.type(pin)
        press('ret', 'PASSKEY REPEAT')
        submit('registered')

    def unlock():
        press('manager', 'PASSKEY PIN')
        vm.type(pin)
        press('ret', 'PASSKEY LIST')
        verify()

    if idle:
        # A pending destructive action must expire even when its confirmation
        # is on screen. Exercise the real guest clock, without a test hook.
        with machine('idle', drive) as vm:
            register()
            unlock()
            press('delete', 'PASSKEY CONFIRM')
            start = time.monotonic()
            vm.wait('PASSKEY CLOSED', 90)
            elapsed = time.monotonic() - start
            require(58 <= elapsed <= 65, f'Unexpected manager timeout after {elapsed:.1f} s')
            require('PASSKEY REMOVED' not in vm.log(), 'Confirmation outlived manager session')
            unlock()
            press('esc', 'PASSKEY CLOSED')
            review('/login', 'PASSKEY PIN')
            submit('verified')
            print(f'PASSKEY IDLE PASS | closed after {elapsed:.1f} s, required PIN again, key still signs')
        return

    def corrupted_copy():
        # A separate volume keeps the storage test independent of retries.
        damaged = (tmp / 'damaged.img', drive[1])
        shutil.copyfile(drive[0], damaged[0])
        offset = launch.HEADER + 0x3f0000
        with damaged[0].open('r+b') as image:
            image.seek(offset)
            page = bytearray(image.read(4096))
            require(len(page) == 4096 and any(page), 'Missing encrypted passkey page')
            page[128] ^= 1
            image.seek(offset)
            image.write(page)
        return damaged

    if multi or manage or languages or pages:
        with machine('profiles', drive, previous_kernel or boot.KERNEL) as vm:
            if manage and not previous_kernel:
                toggle(vm, 'OFFLINE')
                press('manager', 'PASSKEY EMPTY')
                press('esc', 'PASSKEY CLOSED')
                verify()
                toggle(vm, 'ONLINE')
            register()
            # No excludeCredentials. The authenticator itself must reject
            # a duplicate discoverable registration for this RP.
            review('/new', 'ZUNDER WEBAUTHN REFUSED')
            review('/add', 'PASSKEY PIN')
            submit('registered-second')
            print('PASSKEY RECORDS PASS | duplicate refused, distinct non-resident UV key registered')

    if manage or languages or pages:
        # Default Zunder title bar and the system dialog in guest pixels.
        toolbar, close = (974, 126), (990, 177)
        remove, cancel, confirm = (953, 575), (550, 498), (860, 498)

    if pages or capacity:
        # Compare the selected public ID glyphs as the same key moves to
        # another row. This distinguishes credentials on a single RP.
        def selected(row):
            frame = desktop.capture(vm)
            y = 248 + 62 * row
            require(desktop.crop(frame, 730, y + 24, 1, 1).hex() == '09695f',
                    f'Wrong selected passkey row {row + 1}')
            return desktop.crop(frame, 368, y + 34, 144, 16)

    if capacity:
        with machine('capacity', drive) as vm:
            register()
            review('/add', 'PASSKEY PIN')
            submit('registered-second')
            for index in range(3, 17):
                review(f'/add{index}', 'PASSKEY PIN')
                submit(f'registered-{index}')
            output = review('/add17', 'ZUNDER WEBAUTHN REFUSED')
            require('PASSKEY PIN' not in output and 'PASSKEY SETUP' not in output,
                    'Full table prompted for a PIN')
            print('PASSKEY CAPACITY PASS | 16 distinct UV credentials, 17th refused before PIN')
            unlock()
            press((700, 460), 'PASSKEY LIST')  # Fourth slot
            press('right', 'PASSKEY LIST')
            press((700, 460), 'PASSKEY LIST')  # Eighth slot
            eighth = selected(3)
            press('right', 'PASSKEY LIST')
            ninth = selected(0)
            require(eighth != ninth, 'Eighth and ninth IDs were indistinguishable')
            press('left', 'PASSKEY LIST')
            require(selected(3) == eighth, 'Wrong deletion target')
            press('delete', 'PASSKEY CONFIRM')
            press('ret', 'PASSKEY REMOVED', 'PASSKEY LIST')
            require(selected(3) == ninth, 'Ninth key did not move to slot eight')
            press('esc', 'PASSKEY CLOSED')
            review('/key8', 'ZUNDER WEBAUTHN REFUSED')
            review('/add17', 'PASSKEY PIN')
            submit('registered-17')
            print('PASSKEY REUSE PASS | slot eight removed, ninth moved, refused profile enrolled')

        with machine('capacity-reboot', drive) as vm:
            review('/key8', 'ZUNDER WEBAUTHN REFUSED')
            review('/login', 'PASSKEY PIN')
            submit('verified')
            for index in (9, 16, 17):
                review(f'/key{index}', 'PASSKEY PIN')
                submit(f'verified-{index}')
            print('PASSKEY FULL REBOOT PASS | removed ID refused, signatures verified for 1, 9, 16, 17')
        return

    if pages:
        from test_zunder_scroll import wheel

        with machine('pages', drive) as vm:
            for index in range(3, 7):
                review(f'/add{index}', 'PASSKEY PIN')
                submit(f'registered-{index}')
            unlock()
            capture('first-page')
            press((700, 460), 'PASSKEY LIST')
            fourth = selected(3)
            press((430, 575), 'PASSKEY LIST')
            fifth = selected(0)
            press('left', 'PASSKEY LIST')
            require(selected(3) == fourth, 'Previous page lost the fourth key')
            press('down', 'PASSKEY LIST')
            require(selected(0) == fifth, 'Next page lost the fifth key')
            wheel(vm, 'down')  # Pointer is still over the footer.
            require(selected(0) == fifth, 'Wheel navigated outside the list')
            vm._move(700, 340)
            desktop.expect_event(vm, lambda: wheel(vm, 'up'), 'PASSKEY LIST')
            require(selected(3) == fourth, 'Wheel up failed across a page boundary')
            desktop.expect_event(vm, lambda: wheel(vm, 'down'), 'PASSKEY LIST')
            require(selected(0) == fifth, 'Wheel down failed across a page boundary')
            press((700, 335), 'PASSKEY LIST')
            sixth = selected(1)
            require(len({fourth, fifth, sixth}) == 3, 'Unexpected duplicate ID across pages')
            capture('second-page')
            vm.key('right')
            vm.click(700, 390)  # Empty third slot on page two.
            require(selected(1) == sixth, 'Navigated beyond the final entry')
            print('PASSKEY PAGES PASS | six keys, pointer, wheel, arrows, previous/next and empty slot')

            press((680, 575), 'PASSKEY SETUP')
            vm.type(replacement)
            press('ret', 'PASSKEY REPEAT')
            vm.type(replacement)
            press('ret', 'PASSKEY CHANGED', 'PASSKEY LIST')
            pin = replacement
            require(selected(1) == sixth, 'PIN change lost the selected key')
            press('up', 'PASSKEY LIST')
            require(selected(0) == fifth, 'Wrong key before deletion')
            vm._move(700, 340)
            press('delete', 'PASSKEY CONFIRM')
            wheel(vm, 'down')  # Must not change the key being confirmed.
            press('ret', 'PASSKEY REMOVED', 'PASSKEY LIST')
            require(selected(0) == sixth, 'Next key did not move into the deleted slot')
            capture('compacted')
            press('esc', 'PASSKEY CLOSED')
            verify()
            print('PASSKEY CURSOR PASS | preserved across PIN change, next ID selected after removal')

        with machine('five-keys', drive) as vm:
            review('/key5', 'ZUNDER WEBAUTHN REFUSED')
            review('/key6', 'PASSKEY PIN')
            submit('verified-6')
            unlock()
            press((700, 460), 'PASSKEY LIST')
            press('right', 'PASSKEY LIST')
            require(selected(0) == sixth, 'Compacted last key lost on reboot')
            press(remove, 'PASSKEY CONFIRM')
            press(confirm, 'PASSKEY REMOVED', 'PASSKEY LIST')
            require(selected(3) == fourth, 'Empty last page did not return to previous page')
            press(close, 'PASSKEY CLOSED')
            review('/key6', 'ZUNDER WEBAUTHN REFUSED')
            review('/key4', 'PASSKEY PIN')
            submit('verified-4')
            print('PASSKEY PAGE REMOVAL PASS | reboot, last page removed, prior key still signs')
        return

    if languages:
        # Use the same keys in every language. The subtitle and warning
        # glyphs should differ, even where the title itself is identical.
        subtitles, warnings = set(), set()
        for language in LANGUAGES:
            with machine('lang-' + language, drive, language=language, online=False) as vm:
                press(toolbar, 'PASSKEY PIN')
                capture('auth-' + language)
                vm.type(pin)
                press('ret', 'PASSKEY LIST')
                capture('list-' + language)
                subtitles.add(desktop.crop(desktop.capture(vm), 418, 202, 430, 20))
                press(remove, 'PASSKEY CONFIRM')
                capture('confirm-' + language)
                warnings.add(desktop.crop(desktop.capture(vm), 350, 403, 660, 23))
                press('esc', 'PASSKEY LIST')
                press(close, 'PASSKEY CLOSED')
                verify()
                print('PASSKEY OFFLINE PASS |', language, 'unlock, list, confirmation and cancel')
        require(len(subtitles) == len(warnings) == len(LANGUAGES), 'Missing manager translation')
        print('PASSKEY LANGUAGES PASS | distinct rendered subtitles and removal warnings')
        return

    if manage:
        from test_aspect import wait_mode

        def enter_full():
            press('f11', 'WM WEB FULL')
            wait_mode(vm, vm.WIDTH, vm.HEIGHT, True)

        def check_pin_surface():
            # Check the protected PIN input and the wallpaper at all four
            # corners. The browser surface must be absent while typing.
            frame = wait_mode(vm, vm.WIDTH, vm.HEIGHT, False)
            require(desktop.crop(frame, 680, 379, 1, 1).hex() == '00776d',
                    'Protected PIN field missing')

        def leave_full():
            wait_mode(vm, vm.WIDTH, vm.HEIGHT, True)
            press('f11', 'WM WEB WINDOW')
            wait_mode(vm, vm.WIDTH, vm.HEIGHT, False)

        def change():
            press('p', 'PASSKEY SETUP')
            vm.type(replacement)
            press('ret', 'PASSKEY REPEAT')

        def row_labels():
            # Compare the host glyphs of both rows, excluding the short
            # IDs, clock, pointer and any transient status notices.
            frame = desktop.capture(vm)
            return tuple(desktop.crop(frame, 368, y, 430, 20) for y in (259, 321))

        with machine('unavailable', corrupted_copy()) as vm:
            output = press('manager', 'PASSKEY UNAVAILABLE')
            require('PASSKEY PIN' not in output and 'PASSKEY LIST' not in output,
                    'Corrupt storage allowed management')
            press('esc', 'PASSKEY CLOSED')
            verify()
            print('PASSKEY GUARD PASS | corrupt storage reported before PIN or edits')

        if previous_kernel:
            # Old entries have only the RP hash. Check that each key still
            # works and that a matching login restores its site label.
            with machine('upgrade', drive) as vm:
                unlock()
                capture('legacy')
                before = row_labels()
                press('esc', 'PASSKEY CLOSED')
                review('/login', 'PASSKEY PIN')
                submit('verified')
                review('/second', 'PASSKEY PIN')
                submit('verified-second')

        with machine('rotation', drive) as vm:
            enter_full()
            press((1105, 26), 'PASSKEY PIN')
            check_pin_surface()
            reject('PASSKEY RETRY')
            press('esc', 'PASSKEY CLOSED')
            leave_full()
            unlock()
            capture('list')
            if previous_kernel:
                require(all(a != b for a, b in zip(before, row_labels())),
                        'Passkey label unchanged after login')
                print('PASSKEY UPGRADE PASS | both older keys verified, list refreshed across reboot')
            change()
            reject('PASSKEY MISMATCH')
            press('esc', 'PASSKEY LIST')
            press('esc', 'PASSKEY CLOSED')
            # Cancelling a rotation must preserve the existing PIN.
            unlock()
            change()
            vm.type(replacement)
            press('ret', 'PASSKEY CHANGED', 'PASSKEY LIST')
            press('esc', 'PASSKEY CLOSED')
            verify()
            old, pin = pin, replacement
            print('PASSKEY MANAGER PASS | wrong PIN, cancelled change, mismatch, rotation')

        # Both published pages should keep the RP label and PINs private.
        with drive[0].open('rb') as image:
            for slot in (0x3f0000, 0x5f0000):
                image.seek(launch.HEADER + slot)
                page = image.read(4096)
                require(len(page) == 4096 and any(page), 'Missing encrypted passkey page')
                require(all(s.encode() not in page for s in (pin, old, 'atelier.test')),
                        'Passkey metadata stored in plaintext')

        with machine('rotated', drive) as vm:
            enter_full()
            review('/login', 'PASSKEY PIN')
            check_pin_surface()
            reject('PASSKEY RETRY', value=old)
            submit('verified', fullscreen=True)
            leave_full()
            print('PASSKEY FULLSCREEN PASS | manager cancel and signed assertion restored full screen')
            review('/second', 'PASSKEY PIN')
            submit('verified-second')
            print('PASSKEY ROTATION PASS | old PIN rejected, both original keys still sign after reboot')
            unlock()
            first = row_labels()
            press('down', 'PASSKEY LIST')
            require(first != row_labels(), 'Selection did not move to the second passkey')
            press(remove, 'PASSKEY CONFIRM')
            press(cancel, 'PASSKEY LIST')
            press('up', 'PASSKEY LIST')
            press('delete', 'PASSKEY CONFIRM')
            capture('confirm')
            press('ret', 'PASSKEY REMOVED', 'PASSKEY LIST')
            press(close, 'PASSKEY CLOSED')
            verify()

        with machine('removed', drive) as vm:
            review('/login', 'ZUNDER WEBAUTHN REFUSED')
            review('/explicit', 'ZUNDER WEBAUTHN REFUSED')
            review('/second', 'PASSKEY PIN')
            submit('verified-second')
            print('PASSKEY REMOVAL PASS | cancellation, selected key gone, remaining key still usable')
            unlock()
            press('delete', 'PASSKEY CONFIRM')
            press(confirm, 'PASSKEY REMOVED', 'PASSKEY EMPTY')
            press('esc', 'PASSKEY CLOSED')
            verify()

        with machine('cleared', drive) as vm:
            press('manager', 'PASSKEY EMPTY')
            press('esc', 'PASSKEY CLOSED')
            review('/second', 'ZUNDER WEBAUTHN REFUSED')
            # Keep both old IDs at the RP to confirm that re-enrollment
            # creates a fresh key and cannot recover a deleted identity.
            review('/renew', 'PASSKEY SETUP')
            pin = old
            vm.type(pin)
            press('ret', 'PASSKEY REPEAT')
            submit('registered-replacement')
            review('/explicit', 'ZUNDER WEBAUTHN REFUSED')
            review('/renewed', 'PASSKEY PIN')
            submit('verified-replacement')
            print('PASSKEY EMPTY PASS | final removal, new enrollment, old IDs rejected, fresh signature')
        return

    if multi:
        with machine('profiles-return', drive) as vm:
            review('/second', 'PASSKEY PIN')
            submit('verified-second')
            review('/login', 'PASSKEY PIN')
            submit('verified')
            review('/explicit', 'PASSKEY PIN')
            submit('verified')
        print('PASSKEY SELECTION PASS | reboot, second ID, first discovery and ID, distinct keys and handles')
        return

    with machine('registration', drive) as vm:
        review('/new', 'PASSKEY SETUP')
        vm.type(pin)
        press('ret', 'PASSKEY REPEAT')
        reject('PASSKEY MISMATCH')
        press('esc', 'ZUNDER WEBAUTHN CANCEL')
        verify()
        register()
        print('PASSKEY REGISTER PASS | setup, mismatch, cancel, Ed25519 COSE key and UV')

    damaged = corrupted_copy()

    with machine('return', drive) as vm:
        review('/other', 'ZUNDER WEBAUTHN REFUSED', other=True)
        review('/login', 'PASSKEY PIN')
        capture('pin')
        reject('PASSKEY RETRY')
        press('esc', 'ZUNDER WEBAUTHN CANCEL')
        verify()
        review('/login', 'PASSKEY PIN')
        submit('verified')
        frame = desktop.capture(vm)
        visit('/home')
        time.sleep(.3)
        require(desktop.crop(frame, 402, 393, 485, 132) ==
                desktop.crop(desktop.capture(vm), 402, 393, 485, 132),
                'Signed-in UI differs from the protected page')
        capture('signed-in')
        print('PASSKEY LOGIN PASS | reboot, wrong PIN, cancel, discovery, user handle, UV and HTTPS session')
        review('/empty', 'PASSKEY PIN')
        submit('verified')
        # A site asking for a specific key and discouraging UV must still get
        # the same local PIN prompt and a verified assertion.
        review('/explicit', 'PASSKEY PIN')
        submit('verified')
        print('PASSKEY POLICY PASS | empty allow list and explicit ID with UV discouraged both require PIN')
        review('/login', 'PASSKEY PIN')
        reject('PASSKEY RETRY')
        reject('PASSKEY RETRY')
        reject('PASSKEY LOCKED', 'ZUNDER WEBAUTHN REFUSED')
        retry_after = time.monotonic() + 31

    with machine('locked', drive) as vm:
        review('/login', 'PASSKEY LOCKED', 'ZUNDER WEBAUTHN REFUSED')
        print('PASSKEY LOCK PASS | three wrong PINs, lock persists across reboot')

    with machine('corruption', damaged) as vm:
        review('/login', 'ZUNDER WEBAUTHN REFUSED')
        review('/new', 'ZUNDER WEBAUTHN REFUSED')
        print('PASSKEY STORAGE PASS | damaged page blocks both discovery and setup')

    with machine('separate', (tmp / 'separate.img', secrets.token_hex(16))) as vm:
        review('/login', 'ZUNDER WEBAUTHN REFUSED')
        verify()
    print('PASSKEY SCOPE PASS | different RP and encrypted volume refused, UART redacted')

    # Let the real 30-second delay expire while testing unrelated disks.
    time.sleep(max(0, retry_after - time.monotonic()))
    with machine('recovered', drive) as vm:
        review('/login', 'PASSKEY PIN')
        submit('verified')
    print('PASSKEY RECOVERY PASS | verified assertion after the retry delay')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--screens', type=Path, help='existing folder for public UI screenshots')
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--multi', action='store_true', help='run only the two-account regression')
    modes.add_argument('--manage', action='store_true', help='test PIN changes and credential removal')
    modes.add_argument('--languages', action='store_true', help='exercise the offline manager in all locales')
    modes.add_argument('--idle', action='store_true', help='wait for the real 60-second manager timeout')
    modes.add_argument('--pages', action='store_true', help='exercise selection across two pages of keys')
    modes.add_argument('--capacity', action='store_true', help='fill all 16 slots, reject overflow and reuse a slot')
    parser.add_argument('--previous-kernel', type=Path,
                        help='with --manage, register on a 0.10.8 ARM64 kernel before upgrading')
    args = parser.parse_args()
    if args.previous_kernel:
        if not args.manage:
            parser.error('--previous-kernel requires --manage')
        args.previous_kernel = args.previous_kernel.resolve(strict=True)
        if b'LumaOS 0.10.8 | AArch64 EL1' not in args.previous_kernel.read_bytes():
            parser.error('expected the LumaOS 0.10.8 ARM64 kernel')
    with tempfile.TemporaryDirectory() as name:
        tmp = Path(name)
        with site(tmp, resident=True) as pins:
            exercise(tmp, pins, args.screens, multi=args.multi, manage=args.manage, languages=args.languages,
                     previous_kernel=args.previous_kernel, idle=args.idle, pages=args.pages,
                     capacity=args.capacity)
