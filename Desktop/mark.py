"""Reproduziert Kernel/mark.rs aus der unveränderten LumaOS.svg.

Nur der farbige, geschlossene Pfad wird verwendet. Kubische Kurven werden in
64 Abschnitte zerlegt und unter Beibehaltung der Proportionen eingepasst.
Je Pixelzeile werden 64 Schnitte samt horizontaler Teilflächen integriert.
"""
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent
SIZE = 24
SAMPLES = 64


def outline():
    svg = ET.parse(ROOT / 'LumaOS.svg')
    _, shape = svg.findall('{http://www.w3.org/2000/svg}path')
    if shape.get('transform') != 'translate(0,0)' or shape.get('fill') != 'rgb(17,45,53)':
        raise ValueError('Unerwarteter SVG-Vordergrund')
    tokens = iter(shape.attrib['d'].split())

    def point():
        return float(next(tokens)), float(next(tokens))

    if next(tokens) != 'M':
        raise ValueError('Startpunkt fehlt')
    points = [point()]
    for command in tokens:
        if command == 'L':
            points.append(point())
        elif command == 'C':
            curve = [points[-1], point(), point(), point()]
            for step in range(1, SAMPLES + 1):
                t = step / SAMPLES
                s = 1 - t
                weights = s**3, 3*s*s*t, 3*s*t*t, t**3
                points.append(tuple(sum(k*p[j] for k, p in zip(weights, curve)) for j in (0, 1)))
        elif command == 'z' and next(tokens, None) is None:
            points.append(points[0])
            return points
        else:
            raise ValueError('Neuer SVG-Befehl oder Teilpfad')
    raise ValueError('Offener Pfad')


def coverage(size=SIZE, samples=SAMPLES):
    path = outline()
    xx, yy = zip(*path)
    scale = size / max(max(xx) - min(xx), max(yy) - min(yy))
    cx = (min(xx) + max(xx)) / 2
    cy = (min(yy) + max(yy)) / 2
    points = [((x - cx)*scale + size/2, (y - cy)*scale + size/2) for x, y in path]
    edges = list(zip(points, points[1:]))
    for row in range(size):
        areas = [0.] * size
        for sub in range(samples):
            y = row + (sub + .5) / samples
            cuts = []
            for (x0, y0), (x1, y1) in edges:
                if y0 <= y < y1 or y1 <= y < y0:
                    x = x0 + (x1 - x0)*(y - y0)/(y1 - y0)
                    cuts.append((x, 1 if y1 > y0 else -1))
            winding = 0
            left = 0.
            for x, direction in sorted(cuts):
                if winding:
                    for col in range(size):
                        areas[col] += max(0., min(col + 1, x) - max(col, left))
                winding += direction
                left = x
            if winding:
                raise ValueError('Unvollständige Kontur')
        yield bytes(round(a * 255 / samples) for a in areas)


def rust():
    words = []
    for row in coverage():
        for start in range(0, SIZE, 8):
            words.append(int.from_bytes(row[start:start + 8], 'little'))
    lines = [f'        {i} => 0x{v:016x},' for i, v in enumerate(words) if v]
    return '''//! LumaOS mark generated from Desktop/LumaOS.svg by Desktop/mark.py.
//! Eight coverage values per word, least significant byte on the left.
pub fn alpha(x: u64, y: u64) -> u64 {
    if x >= 24 || y >= 24 {
        return 0;
    }
    let pixels: u64 = match y * 3 + (x >> 3) {
''' + '\n'.join(lines) + '''
        _ => 0,
    };
    (pixels >> ((x & 7) * 8)) & 255
}
'''


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--boot':
        # The freestanding Air screen renders this larger mask at 1x to 4x.
        Path(sys.argv[2]).write_bytes(b''.join(coverage(72, 16)))
        sys.exit(0)
    dest = ROOT.parent / 'Kernel' / 'mark.rs'
    code = rust()
    if sys.argv[1:] == ['--check']:
        if dest.read_text(encoding='utf-8') != code:
            raise SystemExit('Kernel/mark.rs und Logo stimmen nicht überein.')
        print('MARK PASS | 24 x 24 | LumaOS.svg')
    elif len(sys.argv) == 1:
        dest.write_text(code, encoding='utf-8')
    else:
        raise SystemExit('python3 Desktop/mark.py [--check | --boot FILE]')
