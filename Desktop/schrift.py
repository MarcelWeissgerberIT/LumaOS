"""LumaOS-Hausschrift. Eigene Mittellinien und quadratische Bézierkurven.

Ein Leerzeichen trennt Punkte, / einen neuen Strich. Vor dem Kontrollpunkt
eines quadratischen Bogens steht q. Die erzeugten Deckungswerte werden in
Rust als schreibgeschützte, halbbyteweise gepackte Daten eingebettet.
Nur zum Ändern der Schrift oder zur Reproduktionsprüfung erforderlich.
"""
from dataclasses import dataclass
import math
import sys
from pathlib import Path

SHAPES = r"""
A 0,13 4.7,1 5.3,1 10,13/1.7,9.3 8.3,9.3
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
Q 6.6,9.5 11.1,14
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
b 0,0.15 0,13/0,8.7 q0,4.5 3.9,4.5 q7.8,4.5 7.8,8.8 q7.8,13.2 3.9,13.2 q0,13.2 0,8.7
c 6.9,5.9 q5.9,4.5 3.9,4.5 q0,4.5 0,8.9 q0,13.1 3.9,13.1 q5.9,13.1 7,11.6
d 7.8,0.15 7.8,13/7.8,8.7 q7.8,4.5 3.9,4.5 q0,4.5 0,8.9 q0,13.2 3.9,13.2 q7.8,13.2 7.8,8.7
e 0.2,8.5 7.5,8.5 q7.6,4.5 3.9,4.5 q0,4.5 0,8.8 q0,13.1 4.2,13.1 q6,13.1 7.1,12
f 2,13 2,3.2 q2,0 5.4,0.6/0,4.5 5.2,4.5
g 7.8,4.6 7.8,12.4 q7.8,16.9 3.9,16.9 q1.9,16.9 0.7,15.8/7.8,8.5 q7.8,4.5 3.9,4.5 q0,4.5 0,8.5 q0,12.6 3.9,12.6 q7.8,12.6 7.8,8.5
h 0,0.15 0,13/0,8.4 q0,4.5 3.8,4.5 q7,4.5 7,8 7,13
i 0,4.5 0,13/0,1.05 0,1.25
j 2.1,4.5 2.1,14.4 q2.1,17 0,16.9/2.1,1.05 2.1,1.25
k 0,0.15 0,13/6.4,4.6 0,10.6/2.8,8 6.9,13
l 0,0.15 0,13
m 0,4.5 0,13/0,8 q0,4.5 3.1,4.5 q5.8,4.5 5.8,7.7 5.8,13/5.8,8 q5.8,4.5 8.9,4.5 q11.6,4.5 11.6,7.7 11.6,13
n 0,4.5 0,13/0,8.4 q0,4.5 3.8,4.5 q7,4.5 7,8 7,13
o 3.9,4.5 q7.8,4.5 7.8,8.8 q7.8,13.1 3.9,13.1 q0,13.1 0,8.8 q0,4.5 3.9,4.5
p 0,4.5 0,16.8/0,8.7 q0,4.5 3.9,4.5 q7.8,4.5 7.8,8.8 q7.8,13.1 3.9,13.1 q0,13.1 0,8.7
q 7.8,4.5 7.8,16.8/7.8,8.7 q7.8,4.5 3.9,4.5 q0,4.5 0,8.9 q0,13.1 3.9,13.1 q7.8,13.1 7.8,8.7
r 0,4.5 0,13/0,8.1 q0,4.4 4.4,4.5
s 6,5.5 q5,4.5 3,4.5 q0.3,4.5 0.3,6.6 q0.3,8.1 3.1,8.7 q6.2,9.2 6.2,10.9 q6.2,13.1 3,13.1 q1.3,13.1 0,11.9
t 1.9,2.1 1.9,10.8 q1.9,13.5 4.6,12.9/0,4.5 4.6,4.5
u 0,4.5 0,9.7 q0,13.1 3.2,13.1 q7,13.1 7,9.1/7,4.5 7,13
v 0,4.5 3.8,13 7.6,4.7
w 0,4.5 2.6,13 5.7,4.9 8.8,13 11.4,4.7
x 0,4.5 6.7,13/6.7,4.7 0,13
y 0,4.5 3.9,13/7.7,4.7 3.2,14.8 q2,17.5 0,16.8
z 0,4.5 6.6,4.7 0,13 6.8,13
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
9 0.5,12 q1.9,13 3.7,13 q8,13 8,6.1 q8,1 3.9,1 q0,1 0,4.5 q0,8.1 3.8,8.1 q8,8.1 8,4.7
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
· 0,8.6 0,8.7
× 0,4 7.5,11.5/7.5,4 0,11.5
° 2.5,1 q5,1 5,3.5 q5,6 2.5,6 q0,6 0,3.5 q0,1 2.5,1
« 3,5 0,8.5 3,12/7.4,5 4.4,8.5 7.4,12
» 0,5 3,8.5 0,12/4.4,5 7.4,8.5 4.4,12
± 0,6.6 8,6.6/4,2.6 4,10.6/0,13 8,13
÷ 0,7.6 8,7.6/4,3.7 4,4/4,11.1 4,11.4
"""


def paths():
    shapes = dict(row.split(' ', 1) for row in SHAPES.strip().splitlines())
    shapes['Q'] += '/' + shapes['O']
    for char, umlaut in zip('aouAOU', 'äöüÄÖÜ'):
        dots = '1.6,1 1.6,1.2/5.6,1 5.6,1.2' if char.islower() else '3,-2.25 3,-2/6.7,-2.25 6.7,-2'
        shapes[umlaut] = shapes[char] + '/' + dots
    for base, acute, grave, circumflex in zip('aeiou', 'áéíóú', 'àèìòù', 'âêîôû'):
        stem = shapes[base].split('/')[0] if base == 'i' else shapes[base]
        upper = shapes[base.upper()]
        shapes[acute] = stem + ('/-1,2.1 1,0' if base == 'i' else '/2.7,2.1 4.9,0')
        shapes[grave] = stem + ('/1,2.1 -1,0' if base == 'i' else '/4.9,2.1 2.7,0')
        shapes[circumflex] = stem + ('/-2,2 0,0 2,2' if base == 'i' else '/1.5,2 3.7,0 5.9,2')
        if base != 'i':
            shapes[acute.upper()] = upper + '/3,-1 5.2,-3.1'
            shapes[grave.upper()] = upper + '/5.2,-1 3,-3.1'
            shapes[circumflex.upper()] = upper + '/2,-1 4,-3.1 6,-1'
    shapes['ç'] = shapes['c'] + '/4,13.2 3.2,14.7 q5.1,14.8 5,16 q4.9,17.4 2,17'
    shapes['Ç'] = shapes['C'] + '/5,13.2 4.2,14.7 q6.1,14.8 6,16 q5.9,17.4 3,17'
    shapes['ë'] = shapes['e'] + '/1.6,1 1.6,1.2/5.6,1 5.6,1.2'
    shapes['ï'] = shapes['i'].split('/')[0] + '/-1.6,1 -1.6,1.2/1.6,1 1.6,1.2'
    shapes['©'] = ('6,0.6 q12,0.6 12,7 q12,13.4 6,13.4 q0,13.4 0,7 q0,0.6 6,0.6'
                   '/8,4.8 q7.3,4 6.1,4 q3.5,4 3.5,7 q3.5,10 6.1,10 q7.3,10 8,9.2')
    assert all(chr(i) in shapes for i in range(33, 127))
    return shapes


def segments(path):
    def xy(raw):
        return tuple(float(n) for n in raw.split(','))

    for part in path.split('/'):
        items = iter(part.split())
        x, y = xy(next(items))
        for item in items:
            if item[0] != 'q':
                u, v = xy(item)
                yield x, y, u, v
                x, y = u, v
                continue
            a, b = xy(item[1:])
            u, v = xy(next(items))
            # Ein Faktor von 2/3 überträgt den quadratischen Bogen exakt
            # in eine kubische Kurve. Bei rechtwinkligen Viertelbögen
            # (etwa o und O) ergibt der kürzere Griff eine rundere Form.
            quarter = (x == a and b == v) or (y == b and a == u)
            span = .566 if quarter else 2 / 3
            x1, y1 = x + span*(a-x), y + span*(b-y)
            x2, y2 = u + span*(a-u), v + span*(b-v)
            px, py = x, y
            for j in range(1, 11):
                t = j / 10
                z = 1 - t
                h = z**3*x + 3*z**2*t*x1 + 3*z*t**2*x2 + t**3*u
                k = z**3*y + 3*z**2*t*y1 + 3*z*t**2*y2 + t**3*v
                yield px, py, h, k
                px, py = h, k
            x, y = u, v


@dataclass(frozen=True)
class Face:
    # Nummer des Zeichensatzes, Rasterhöhe, Versaloberkante, Versalhöhe,
    # x-Höhe, horizontale Skalierung, Strichstärke und Zeichenabstand.
    offset: int
    height: int
    top: int
    cap: int
    lower: int
    scale: float
    weight: float
    spacing: float


REGULAR = Face(0, 22, 3, 12, 9, .812, 1.58, 1.70)
HEADING = Face(256, 38, 5, 21, 15, 1.44, 3.42, 2.46)
SMALL = Face(512, 20, 3, 10, 7, .68, 1.38, 1.47)
STRONG = Face(768, 22, 3, 12, 9, .823, 2.00, 1.62)
FACES = (REGULAR, HEADING, SMALL, STRONG)


# Die Laufweite ist ganzzahlig, die Kontur selbst bleibt subpixelgenau.
# An den Außenkanten runder und schräger Buchstaben fügt die Form bereits
# optischen Weißraum ein. Senkrechte Stämme brauchen mehr Abstand.
def metrics(c, f, bounds):
    a, b = bounds
    width = b - a
    gap = f.spacing
    if c in 'AÄVTWYvwxyft':
        gap *= .59
    elif c in 'ceoöOÖCG':
        gap *= .87
    elif c in 'ijlI|!.,:;':
        gap *= 1.42
    elif c in 'HMBNKUÜD':
        gap *= 1.13
    if c.isdigit():
        advance = round(8 * f.scale + f.weight + f.spacing)
    else:
        advance = round(width * f.scale + f.weight + gap)
    if c == '1':
        return advance, f.scale, advance / 2 - 2.3 * f.scale
    if width == 0:
        return advance, f.scale, advance / 2
    # Breitenänderungen bis 5 % nutzen den verbleibenden Raum für eine
    # gleichmäßige Laufweite. Der Rest verteilt sich auf beide Seiten.
    scale = min(1.05 * f.scale, max(.95 * f.scale, (advance - f.weight - gap) / width))
    return advance, scale, (advance - (a + b) * scale) / 2


# Für eine einheitliche Grundlinie werden die originalen Koordinaten
# stückweise auf die Führungen der jeweiligen Schriftgröße projiziert.
def ordinate(y, f, radius):
    baseline = f.top + f.cap
    low = baseline - radius
    high = f.top + radius
    body = baseline - f.lower + radius
    if y < 1:
        # Oberkante der Umlautpunkte liegt genau in der ersten Rasterzeile.
        return high + (y - 1) * (high - f.weight / 2 - .12) / 3.125
    if y < 4.5:
        return high + (body - high) * (y - 1) / 3.5
    if y <= 13:
        return body + (low - body) * (y - 4.5) / 8.5
    return low + (y - 13) * f.scale


# Pro feiner Rasterzeile speichert ein Integer die Vereinigung aller
# Striche. Ein Schnittpunkt bleibt dadurch gleich dunkel wie sein Umfeld.
SAMPLES = 12
COUNT = [bin(i).count('1') for i in range(1 << SAMPLES)]


class Raster:
    def __init__(self, width, height):
        self.width = width
        self.height = height
        self.rows = [0] * (height * SAMPLES)

    def span(self, row, left, right):
        start = max(0, round(left * SAMPLES))
        end = min(self.width * SAMPLES, round(right * SAMPLES))
        if start < end:
            self.rows[row] |= (1 << end) - (1 << start)

    def rows_in(self, top, bottom):
        return range(max(0, round(top * SAMPLES)), min(len(self.rows), round(bottom * SAMPLES)))

    def dot(self, x, y, rx, ry):
        for j in self.rows_in(y - ry, y + ry):
            t = ((j + .5) / SAMPLES - y) / ry
            extent = rx * math.sqrt(max(0, 1 - t*t))
            self.span(j, x - extent, x + extent)

    def stroke(self, x, y, u, v, rx, ry, straight):
        if straight:
            for j in self.rows_in(min(y, v) - ry, max(y, v) + ry):
                self.span(j, min(x, u) - rx, max(x, u) + rx)
            return
        self.dot(x, y, rx, ry)
        self.dot(u, v, rx, ry)
        dx, dy = (u - x) / rx, (v - y) / ry
        length = math.hypot(dx, dy)
        if length == 0:
            return
        # Der verbindende Streifen ist die gemeinsame Tangente an die
        # beiden Ellipsen. Nur die beiden äußeren Schnittpunkte zählen.
        a, b = -dy * rx / length, dx * ry / length
        corners = [(x-a, y-b), (x+a, y+b), (u+a, v+b), (u-a, v-b)]
        edges = [(p, q, r, s) for (p, q), (r, s) in zip(corners, corners[1:]+corners[:1]) if q != s]
        for j in self.rows_in(min(y, v) - abs(b), max(y, v) + abs(b)):
            z = (j + .5) / SAMPLES
            xs = [p + (r-p)*(z-q)/(s-q) for p, q, r, s in edges if q <= z < s or s <= z < q]
            if len(xs) >= 2:
                self.span(j, min(xs), max(xs))

    def packed(self):
        pixels = bytearray()
        for y in range(0, len(self.rows), SAMPLES):
            strip = self.rows[y:y+SAMPLES]
            for i in range(0, self.width * SAMPLES, SAMPLES):
                n = sum(COUNT[(row >> i) & ((1 << SAMPLES)-1)] for row in strip)
                pixels.append(round(15 * n / (SAMPLES*SAMPLES)))
        assert self.height % 2 == 0
        pairs = zip(pixels[::2], pixels[1::2])
        return bytes([self.width, self.height]) + bytes(a | (b << 4) for a, b in pairs)


def mask(c, path, f):
    lines = list(segments(path))
    xs = [p for x, y, u, v in lines for p in (x, u)]
    width, scale, offset = metrics(c, f, (min(xs), max(xs)))
    canvas = Raster(width, f.height)
    rx, ry = f.weight * .5, f.weight * .446
    for x, y, u, v in lines:
        # Punkte an i, j, Umlauten und Satzzeichen bleiben rund.
        if x == u and abs(v - y) <= .5 and c in 'äöüÄÖÜëïij.!?:;·÷':
            dot = rx + .12
            canvas.dot(offset + x*scale, ordinate((y+v)/2, f, ry), dot, dot)
            continue
        straight = (x == u or y == v) and max(abs(x-u), abs(y-v)) > .7
        canvas.stroke(offset + x*scale, ordinate(y, f, ry),
                      offset + u*scale, ordinate(v, f, ry), rx, ry, straight)
    return canvas.packed()


def rust():
    text = ['//! Generated by Desktop/schrift.py. Width and height followed by two coverage values per byte.',
            'pub fn face(code: u64) -> u64 {', '    match code {']
    widths = {}
    shapes = sorted(paths().items())
    for f in FACES:
        for c, path in shapes:
            glyph = mask(c, path, f)
            assert len(glyph) == 2 + glyph[0] * glyph[1] // 2 and any(glyph[2:])
            if f == REGULAR:
                widths[ord(c)] = glyph[0]
            raw = ''.join(f'\\x{b:02x}' for b in glyph)
            text.append(f'        {ord(c)+f.offset} => b"{raw}" as *const _ as u64,')
    widths[32] = 4
    metrics = ['//! Generated by Desktop/schrift.py. Advance widths for the regular typeface.',
               'pub fn advance(code: u64) -> u64 {', '    if code >= 256 { return 17; }', '    match code {']
    fallback = widths[ord('?')]
    for size in sorted(set(widths.values()) - {fallback}):
        values = [str(i) for i in sorted(widths) if widths[i] == size]
        for j in range(0, len(values), 14):
            choices = ' | '.join(values[j:j+14])
            metrics.append(f'        {choices} => {size},')
    return ('\n'.join(text + ['        _ => 0,','    }', '}', '']),
            '\n'.join(metrics + [f'        _ => {fallback},','    }', '}', '']))


if __name__ == '__main__':
    dest = Path(__file__).resolve().parents[1] / 'Kernel'
    files = (dest / 'typeface.rs', dest / 'apps' / 'widths.rs')
    if sys.argv[1:] == ['--check']:
        for path, data in zip(files, rust()):
            if path.read_text() != data:
                raise SystemExit(f'{path.name} neu erzeugen')
        print('TYPE PASS |', len(paths()), 'Zeichen in vier Schriftschnitten')
    elif len(sys.argv) == 1:
        for path, data in zip(files, rust()):
            path.write_text(data)
    else:
        raise SystemExit('python3 Desktop/schrift.py [--check]')
