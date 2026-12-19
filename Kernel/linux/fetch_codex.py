#!/usr/bin/env python3
"""Das unveränderte Linux-ELF der Codex CLI für AArch64 lokal bereitstellen.

Nur auf ausdrücklichen Aufruf. Keine npm-Installation, keine Paket-Skripte,
keine Ausführung und keine Änderungen am LumaFS-Datenträger.
"""
import base64
import hashlib
import http.client
import os
from pathlib import Path
import tarfile
import tempfile


# dist.tarball und dist.integrity aus dem versionsgebundenen npm-Datensatz
# https://registry.npmjs.org/@openai%2Fcodex/0.179.0-linux-arm64
VERSION = '0.179.0'
TARBALL = f'/@openai/codex/-/codex-{VERSION}-linux-arm64.tgz'
ARCHIVE_BYTES = 164365594
INTEGRITY = 'sha512-lC8ru79BqsM45MgS5GD7oRYKucRp7KrKrSPkk9WMecOZPJ2M9HQc/RAHn7kujvevS5UDQG1d+eBAExAvL9jTzg=='
MEMBER = 'package/vendor/aarch64-unknown-linux-musl/bin/codex'
ELF_BYTES = 309405088
ELF_SHA256 = 'ee3d5dc0b4aa3dd3ad758d580b91dac0e88a464d24e49c4e506d965969bbf6ac'
DEST = Path(__file__).resolve().parents[1] / 'build' / 'linux' / 'codex'


def stream(source, expected, digest, output=None):
    size = 0
    while True:
        chunk = source.read(1024 * 1024)
        if not chunk:
            break
        size += len(chunk)
        if size > expected:
            raise ValueError('Die gelieferte Datei ist zu groß.')
        digest.update(chunk)
        if output is not None:
            output.write(chunk)
    if size != expected:
        raise ValueError('Die gelieferte Datei ist unvollständig.')


def download(archive):
    connection = http.client.HTTPSConnection('registry.npmjs.org', timeout=60)
    digest = hashlib.sha512()
    try:
        connection.request('GET', TARBALL)
        with connection.getresponse() as response:
            if response.status != 200:
                raise ValueError(f'npm meldet HTTP {response.status}.')
            stream(response, ARCHIVE_BYTES, digest, archive)
    finally:
        connection.close()
    if 'sha512-' + base64.b64encode(digest.digest()).decode('ascii') != INTEGRITY:
        raise ValueError('SHA-512 des Pakets weicht vom festgelegten npm-Wert ab.')
    archive.seek(0)


def verify_elf(source, output=None):
    digest = hashlib.sha256()
    stream(source, ELF_BYTES, digest, output)
    if digest.hexdigest() != ELF_SHA256:
        raise ValueError('SHA-256 des Codex-Programms stimmt nicht überein.')


def fetch(path):
    if path.is_symlink():
        raise ValueError('Das Ziel darf kein symbolischer Link sein.')
    if path.exists():
        if not path.is_file():
            raise ValueError('Am Ziel liegt keine reguläre Datei.')
        with path.open('rb') as current:
            verify_elf(current)
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryFile(dir=path.parent) as archive:
        download(archive)
        with tarfile.open(fileobj=archive, mode='r|gz') as package:
            for entry in package:
                if entry.name != MEMBER:
                    continue
                if not entry.isfile() or entry.size != ELF_BYTES:
                    raise ValueError('Unerwarteter Typ oder Größe des Codex-Eintrags.')
                # Keine relativen Archivpfade, Rechte oder Besitzer übernehmen.
                # Erst nach der Prüfung und ohne Überschreiben veröffentlichen.
                with tempfile.NamedTemporaryFile(dir=path.parent) as elf:
                    with package.extractfile(entry) as source:
                        verify_elf(source, elf)
                    elf.flush()
                    os.link(elf.name, path)
                return
    raise ValueError('Das erwartete Codex-Programm fehlt im Archiv.')


if __name__ == '__main__':
    try:
        fetch(DEST)
    except (OSError, ValueError, tarfile.TarError, http.client.HTTPException, EOFError) as error:
        raise SystemExit(f'Codex konnte nicht bereitgestellt werden. {error}') from None
    print(f'Codex CLI {VERSION} Linux AArch64   SHA-256 {ELF_SHA256}')
    print(DEST)
