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

import desktop
import launch
from test_system import require
from test_webauthn import select_post, site
from test_zunder import guest, toggle


def exercise(tmp, pins, screens, *, multi=False):
    drive = (tmp / 'mira.img', secrets.token_hex(16))
    pin = ''.join(secrets.choice('0123456789') for _ in range(8))
    wrong = pin[:-1] + str((int(pin[-1]) + 1) % 10)
    private = (pin, wrong, 'clientDataJSON', 'attestationObject', '__Host-login=',
               '"signature"', '"userHandle"')
    expected = []

    @contextmanager
    def machine(folder, disk):
        path = tmp / folder
        path.mkdir()
        with guest(path, pins, test_drive=disk) as machine:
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
        if path in ('/new', '/add'):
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

    def capture(name):
        if screens:
            time.sleep(.25)
            (screens / ('Passkey-' + name + '.ppm')).write_bytes(vm.snap())

    def submit(event):
        vm.type(pin)
        press('ret', 'ZUNDER WEBAUTHN COMPLETE', 'ZUNDER FETCH REVIEW')
        verify()
        select_post(vm)
        press('ret', 'ZUNDER FETCH RESPONSE')
        verify(event)
        time.sleep(.35)

    def reject(*markers):
        vm.type(wrong)
        output = press('ret', *markers)
        require('WEBAUTHN COMPLETE' not in output and 'FETCH REVIEW' not in output,
                'Failed PIN approved a credential')
        verify()

    def register():
        review('/new', 'PASSKEY SETUP')
        vm.type(pin)
        press('ret', 'PASSKEY REPEAT')
        submit('registered')

    if multi:
        with machine('profiles', drive) as vm:
            register()
            # No excludeCredentials. The authenticator itself must reject
            # a duplicate discoverable registration for this RP.
            review('/new', 'ZUNDER WEBAUTHN REFUSED')
            review('/add', 'PASSKEY PIN')
            submit('registered-second')
            print('PASSKEY RECORDS PASS | duplicate refused, distinct non-resident UV key registered')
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

    # Keep an unlocked snapshot for the storage test, independent of the
    # retry policy. The guest sees the raw drive after the host header.
    damaged = (tmp / 'damaged.img', drive[1])
    shutil.copyfile(drive[0], damaged[0])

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

    offset = launch.HEADER + 0x3f0000
    with damaged[0].open('r+b') as image:
        image.seek(offset)
        page = bytearray(image.read(4096))
        require(len(page) == 4096 and any(page), 'Missing encrypted passkey page')
        page[128] ^= 1
        image.seek(offset)
        image.write(page)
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
    parser.add_argument('--multi', action='store_true', help='run only the two-account regression')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name:
        tmp = Path(name)
        with site(tmp, resident=True) as pins:
            exercise(tmp, pins, args.screens, multi=args.multi)
