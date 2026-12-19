#!/usr/bin/env python3
"""LumaOS mit statischem Desktop auf dem RAM-Framebuffer der VM starten."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import pixels
from volume import KERNEL, ROOT, emulator, wait_ready

PNG = ROOT.parent / 'Desktop' / 'LumaOS-Desktop.png'


def test(args, tmp, rgb):
    uart = tmp / 'uart.log'
    proc = subprocess.Popen(args + ['-serial', 'file:uart.log', '-display', 'none', '-qmp', 'stdio'],
                            cwd=tmp, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        wait_ready(proc, uart, False)
        if 'DISPLAY PASS ramfb 2720x1530 XR24 static' not in uart.read_text():
            raise RuntimeError('Kein RAM-Framebuffer im Gast')
        requests = [{'execute': 'qmp_capabilities'}, {'execute': 'stop'},
                    {'execute': 'screendump', 'arguments': {'filename': 'screen.ppm'}},
                    {'execute': 'quit'}]
        out, _ = proc.communicate(b''.join(json.dumps(t).encode() + b'\n' for t in requests), timeout=15)
        responses = [json.loads(line) for line in out.splitlines()]
        if proc.returncode or sum('return' in item for item in responses) != len(requests):
            raise RuntimeError('QMP-Fehler ' + str(responses))
        image = (tmp / 'screen.ppm').read_bytes().split(b'\n', 3)
        if image[:3] != [b'P6', b'2720 1530', b'255'] or image[3] != rgb:
            raise RuntimeError('Framebuffer und Desktopbild weichen voneinander ab')
        print('DISPLAY PASS | QMP screendump | 2720 x 1530 | 4161600 pixels match the PNG')
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='Framebuffer ohne Fenster vergleichen')
    opts = parser.parse_args()
    if not KERNEL.is_file():
        subprocess.run(['sh', 'build.sh'], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix='luma-screen-') as name:
        tmp = Path(name)
        args = [emulator(), '-machine', 'virt,gic-version=2', '-cpu', 'cortex-a72',
                '-accel', 'tcg,thread=multi', '-m', '8192', '-smp', '4',
                '-nodefaults', '-monitor', 'none', '-nic', 'none', '-kernel', str(KERNEL),
                '-device', 'ramfb', '-device', 'loader,file=screen.raw,addr=0xc4000000,force-raw=on',
                '-device', 'loader,addr=0xc2000010,data=0x4c554d41,data-len=8']
        (tmp / 'screen.raw').write_bytes(pixels.raster(PNG))
        if opts.check:
            test(args, tmp, pixels.ppm_rgb(PNG))
        else:
            print('Statischer Desktopentwurf. Tasten im Terminal eingeben. Strg+C beendet QEMU.', flush=True)
            result = subprocess.run(args + ['-serial', 'stdio'], cwd=tmp)
            if result.returncode not in (0, -2):
                raise SystemExit(result.returncode)


if __name__ == '__main__':
    try:
        main()
    except KeyboardInterrupt:
        pass
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(f'FAIL {error}') from error
