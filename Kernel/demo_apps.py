"""Installiert zwei Beispiele in ein temporäres LumaFS und öffnet die App-Konsole."""
from pathlib import Path
import secrets
import subprocess
import tempfile

import launch


def main():
    directory = launch.ROOT / 'build' / 'linux'
    names = ('echo', 'summe')
    if not all((directory / name).is_file() for name in names):
        subprocess.run(['sh', 'linux/examples/build.sh'], cwd=launch.ROOT, check=True)

    parser = launch.options(terminal=True)
    with tempfile.TemporaryDirectory(prefix='luma-demo-') as tmp:
        disk = Path(tmp) / 'Demo.img'
        secret = secrets.token_hex(24)

        def start(*command):
            return launch.start(parser.parse_args(command), disk, lambda _: secret)

        print('LumaOS · App-Demo auf einem temporären Laufwerk. Das Passwort gilt nur für diese Sitzung.', flush=True)
        for name in names:
            start('--install-app', str(directory / name))
        print('Probelauf der installierten App     summe 17 25', flush=True)
        if start('--run-app', 'summe', '17', '25') != 0:
            raise RuntimeError('Probelauf fehlgeschlagen.')
        print('\nJetzt selbst ausprobieren\n  liste\n  start echo Hallo LumaOS\n  start summe 100 23\n'
              'Strg+C beendet die Demo und löscht das temporäre Laufwerk.\n', flush=True)
        start('--language', 'de', '--apps')


if __name__ == '__main__':
    try:
        main()
    except KeyboardInterrupt:
        print('\nDemo beendet.')
    except (OSError, EOFError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(f'LumaOS  {error}') from error
