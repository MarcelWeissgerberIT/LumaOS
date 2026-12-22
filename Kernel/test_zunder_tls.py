"""Offline interop for Zunder's CA mode. Run after sh build.sh.

The host tools generate temporary test credentials and serve only loopback.
The guest performs every TLS and certificate check, without host verification.
"""
from pathlib import Path
import json
import secrets
import struct
import subprocess
import tempfile
import time

import boot
import launch
import test_https


CA = 'basicConstraints=critical,CA:TRUE,pathlen:0\nkeyUsage=critical,keyCertSign,cRLSign\n'
LEAF = ('basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\n'
        'extendedKeyUsage=serverAuth\nsubjectAltName=IP:10.0.2.2\n')


def fixtures(tmp):
    def openssl(*args):
        return subprocess.run(['openssl', *args], cwd=tmp, check=True,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout.decode('ascii')

    for name in ('root', 'unknown'):
        openssl('req', '-new', '-x509', '-newkey', 'rsa:2048', '-nodes',
                '-keyout', name + '.key', '-out', name + '.pem', '-days', '1',
                '-subj', '/CN=Zunder Test Root',
                '-addext', 'basicConstraints=critical,CA:TRUE,pathlen:1',
                '-addext', 'keyUsage=critical,keyCertSign,cRLSign')
    for name, bits in (('issuer', '4096'), ('leaf', '3072')):
        openssl('req', '-new', '-newkey', 'rsa:' + bits, '-nodes',
                '-keyout', name + '.key', '-out', name + '.csr',
                '-subj', '/CN=Zunder Test ' + name)
    (tmp / 'key.pem').write_bytes((tmp / 'leaf.key').read_bytes())

    def issue(subject, parent, extensions, digest):
        (tmp / 'ext.cnf').write_text(extensions, encoding='ascii')
        return openssl('x509', '-req', '-in', subject + '.csr', '-CA', parent + '.pem',
                       '-CAkey', parent + '.key', '-set_serial', str(secrets.randbits(96) + 1),
                       '-extfile', 'ext.cnf', '-days', '1', '-' + digest)

    def authority(ext=CA, root='root'):
        return issue('issuer', root, ext, 'sha384')

    issuer = authority()
    (tmp / 'issuer.pem').write_text(issuer, encoding='ascii')

    def endpoint(ext=LEAF):
        return issue('leaf', 'issuer', ext, 'sha512')

    leaf = endpoint()
    openssl('x509', '-in', 'root.pem', '-outform', 'DER', '-out', 'root.der')
    root = (tmp / 'root.der').read_bytes()
    # This additional CA is below an intermediate with pathLenConstraint 0.
    openssl('req', '-new', '-key', 'unknown.key', '-out', 'sub.csr', '-subj', '/CN=Zunder Extra')
    sub = issue('sub', 'issuer', CA, 'sha256')
    (tmp / 'sub.pem').write_text(sub, encoding='ascii')
    (tmp / 'sub.key').write_bytes((tmp / 'unknown.key').read_bytes())
    deep = issue('leaf', 'sub', LEAF, 'sha256')
    other = (tmp / 'unknown.pem').read_text(encoding='ascii')
    cases = {
        'missing-issuer': leaf,
        'untrusted-root': leaf + authority(root='unknown') + other,
        'wrong-san': endpoint(LEAF.replace('10.0.2.2', '10.0.2.3')) + issuer,
        'wrong-eku': endpoint(LEAF.replace('serverAuth', 'clientAuth')) + issuer,
        'not-ca': leaf + authority(LEAF),
        'no-signing': leaf + authority(CA.replace('keyCertSign', 'digitalSignature')),
        'constraint': leaf + authority(CA + 'nameConstraints=critical,permitted;DNS:.test\n'),
        'extra-ca': deep + sub + issuer,
        'must-staple': endpoint(LEAF + '1.3.6.1.5.5.7.1.24=DER:30:03:02:01:05\n') + issuer,
        'critical': endpoint(LEAF + '1.2.3.4=critical,DER:05:00\n') + issuer,
        'valid-sha256': issue('leaf', 'issuer', LEAF, 'sha256') + issuer,
        'valid-sha512': leaf + issuer,
    }
    return root, cases


def main():
    with tempfile.TemporaryDirectory(prefix='luma-zunder-ca-') as name:
        tmp = Path(name)
        root, cases = fixtures(tmp)
        (tmp / 'roots.bin').write_bytes(struct.pack('<8sQQQ', b'LUMA_CA1', int(time.time()),
                                                  1, len(root)) + root + bytes(-len(root) % 8))
        password = secrets.token_hex(16)
        with launch.volume(tmp / 'test.img', lambda _: password) as (actual, key, _, _):
            args = boot.machine(network=True, language='de') + ['-display', 'none'] + launch.drive(actual)
            args += boot.blob(0xc9040000, tmp / 'roots.bin')
            with launch.running(args, tmp, key, tls=True) as uart:
                uart.until(b'READY h help')
                for case, chain in cases.items():
                    (tmp / 'cert.pem').write_text(chain, encoding='ascii')
                    with test_https.server(tmp) as authority:
                        uart.send(f'fhttps://{authority}/{case}\r'.encode('ascii'))
                        reply = uart.until(b'BROWSER END\r\n', 25)
                    ok = case.startswith('valid-')
                    expected = 200 if ok else 11
                    if (f'status={expected:#x} '.encode() not in reply
                            or (b'BROWSER TLS1.3 CA PASS' in reply) != ok
                            or (b'Privat & Lokal' in reply) != ok):
                        raise RuntimeError(f'{case}: {reply[-500:]!r}')
            log = [json.loads(row)[2] for row in (tmp / 'log').read_text().splitlines()]
            if log != ['/valid-sha256', '/valid-sha512']:
                raise RuntimeError(f'Unexpected requests: {log}')
    print('ZUNDER TLS PASS | 2048/3072/4096, SHA256/384/512, trust, issuer, SAN, EKU, CA, KU, path length and TLS features')


if __name__ == '__main__':
    main()
