"""Kompiliert das Higgsfield-Blatt in sechs kleine Texturen für den Rust-Kernel."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'Kernel'))
import pixels


def texture(src, left, top):
    # Die abgerundeten Ecken mischen wir beim Zeichnen mit dem echten Untergrund.
    # Pro Texel werden 16 Proben innerhalb der jeweiligen Kachel gemittelt.
    out = bytearray()
    for y in range(56):
        for x in range(56):
            offsets = [((top + (4*y+j)*268//224)*1248 + left + (4*x+i)*268//224)*3
                       for i in range(4) for j in range(4)]
            for c in range(3):
                out.append((sum(src[p+c] for p in offsets)+8)//16)
    return ''.join(f'\\x{n:02x}' for n in out)


def generate():
    data = pixels.ppm_rgb(ROOT / 'Desktop/App-Symbole.png', 1248, 832)
    out = ['//! Aus Desktop/appfarben.py. RGB8, 56 x 56 pro App.',
           'pub fn tile(id: u64) -> u64 {', '    match id {']
    for i, (x, y) in enumerate(((854,105), (490,460), (854,460), (490,105), (127,105), (127,460)),1):
        out.append(f'        {i} => b"{texture(data,x,y)}" as *const _ as u64,')
    return '\n'.join(out + ['        _ => 0,', '    }', '}', ''])


if __name__ == '__main__':
    dest = ROOT / 'Kernel/tiles.rs'
    data = generate()
    if sys.argv[1:] == ['--check']:
        if dest.read_text() != data:
            raise SystemExit('Texturen und Higgsfield-Blatt weichen ab')
        print('TILES PASS | 6 Higgsfield icons')
    elif len(sys.argv) == 1:
        dest.write_text(data)
    else:
        raise SystemExit('python3 Desktop/appfarben.py [--check]')
