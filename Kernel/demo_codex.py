"""Codex separat laden, im Gast installieren und nach einem Neustart ausführen."""
import argparse
import http.client
from pathlib import Path
import secrets
import subprocess
import tarfile
import tempfile

import launch
from linux import fetch_codex


def demo():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--fetch', action='store_true', help='Fehlendes Original einmalig von registry.npmjs.org laden')
    p.add_argument('--console', action='store_true', help='Anschließend die App-Konsole im Gast öffnen')
    opts = p.parse_args()
    source = fetch_codex.DEST
    if not source.exists():
        if not opts.fetch:
            p.error('Erst python3 -B linux/fetch_codex.py oder diese Demo mit --fetch aufrufen.')
        print('Lade das ARM64-Paket von registry.npmjs.org und prüfe die Prüfsummen.', flush=True)
    fetch_codex.fetch(source)
    parser = launch.options(terminal=True)
    with tempfile.TemporaryDirectory(prefix='luma-cli-') as name:
        disk = Path(name) / 'Demo.img'
        secret = secrets.token_hex(24)

        def start(*args):
            return launch.start(parser.parse_args(args), disk, lambda _: secret)

        print('LumaOS · Temporäres Laufwerk mit eigenem Passwort für diese Sitzung.', flush=True)
        start('--install-app', str(source))
        print('Neustart ohne Netzwerk. Die App wird aus LumaFS gelesen.', flush=True)
        print('Starte im Gast   codex --version', flush=True)
        result = start('--run-app', 'codex', '--version')
        if result != 0:
            raise SystemExit(result)
        if opts.console:
            print('\nIn der App-Konsole kannst du codex --version und codex --help eingeben.', flush=True)
            print('Strg+C beendet die Demo und löscht das temporäre Laufwerk.', flush=True)
            start('--apps')


if __name__ == '__main__':
    try:
        demo()
    except KeyboardInterrupt:
        print('\nDemo beendet.')
    except (OSError, EOFError, ValueError, RuntimeError, http.client.HTTPException,
            tarfile.TarError, subprocess.SubprocessError) as error:
        raise SystemExit(f'LumaOS  {error}') from error
