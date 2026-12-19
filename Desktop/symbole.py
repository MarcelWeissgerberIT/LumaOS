"""Liest die sechs ursprünglichen Higgsfield-Symbole als Deckungsmasken."""
from pathlib import Path
import sys
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'Kernel'))
import pixels

def generate():
    data=pixels.ppm_rgb(ROOT/'Desktop/LumaOS-Desktop.png')
    out=['//! Higgsfield-Symbole aus Desktop/symbole.py, eine Maske je App.',
         'pub fn mask(id: u64) -> u64 {','    match id {']
    for index,y in enumerate((876,954,801,651,575,728),1):
        alpha=[]
        for j in range(24):
            for i in range(24):
                p=((y-24+2*j)*2720+47+2*i)*3+2
                level=sum(data[p+k] for k in (0,3,8160,8163))//4
                floor=(43,42,82,91,117,84)[index-1]
                alpha.append(max(0,min(255,(level-floor)*255//(220-floor))))
        value=''.join(f'\\x{n:02x}' for n in alpha)
        out.append(f'        {index} => b"{value}" as *const _ as u64,')
    return '\n'.join(out+['        _ => 0,','    }','}', ''])

dest=ROOT/'Kernel/icons.rs'
if sys.argv[1:]==['--check']:
    assert generate()==dest.read_text()
    print('ICONS PASS | 6 Higgsfield masks')
elif len(sys.argv)==1:
    dest.write_text(generate())
else:
    raise SystemExit('python3 Desktop/symbole.py [--check]')
