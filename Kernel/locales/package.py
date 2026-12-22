"""Export reproducible source translation packs for LumaOS 0.10.11."""
import argparse
from io import BytesIO
import json
from pathlib import Path
from zipfile import ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ROOT / 'Kernel/locales'
LAB = ROOT / 'Labor/Konsole/locales'
CODES = ('zh', 'fr', 'it', 'fi')


def package(code, name):
    instructions = f"""# LumaOS 0.10.11 · {name} (`{code}`)

This source pack updates an existing six-language checkout of LumaOS 0.10.11.
It requires the language registry, fonts and selection code in that checkout.

1. Extract the archive into a separate directory and review the changes.
2. Copy `Kernel/` and `Labor/` into the checkout root, merging directories.
   Save any local edits to the same translation files first.
3. Follow the build prerequisites in `README.md`. From the checkout root run

```sh
cd Kernel
sh build.sh
python3 -B desktop.py --language {code}
```

For the standalone console, rebuild the native and WebAssembly versions
and repack the HTML as described in `Labor/Konsole/README.md`.
Use `lang {code}` in the console to select {name}.

The source files are licensed under GPL-3.0-only. See `LICENSE`.
"""
    files = [ROOT / 'LICENSE', LAB / f'{code}.inc', LAB / f'web.{code}.json']
    for reference in sorted((LOCALES / 'en').glob('*.json')):
        path = LOCALES / code / reference.name
        if json.loads(path.read_bytes()).keys() != json.loads(reference.read_bytes()).keys():
            raise ValueError(f'Incomplete or unexpected keys in {path}')
        files.append(path)

    # Fixed timestamps, permissions and uncompressed bytes keep the archives
    # identical across host filesystems, time zones and compression libraries.
    entries = {path.relative_to(ROOT).as_posix(): path.read_bytes() for path in files}
    entries[f'README-{code}.md'] = instructions.encode('utf-8')
    data = BytesIO()
    with ZipFile(data, 'w') as archive:
        for path, content in sorted(entries.items()):
            info = ZipInfo(path, date_time=(1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            archive.writestr(info, content)
    return data.getvalue()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True, help='output directory')
    out = parser.parse_args().out
    out.mkdir(parents=True, exist_ok=True)
    records = json.loads((LOCALES / 'registry.json').read_bytes())
    names = {row['code']: row['name'] for row in records}
    for code in CODES:
        path = out / f'LumaOS-{code}.zip'
        path.write_bytes(package(code, names[code]))
        print(path)


if __name__ == '__main__':
    main()
