"""Cross-check the freestanding guest against Python using synthetic inputs only."""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile
import time

import boot
from guest import Guest
import launch
from test_pulse_restart import copy_inputs
from test_scheduler import replace_once


def literal(data):
    return 'b"' + ''.join(f'\\x{b:02x}' for b in data) + '" as *const _ as u64'


def build(tree):
    copy_inputs(tree)
    entry = 'pub extern "C" fn kernel_main() -> ! {'
    replace_once(tree / 'kernel.rs', entry, entry + '\n    account_kdf::check();')
    # Force the non-SHA2 branch for one full-length test as well, even when
    # every available virtual CPU exposes SHA2. No hooks in shipped images.
    kdf = tree / 'account_kdf.rs'
    replace_once(kdf, 'let hardware = has_sha2();', 'let hardware = has_sha2() && len != 65;')
    with kdf.open('a') as src:
        src.write(r'''
pub fn check() {
    if has_sha2() {
        say!(b"KDF SHA2\r\n\0");
    } else {
        say!(b"KDF scalar\r\n\0");
    }
    let mut buffer = [0u64; 6];
    let start = (&raw mut buffer) as u64;
    let out = start + 3;
''')
        for index, password in enumerate(('x', 'ä中🌍', 'A' * 64, 'b' * 65, 'Z' * 96)):
            raw = password.encode('utf-8')
            salt = bytes((i * 13 + index) % 256 for i in range(32))
            expected = hashlib.pbkdf2_hmac('sha256', raw, salt, 600_000, dklen=32)
            if launch.derive(password, salt) != expected:
                raise RuntimeError('Host and PBKDF2 reference disagree')
            src.write(f'''
    derive({literal(raw)}, {len(raw)}, {literal(salt)}, out);
    let expected = {literal(expected)};
    let mut i = 0u64;
    while i < 48 {{
        let want = if i >= 3 && i < 35 {{ unsafe {{ byte(expected + i - 3) }} }} else {{ 0u64 }};
        crate::ensure(unsafe {{ byte(start + i) }} == want, 0x6d{index+1});
        i = i + 1;
    }}
    let mut pos = 0u64;
    while pos < SPACE {{
        crate::ensure(unsafe {{ read((&raw mut __account_work) as u64 + pos) }} == 0, 0x6da);
        pos = pos + 8;
    }}
    say!(b"KDF {len(raw)} PASS\\r\\n\\0");
''')
        src.write('    unsafe { crate::park() }\n}\n')
    subprocess.run(['sh', 'build.sh'], cwd=tree, check=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--accel', choices=['tcg', 'hvf'], default='tcg')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='luma-kdf-') as name:
        tree = Path(name)
        build(tree)
        cmd = boot.machine(kernel=tree / 'build/kernel.elf', accel=args.accel)
        with Guest(cmd, tree) as guest:
            guest.wait('KDF ')
            mode = 'SHA2' if 'KDF SHA2' in guest.log() else 'scalar'
            for size in (1, 9, 64, 65, 96):
                before = time.monotonic()
                guest.wait(f'KDF {size} PASS', 180)
                label = 'scalar' if size == 65 else mode
                print(f'KDF PASS | {args.accel} {label} | {size} bytes | '
                      f'{time.monotonic()-before:.2f} s', flush=True)


if __name__ == '__main__':
    main()
