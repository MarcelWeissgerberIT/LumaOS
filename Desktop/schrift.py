"""LumaOS-Hausschrift. Eigene Mittellinien und quadratische Bézierkurven.

Ein Leerzeichen trennt Punkte, / einen neuen Strich. Vor dem Kontrollpunkt
eines quadratischen Bogens steht q. Die erzeugten Deckungswerte werden in
Rust als schreibgeschützte, halbbyteweise gepackte Daten eingebettet.
Nur zum Ändern der Schrift oder zur Reproduktionsprüfung erforderlich.
"""
import math
import sys
from pathlib import Path

SHAPES = r"""
A 0,13 5,1 10,13/1.6,9 8.4,9
B 0,1 0,13 5,13 q9,13 9,9.9 q9,6.8 5,6.8 0,6.8/0,1 5,1 q8,1 8,3.8 q8,6.8 4.5,6.8
C 9.5,2.7 q8,0.9 5.3,0.9 q0,1 0,7 q0,13 5.3,13.1 q8,13.1 9.6,11.1
D 0,1 0,13 4,13 q10,13 10,7 q10,1 4,1 0,1
E 8,1 0,1 0,13 8,13/0,6.8 7,6.8
F 8,1 0,1 0,13/0,7 6.7,7
G 9.8,2.7 q8.2,0.9 5.4,0.9 q0,1 0,7 q0,13 5.5,13.1 q8.3,13.1 10,11.6 10,7.6 6.1,7.6
H 0,1 0,13/9,1 9,13/0,6.9 9,6.9
I 0,1 0,13
J 6,1 6,9.6 q6,13 2.9,13 q0.7,13 0,11
K 0,1 0,13/8.5,1 0,9.3/3.5,6 9,13
L 0,1 0,13 7.5,13
M 0,13 0,1 5.5,10.6 11,1 11,13
N 0,13 0,1 9,13 9,1
O 5.4,0.9 q10.8,0.9 10.8,7 q10.8,13.1 5.4,13.1 q0,13.1 0,7 q0,0.9 5.4,0.9
P 0,13 0,1 4.5,1 q8.7,1 8.7,4.6 q8.7,8.2 4.5,8.2 0,8.2
Q 6.8,9.6 11,14
R 0,13 0,1 4.5,1 q8.7,1 8.7,4.5 q8.7,7.9 4.5,7.9 0,7.9/4.5,7.9 9,13
S 8,2.4 q6.6,0.8 4.1,0.9 q0.4,1 0.4,3.9 q0.4,6 4.4,6.9 q8.5,7.7 8.5,10.1 q8.5,13.2 4.3,13.1 q1.5,13 0,11.2
T 0,1 9.5,1/4.75,1 4.75,13
U 0,1 0,8.5 q0,13.2 4.6,13.2 q9.2,13.2 9.2,8.5 9.2,1
V 0,1 4.7,13 9.4,1
W 0,1 3.2,13 6.9,2 10.6,13 13.8,1
X 0,1 9,13/9,1 0,13
Y 0,1 4.7,7.5 9.4,1/4.7,7.5 4.7,13
Z 0,1 8.8,1 0,13 9,13
a 0.6,5.8 q2.2,4.5 4.2,4.5 q7.1,4.5 7.1,7.7 7.1,13/7.1,7.9 q0,7.5 0,10.9 q0,13 2.6,13.1 q5.3,13.2 7.1,10.6
b 0,0.5 0,13/0,8.7 q0,4.5 3.9,4.5 q7.8,4.5 7.8,8.8 q7.8,13.2 3.9,13.2 q0,13.2 0,8.7
c 6.9,5.9 q5.9,4.5 3.9,4.5 q0,4.5 0,8.9 q0,13.1 3.9,13.1 q5.9,13.1 7,11.6
d 7.8,0.5 7.8,13/7.8,8.7 q7.8,4.5 3.9,4.5 q0,4.5 0,8.9 q0,13.2 3.9,13.2 q7.8,13.2 7.8,8.7
e 0.2,8.5 7.5,8.5 q7.6,4.5 3.9,4.5 q0,4.5 0,8.8 q0,13.1 4.2,13.1 q6,13.1 7.1,12
f 2,13 2,3.2 q2,0 5.4,0.6/0,4.8 5.2,4.8
g 7.8,4.6 7.8,12.4 q7.8,16.9 3.9,16.9 q1.9,16.9 0.7,15.8/7.8,8.5 q7.8,4.5 3.9,4.5 q0,4.5 0,8.5 q0,12.6 3.9,12.6 q7.8,12.6 7.8,8.5
h 0,0.5 0,13/0,8.5 q0,4.5 3.8,4.5 q7,4.5 7,8 7,13
i 0,4.7 0,13/0,1.3 0,1.6
j 2.1,4.7 2.1,14.4 q2.1,17 0,16.9/2.1,1.3 2.1,1.6
k 0,0.5 0,13/6.4,4.6 0,10.6/2.8,8 6.9,13
l 0,0.5 0,13
m 0,4.7 0,13/0,8 q0,4.5 3.1,4.5 q5.8,4.5 5.8,7.7 5.8,13/5.8,8 q5.8,4.5 8.9,4.5 q11.6,4.5 11.6,7.7 11.6,13
n 0,4.7 0,13/0,8.5 q0,4.5 3.8,4.5 q7,4.5 7,8 7,13
o 3.9,4.5 q7.8,4.5 7.8,8.8 q7.8,13.1 3.9,13.1 q0,13.1 0,8.8 q0,4.5 3.9,4.5
p 0,4.7 0,16.8/0,8.7 q0,4.5 3.9,4.5 q7.8,4.5 7.8,8.8 q7.8,13.1 3.9,13.1 q0,13.1 0,8.7
q 7.8,4.7 7.8,16.8/7.8,8.7 q7.8,4.5 3.9,4.5 q0,4.5 0,8.9 q0,13.1 3.9,13.1 q7.8,13.1 7.8,8.7
r 0,4.7 0,13/0,8.5 q0.4,4.4 4.6,4.6
s 6,5.5 q5,4.5 3,4.5 q0.3,4.5 0.3,6.6 q0.3,8.1 3.1,8.7 q6.2,9.2 6.2,10.9 q6.2,13.1 3,13.1 q1.3,13.1 0,11.9
t 1.9,2.1 1.9,10.8 q1.9,13.6 5,12.8/0,4.8 4.9,4.8
u 0,4.7 0,9.7 q0,13.1 3.2,13.1 q7,13.1 7,9.1/7,4.7 7,13
v 0,4.7 3.8,13 7.6,4.7
w 0,4.7 2.6,13 5.7,4.9 8.8,13 11.4,4.7
x 0,4.7 6.7,13/6.7,4.7 0,13
y 0,4.7 3.9,13/7.7,4.7 3.2,14.8 q2,17.5 0,16.8
z 0,4.7 6.6,4.7 0,13 6.8,13
ß 0,13 0,4 q0,0.5 3.5,0.5 q6.6,0.5 6.6,3.2 q6.6,5 4.3,6.1 q3.1,6.9 5.4,7.7 q7.4,8.6 7.4,10.5 q7.4,13.7 3.3,12.9
0 4,1 q8,1 8,7 q8,13 4,13 q0,13 0,7 q0,1 4,1
1 0,3.5 3.4,1 3.4,13
2 0,4.1 q0.5,1 4,1 q7.8,1 7.8,4 q7.8,6 5.2,8.3 0,12.8 8,12.8
3 0.4,2.3 q1.8,1 4.1,1 q7.6,1 7.6,4 q7.6,6.8 4.2,6.8 3.1,6.8/4.2,6.8 q8.1,6.8 8.1,10 q8.1,13.1 4,13.1 q1.4,13.1 0,11.2
4 6.6,13 6.6,1 0,9.5 9,9.5
5 7.4,1.1 1.1,1.1 0.5,6.8 q2,6.1 3.9,6.1 q8,6.1 8,9.6 q8,13.2 3.8,13.2 q1.6,13.2 0,11.6
6 7.4,1.9 q6.3,1 4.6,1 q0,1 0,7.7 q0,13.2 4.2,13.2 q8,13.2 8,9.5 q8,6 4.2,6 q0,6 0,9.3
7 0,1.1 8.2,1.1 2.5,13
8 4,1 q7.6,1 7.6,3.9 q7.6,6.8 4,6.8 q0.4,6.8 0.4,3.9 q0.4,1 4,1/4,6.8 q8,6.8 8,10 q8,13.2 4,13.2 q0,13.2 0,10 q0,6.8 4,6.8
9 0.5,12 q1.9,13 3.7,13 q8,13 8,6.1 q8,1 3.9,1 q0,1 0,4.7 q0,8.1 3.8,8.1 q8,8.1 8,4.7
. 0,12.5 0,12.9
, 0.9,12.4 0,14.7
: 0,5.7 0,6/0,12.5 0,12.8
; 0.9,5.7 0.9,6/0.9,12.4 0,14.7
! 0,1 0,9/0,12.5 0,12.9
? 0,3.4 q0.8,1 3.6,1 q7.3,1 7.3,4 q7.3,5.7 5.2,7 q3.5,8 3.5,9.5/3.5,12.5 3.5,12.9
- 0,8.5 5.2,8.5
_ 0,15.5 7.5,15.5
= 0,5.7 8,5.7/0,10 8,10
+ 0,7.8 8,7.8/4,3.8 4,11.8
> 0,3 5,8 0,13
< 5,3 0,8 5,13
/ 0,15 6,0
\ 0,0 6,15
( 3,0 q-2.5,8 3,16
) 0,0 q5.5,8 0,16
' 0,1 0,4
" 0,1 0,4/3.5,1 3.5,4
[ 3,0 0,0 0,16 3,16
] 0,0 3,0 3,16 0,16
# 3,1 1,13/8,1 6,13/0,5 9,5/0,9 9,9
% 0,13 10,1/2,1 q4,1 4,3.2 q4,5.4 2,5.4 q0,5.4 0,3.2 q0,1 2,1/8,8.6 q10,8.6 10,10.8 q10,13 8,13 q6,13 6,10.8 q6,8.6 8,8.6
* 0,3 6,5/0,5 6,3/3,1 3,7
| 0,0 0,16
^ 0,8 4,4 8,8
~ 0,8 q1,5 4,7 q7,9 8,6
& 10,13 2,5 q-1,1 4.2,1 q9,1 6.2,5 1.3,8 q-1,10 1.5,12 q6.5,15.3 10,7
@ 10,10 q13,10 13,6 q13,0 6.5,0 q0,0 0,7 q0,14 7,14 10,13.6/9.6,4 9,10 10,10/9.2,7 q9.2,4 6.7,4 q4,4 4,7.3 q4,10.2 6.5,10.2 q9.2,10.2 9.2,7
$ 8,3 q6,1.5 4,1.5 q0.4,1.5 0.4,4 q0.4,6 4,7 q8,8 8,10 q8,12.5 4,12.5 q1.5,12.5 0,11/4,0 4,15
{ 4,0 q1,0 1.5,5 q1.7,8 0,8 q1.7,8 1.5,11 q1,16 4,16
} 0,0 q3,0 2.5,5 q2.3,8 4,8 q2.3,8 2.5,11 q3,16 0,16
` 0,1 2.3,3
"""
def paths():
    shapes = dict(row.split(' ', 1) for row in SHAPES.strip().splitlines())
    shapes['Q'] += '/' + shapes['O']
    for char, umlaut in zip('aouAOU','äöüÄÖÜ'):
        dots = '1.8,1.2 1.8,1.5/5.7,1.2 5.7,1.5' if char.islower() else '3,-1.7 3,-1.5/6.7,-1.7 6.7,-1.5'
        shapes[umlaut] = shapes[char]+'/'+dots
    assert all(c in shapes for c in 'äöüÄÖÜ')
    return shapes

def segments(path):
    def xy(raw):
        return tuple(float(n) for n in raw.split(','))
    for part in path.split('/'):
        items=iter(part.split())
        x,y=xy(next(items))
        for item in items:
            if item[0]=='q':
                a,b=xy(item[1:])
                u,v=xy(next(items))
                xx,yy=x,y
                for j in range(1,11):
                    f=j/10
                    z=1-f
                    h,k=z*z*xx+2*f*z*a+f*f*u,z*z*yy+2*f*z*b+f*f*v
                    yield x,y,h,k
                    x,y=h,k
            else:
                h,k=xy(item)
                yield x,y,h,k
                x,y=h,k

def mask(path, large):
    lines=list(segments(path))
    scale=1.8 if large else 1.0
    stroke=1.67 if large else .81
    reach=stroke+.55
    w=math.ceil(max(max(x,u) for x,y,u,v in lines)*scale+2*reach+.5)
    h=38 if large else 22
    pixels=bytearray(w*h)
    for x,y,u,v in lines:
        x,y,u,v=(x*scale+reach,y*scale+3*scale,u*scale+reach,v*scale+3*scale)
        a,b=u-x,v-y
        for j in range(max(0,int(min(y,v)-reach)), min(h,math.ceil(max(y,v)+reach))):
            for i in range(max(0,int(min(x,u)-reach)), min(w,math.ceil(max(x,u)+reach))):
                t=max(0,min(1,((i+.5-x)*a+(j+.5-y)*b)/(a*a+b*b)))
                value=round(max(0,min(1,reach-math.hypot(i+.5-x-a*t,j+.5-y-b*t)))*15)
                pixels[j*w+i]=max(pixels[j*w+i],value)
    return bytes([w,h])+bytes(a|(b<<4) for a,b in zip(pixels[::2],pixels[1::2]))

def rust():
    text=['//! Aus Desktop/schrift.py. Breite und Höhe, dann zwei Deckungswerte je Byte.',
          'pub fn face(code: u64) -> u64 {','    match code {']
    for offset in (0,256):
        for c, path in sorted(paths().items()):
            glyph=mask(path,offset!=0)
            string=''.join(f'\\x{b:02x}' for b in glyph)
            text.append(f'        {ord(c)+offset} => b"{string}" as *const _ as u64,')
    return '\n'.join(text+['        _ => 0,','    }','}', ''])

if __name__ == '__main__':
    dest=Path(__file__).resolve().parents[1]/'Kernel/typeface.rs'
    data=rust()
    if sys.argv[1:]==['--check']:
        if dest.read_text()!=data:
            raise SystemExit('Schrift neu erzeugen')
        print('TYPE PASS |',len(paths()),'Zeichen in zwei Größen')
    elif len(sys.argv)==1:
        dest.write_text(data)
    else:
        raise SystemExit('python3 Desktop/schrift.py [--check]')
