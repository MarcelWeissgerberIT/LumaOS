"""Offline-Prüfung der N1-Erkennung im Apple-Abbild, optional mit lokalen Gerätebeschreibungen."""
import argparse
from pathlib import Path
import plistlib
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import test as board

# Rein synthetische Referenz. Keine aus einem Mac übernommenen Baumzeiger.
REFERENCE = (8).to_bytes(4, 'little')
WLAN = {
    'name': b'centauri-alpha\0',
    'device_type': b'pcie-device\0',
    'built-in': b'',
    'network-interface-unit-en': bytes(4),
    'iommu-parent': REFERENCE,
}
MAPPER = {
    'name': b'mapper-apcie0-alpha\0',
    'device_type': b'dart-mapper\0',
    'compatible': b'iommu-mapper\0',
    'AAPL,phandle': REFERENCE,
    'reg': (2).to_bytes(4, 'little'),
}


def expect(name, wlan, mapper, expected):
    got = board.check(wlan, mapper)
    if got != expected:
        raise RuntimeError(f'{name} erwartet WLAN-Status {expected}, erhalten {got}')


def synthetic():
    control = {'name': b'centauri\0', 'device_type': b'centauri\0'}
    expect('Centauri ohne WLAN-Funktion', control, MAPPER, 1)
    expect('Passendes Profil', WLAN, MAPPER, 3)
    expect('Aktiver Knoten', dict(WLAN, status=b'okay\0'), MAPPER, 3)
    expect('Anderer Funktionsname', dict(WLAN, name=b'centauri-beta\0'), MAPPER, 0)
    expect('Fehlendes NUL', dict(WLAN, name=b'centauri-alpha'), MAPPER, 0)
    expect('Zusatzdaten', dict(WLAN, name=b'centauri-alpha\0extra'), MAPPER, 0)
    expect('Teilprofil', {k: v for k, v in WLAN.items() if k != 'built-in'}, MAPPER, 2)
    for reason, changes in (
            ('Inaktiv', {'status': b'disabled\0'}),
            ('Falscher Typ', {'device_type': b'dart-mapper\0'}),
            ('Ungültiges Flag', {'built-in': b'\x01'}),
            ('Kurze Referenz', {'iommu-parent': b'\x08'}),
            ('Leere Referenz', {'iommu-parent': bytes(4)}),
            ('Fehlendes Ziel', {'iommu-parent': (9).to_bytes(4, 'little')}),
            ('Anderes Profil', {'network-interface-unit-en': (1).to_bytes(4, 'little')})):
        expect(reason, {**WLAN, **changes}, MAPPER, 4)
    for reason, changes in (
            ('Mapper inaktiv', {'status': b'disabled\0'}),
            ('Falscher Mapper', {'name': b'mapper-apcie0-beta\0'}),
            ('Mehrdeutige Zuordnung', {'compatible': b'iommu-mapper\0foo\0'}),
            ('Falsche Registerzelle', {'reg': (3).to_bytes(4, 'little')}),
            ('Abgeschnittene Registerzelle', {'reg': b'\x02'})):
        expect(reason, WLAN, {**MAPPER, **changes}, 4)
    print('N1 ADT PASS | 19 Profile und Gegenproben, Funk offline')


def observe(args):
    # Keine Ausgabe roher ioreg-Daten bei Fehlern. Keine Dateien oder Logs.
    return subprocess.check_output(args, stderr=subprocess.DEVNULL, timeout=10)


def nodes(name):
    data = observe(['/usr/sbin/ioreg', '-p', 'IODeviceTree', '-r', '-n', name, '-a', '-d', '1'])
    return plistlib.loads(data)


def paths(plane, leaf):
    # Nur die Hierarchie der Servicenamen lesen, keine Netzwerkparameter.
    stack = []
    data = observe(['/usr/sbin/ioreg', '-p', plane, '-w', '0'])
    for line in data.splitlines():
        depth = line.find(b'+-o ')
        if depth < 0:
            continue
        while stack and stack[-1][0] >= depth:
            stack.pop()
        name = line[depth + 4:].split(b' ', 1)[0].split(b'@', 1)[0]
        if name == leaf:
            yield tuple(item for _, item in stack)
        stack.append((depth, name))


def topology():
    drivers = list(paths('IOService', b'AppleWLANDriver'))
    if len(drivers) != 1 or b'centauri-alpha' not in drivers[0]:
        return False
    alpha = list(paths('IODeviceTree', b'centauri-alpha'))
    dma = list(paths('IODeviceTree', b'mapper-apcie0-alpha'))
    return (len(alpha) == 2 and len(dma) == 1
            and all(a[-3:] == (b'arm-io', b'apcie0', b'pci-bridge0') for a in alpha)
            and dma[0][-2:] == (b'arm-io', b'dart-apcie0'))


def host_profile():
    # macOS ergänzt PCI-Eigenschaften erst nach der Enumeration. Das
    # Boot-Abbild darf diese dynamischen Eigenschaften nicht voraussetzen.
    if observe(['/usr/sbin/sysctl', '-n', 'hw.model']).strip() != b'Mac17,10':
        raise ValueError
    entries = nodes('centauri-alpha')
    static, = [e for e in entries if 'vendor-id' not in e]
    pci, = [e for e in entries if 'vendor-id' in e]
    mapper, = nodes('mapper-apcie0-alpha')
    if not topology() or pci.get('class-code') != bytes.fromhex('00200d00'):
        raise ValueError
    handle = static['iommu-parent']
    if (len(handle) != 4 or handle in (bytes(4), b'\xff' * 4)
            or handle != mapper['AAPL,phandle'] or handle != pci['iommu-parent']):
        raise ValueError
    # Nur öffentliche Profilmerkmale übernehmen. Beide Verweise durch
    # denselben synthetischen Testwert ersetzen. Keine MAC-Adresse übernehmen.
    def filtered(entry, template, key):
        selected = {k: entry[k] for k in template if k != key}
        selected[key] = REFERENCE
        if 'status' in entry:
            selected['status'] = entry['status']
        if selected not in (template, dict(template, status=b'okay\0'), dict(template, status=b'ok\0')):
            raise ValueError
        return selected
    return (filtered(static, WLAN, 'iommu-parent'), filtered(mapper, MAPPER, 'AAPL,phandle'))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--host', action='store_true',
                        help='Zusätzlich Abgleich per ioreg auf einem Mac17,10, rein lesend')
    args = parser.parse_args()
    synthetic()
    if args.host:
        try:
            wlan, mapper = host_profile()
        except (OSError, KeyError, TypeError, ValueError, plistlib.InvalidFileException,
                subprocess.SubprocessError):
            raise SystemExit('Kein eindeutiges passendes Hostprofil gefunden.') from None
        expect('Lokal bestätigtes Profil', wlan, mapper, 3)
        print('N1 HOST PROFILE PASS | WLAN-Dienst, PCIe-Funktion und DART-Verweis stimmen überein')


if __name__ == '__main__':
    main()
