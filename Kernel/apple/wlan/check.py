"""Offline-Prüfung der N1-Erkennung im Apple-Abbild, optional mit lokalen Gerätebeschreibungen."""
import argparse
from pathlib import Path
import plistlib
import subprocess
import struct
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


def path_tests():
    invalid = (
        ('chosen', 'board-id', bytes(4)), ('chosen', 'chip-id', bytes(4)),
        ('port', 'name', b'pci-bridge1\0'), ('host', 'status', b'disabled\0'),
        ('dart', 'compatible', b'dart,other\0'), ('host', 'interrupts', bytes(4)),
        ('map-beta', 'reg', (1).to_bytes(4, 'little')),
        ('control', 'iommu-parent', REFERENCE), ('beta', 'status', b'disabled\0'),
        ('io', 'ranges', struct.pack('<3Q', 0, 0x300000000, 0x100000)*2),
        ('io', 'ranges', struct.pack('<3Q', 0, 2**64-1, 0x100000)),
        ('host', 'reg', bytes(32)), ('port', 'pcie-rc-tunables', bytes(23)),
        ('port', 'apcie-config-tunables', struct.pack('<IIQQ',4096,4,0,0)),
    )
    for section, key, value in invalid:
        profile = board.port_fixture()
        profile[section][key] = value
        if section == 'chosen':
            board.reject_profile(board.fixture(WLAN, MAPPER, profile=profile), f'{section}/{key}')
        elif board.check(WLAN, MAPPER, profile) != 4:
            raise RuntimeError(f'Unexpected handoff for {section}/{key}')
    print(f'N1 PATH PASS | {len(invalid)} rejections | no handoff')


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
    if (not topology() or pci.get('class-code') != bytes.fromhex('00200d00')
            or pci.get('vendor-id') != struct.pack('<I',0x106b)
            or pci.get('device-id') != struct.pack('<I',0x1902)):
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


def host_path():
    # Nur die für das Profil nötigen Eigenschaften übernehmen. Identitäten
    # der Mapper ersetzen und Werte der PCIe-Parameter nicht mitnehmen.
    test = board.port_fixture()
    names = {'chosen':'chosen', 'io':'arm-io', 'host':'apcie0',
             'port':'pci-bridge0', 'dart':'dart-apcie0'}
    def read_node(name):
        item, = (n for n in nodes(name) if 'vendor-id' not in n)
        return item
    for part, name in names.items():
        raw = read_node(name)
        for key in test[part]:
            value = raw[key]
            if key.endswith('-tunables'):
                value = b''.join(struct.pack('<IIQQ',offset,size,0,0)
                                 for offset,size,mask,bits in struct.iter_unpack('<IIQQ',value))
            if part == 'host' and key == 'reg':
                spans = bytearray(len(value))
                for i in (16,18,19):
                    spans[16*i:16*(i+1)] = value[16*i:16*(i+1)]
                value = bytes(spans)
            test[part][key] = value
        if 'status' in raw:
            test[part]['status'] = raw['status']
    for part in ('control','beta'):
        static = read_node('centauri-'+part)
        pci, = (n for n in nodes('centauri-'+part) if 'vendor-id' in n)
        code = 0x1901 if part == 'control' else 0x1903
        if (pci['vendor-id'] != struct.pack('<I',0x106b)
                or pci['device-id'] != struct.pack('<I',code)
                or pci['iommu-parent'] != static['iommu-parent']):
            raise ValueError
        mapper = read_node('mapper-apcie0-'+part)
        if static['iommu-parent'] != mapper['AAPL,phandle']:
            raise ValueError
        for key,data in ((part,static),('map-'+part,mapper)):
            for field in test[key]:
                if field not in ('AAPL,phandle','iommu-parent') and data[field]!=test[key][field]:
                    raise ValueError
            if 'status' in data:
                test[key]['status']=data['status']
    return test


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--host', action='store_true',
                        help='Zusätzlich Abgleich per ioreg auf einem Mac17,10, rein lesend')
    args = parser.parse_args()
    synthetic()
    path_tests()
    if args.host:
        try:
            wlan, mapper = host_profile()
            profile = host_path()
        except (OSError, KeyError, TypeError, ValueError, plistlib.InvalidFileException,
                subprocess.SubprocessError):
            raise SystemExit('Kein eindeutiges passendes Hostprofil gefunden.') from None
        if board.check(wlan, mapper, profile)!=3:
            raise SystemExit('K116c-Portprofil im Gast abgewiesen.')
        report=board.run(board.fixture(wlan, mapper, profile=profile))['handoff']
        identity, protocol, irq, records, port, phy, router, dart = struct.unpack_from('<8Q',report)
        if (identity, protocol, irq, records)!=(0x66050,27,1523,17) or (
                port,phy,router,dart)!=(0x410028000,0x417010000,0x410024000,0x410000000):
            raise SystemExit('Adressübersetzung oder Parameterprofil abweichend.')
        print('N1 HANDOFF PASS | K116c | 0x66050 | protocol=27 | IRQ=1523 | 3 streams | 17 records')
        print('N1 HOST PROFILE PASS | WLAN-Dienst, PCIe-Funktion und DART-Verweis stimmen überein')


if __name__ == '__main__':
    main()
